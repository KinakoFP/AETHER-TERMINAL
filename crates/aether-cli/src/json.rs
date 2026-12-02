//! JSON pour aejson et aehttp : lecture qui garde l'ordre des clés, écriture
//! indentée (colorée ou non), chemins façon jq (`.a.b[2]`).

use crate::tui::fg;
use crate::tui::Palette;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// Nombre tel qu'écrit dans le texte (aucune perte de précision).
    Num(String),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn children(&self) -> usize {
        match self {
            Json::Arr(a) => a.len(),
            Json::Obj(o) => o.len(),
            _ => 0,
        }
    }

    pub fn is_container(&self) -> bool {
        matches!(self, Json::Arr(_) | Json::Obj(_))
    }
}

/// Erreur de lecture avec sa position (ligne, colonne, à partir de 1).
#[derive(Debug, PartialEq)]
pub struct ParseError {
    pub msg: String,
    pub line: usize,
    pub col: usize,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (ligne {}, colonne {})", self.msg, self.line, self.col)
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn err(&self, msg: &str) -> ParseError {
        let before = &self.s[..self.i.min(self.s.len())];
        let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
        let col = before.iter().rev().take_while(|&&b| b != b'\n').count() + 1;
        ParseError { msg: msg.to_string(), line, col }
    }

    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn eat(&mut self, lit: &str) -> bool {
        if self.s[self.i..].starts_with(lit.as_bytes()) {
            self.i += lit.len();
            true
        } else {
            false
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, ParseError> {
        if depth > 512 {
            return Err(self.err("imbrication trop profonde"));
        }
        self.ws();
        let Some(&c) = self.s.get(self.i) else { return Err(self.err("valeur attendue, fin du texte")) };
        match c {
            b'{' => {
                self.i += 1;
                let mut o = Vec::new();
                self.ws();
                if self.eat("}") {
                    return Ok(Json::Obj(o));
                }
                loop {
                    self.ws();
                    if self.s.get(self.i) != Some(&b'"') {
                        return Err(self.err("clé entre guillemets attendue"));
                    }
                    let k = self.string()?;
                    self.ws();
                    if !self.eat(":") {
                        return Err(self.err("« : » attendu"));
                    }
                    let v = self.value(depth + 1)?;
                    o.push((k, v));
                    self.ws();
                    if self.eat(",") {
                        continue;
                    }
                    if self.eat("}") {
                        return Ok(Json::Obj(o));
                    }
                    return Err(self.err("« , » ou « } » attendu"));
                }
            }
            b'[' => {
                self.i += 1;
                let mut a = Vec::new();
                self.ws();
                if self.eat("]") {
                    return Ok(Json::Arr(a));
                }
                loop {
                    a.push(self.value(depth + 1)?);
                    self.ws();
                    if self.eat(",") {
                        continue;
                    }
                    if self.eat("]") {
                        return Ok(Json::Arr(a));
                    }
                    return Err(self.err("« , » ou « ] » attendu"));
                }
            }
            b'"' => Ok(Json::Str(self.string()?)),
            b't' if self.eat("true") => Ok(Json::Bool(true)),
            b'f' if self.eat("false") => Ok(Json::Bool(false)),
            b'n' if self.eat("null") => Ok(Json::Null),
            b'-' | b'0'..=b'9' => {
                let start = self.i;
                self.i += 1;
                while self.i < self.s.len() && matches!(self.s[self.i], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-') {
                    self.i += 1;
                }
                let n = std::str::from_utf8(&self.s[start..self.i]).unwrap_or("0");
                if n.parse::<f64>().is_err() {
                    self.i = start;
                    return Err(self.err("nombre invalide"));
                }
                Ok(Json::Num(n.to_string()))
            }
            _ => Err(self.err("caractère inattendu")),
        }
    }

    fn hex4(&mut self) -> Result<u32, ParseError> {
        let h = self.s.get(self.i..self.i + 4).and_then(|b| std::str::from_utf8(b).ok()).and_then(|t| u32::from_str_radix(t, 16).ok());
        match h {
            Some(v) => {
                self.i += 4;
                Ok(v)
            }
            None => Err(self.err("\\u suivi de 4 chiffres hexadécimaux attendu")),
        }
    }

    fn string(&mut self) -> Result<String, ParseError> {
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let Some(&c) = self.s.get(self.i) else { return Err(self.err("chaîne non terminée")) };
            self.i += 1;
            match c {
                b'"' => return Ok(String::from_utf8_lossy(&out).into_owned()),
                b'\\' => {
                    let Some(&e) = self.s.get(self.i) else { return Err(self.err("chaîne non terminée")) };
                    self.i += 1;
                    let ch = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let mut cp = self.hex4()?;
                            if (0xD800..0xDC00).contains(&cp) && self.eat("\\u") {
                                let lo = self.hex4()?;
                                cp = 0x10000 + ((cp - 0xD800) << 10) + (lo.wrapping_sub(0xDC00) & 0x3FF);
                            }
                            char::from_u32(cp).unwrap_or('\u{FFFD}')
                        }
                        _ => return Err(self.err("échappement inconnu")),
                    };
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                _ => out.push(c),
            }
        }
    }
}

pub fn parse(text: &str) -> Result<Json, ParseError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut p = Parser { s: text.as_bytes(), i: 0 };
    let v = p.value(0)?;
    p.ws();
    if p.i < p.s.len() {
        return Err(p.err("texte en trop après la valeur"));
    }
    Ok(v)
}

/// Chaîne JSON échappée, avec ses guillemets.
pub fn quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Couleurs de l'affichage (None : texte brut).
pub struct Colors<'a> {
    pub key: &'a str,
    pub string: &'a str,
    pub number: &'a str,
    pub literal: &'a str,
    pub punct: &'a str,
}

impl<'a> Colors<'a> {
    pub fn from(p: &'a Palette) -> Self {
        Colors { key: &p.accent, string: &p.ok, number: &p.warn, literal: &p.info, punct: &p.muted }
    }
}

#[derive(Clone, Copy)]
enum Role {
    Key,
    Str,
    Num,
    Lit,
    Punct,
}

fn paint(c: Option<&Colors>, role: Role, s: &str) -> String {
    let Some(c) = c else { return s.to_string() };
    let hex = match role {
        Role::Key => c.key,
        Role::Str => c.string,
        Role::Num => c.number,
        Role::Lit => c.literal,
        Role::Punct => c.punct,
    };
    fg(hex, s)
}

/// Valeur simple sur une ligne (chaîne, nombre…) ou résumé d'un conteneur.
pub fn scalar(v: &Json, c: Option<&Colors>) -> String {
    match v {
        Json::Null => paint(c, Role::Lit, "null"),
        Json::Bool(b) => paint(c, Role::Lit, &b.to_string()),
        Json::Num(n) => paint(c, Role::Num, n),
        Json::Str(s) => paint(c, Role::Str, &quote(s)),
        Json::Arr(a) => paint(c, Role::Punct, &format!("[ {} ]", a.len())),
        Json::Obj(o) => paint(c, Role::Punct, &format!("{{ {} }}", o.len())),
    }
}

/// Texte indenté (2 espaces), coloré si `c` est donné.
pub fn pretty(v: &Json, c: Option<&Colors>) -> String {
    let mut out = String::new();
    write_pretty(v, c, 0, &mut out);
    out
}

fn write_pretty(v: &Json, c: Option<&Colors>, depth: usize, out: &mut String) {
    let pad = |d: usize| "  ".repeat(d);
    match v {
        Json::Arr(a) if !a.is_empty() => {
            out.push_str(&paint(c, Role::Punct, "["));
            for (i, x) in a.iter().enumerate() {
                out.push('\n');
                out.push_str(&pad(depth + 1));
                write_pretty(x, c, depth + 1, out);
                if i + 1 < a.len() {
                    out.push_str(&paint(c, Role::Punct, ","));
                }
            }
            out.push('\n');
            out.push_str(&pad(depth));
            out.push_str(&paint(c, Role::Punct, "]"));
        }
        Json::Obj(o) if !o.is_empty() => {
            out.push_str(&paint(c, Role::Punct, "{"));
            for (i, (k, x)) in o.iter().enumerate() {
                out.push('\n');
                out.push_str(&pad(depth + 1));
                out.push_str(&paint(c, Role::Key, &quote(k)));
                out.push_str(&paint(c, Role::Punct, ": "));
                write_pretty(x, c, depth + 1, out);
                if i + 1 < o.len() {
                    out.push_str(&paint(c, Role::Punct, ","));
                }
            }
            out.push('\n');
            out.push_str(&pad(depth));
            out.push_str(&paint(c, Role::Punct, "}"));
        }
        Json::Arr(_) => out.push_str(&paint(c, Role::Punct, "[]")),
        Json::Obj(_) => out.push_str(&paint(c, Role::Punct, "{}")),
        _ => out.push_str(&scalar(v, c)),
    }
}

/// Segment de chemin pour une clé : `.nom` ou `["clé bizarre"]`.
pub fn key_segment(k: &str) -> String {
    let simple = !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || c == '_') && !k.starts_with(|c: char| c.is_ascii_digit());
    if simple {
        format!(".{k}")
    } else {
        format!("[{}]", quote(k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_keeps_order_and_numbers() {
        let v = parse(r#"{"z": 1.50, "a": [true, null, "éé\n"], "m": {}}"#).unwrap();
        let Json::Obj(o) = &v else { panic!() };
        assert_eq!(o.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["z", "a", "m"]);
        assert_eq!(o[0].1, Json::Num("1.50".into()));
        assert_eq!(o[1].1, Json::Arr(vec![Json::Bool(true), Json::Null, Json::Str("éé\n".into())]));
        assert_eq!(pretty(&v, None), "{\n  \"z\": 1.50,\n  \"a\": [\n    true,\n    null,\n    \"éé\\n\"\n  ],\n  \"m\": {}\n}");
    }

    #[test]
    fn errors_have_positions() {
        let e = parse("{\n  \"a\": 1,\n  \"b\" 2\n}").unwrap_err();
        assert_eq!((e.line, e.col), (3, 7));
        assert!(parse("[1, 2] x").is_err());
        assert!(parse("\"\\ud83d\\ude00\"").unwrap() == Json::Str("😀".into()));
    }

    #[test]
    fn segments() {
        assert_eq!(key_segment("name"), ".name");
        assert_eq!(key_segment("a b"), "[\"a b\"]");
        assert_eq!(key_segment("1x"), "[\"1x\"]");
    }
}
