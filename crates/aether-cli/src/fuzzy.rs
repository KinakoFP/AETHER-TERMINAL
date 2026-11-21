//! Recherche floue par sous-séquence (même règle que la palette de commandes).

/// Minuscules sans accents courants (« thème » trouvé avec « theme »).
pub fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'À' | 'Â' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'î' | 'ï' | 'Î' | 'Ï' => 'i',
            'ô' | 'ö' | 'Ô' | 'Ö' => 'o',
            'ù' | 'û' | 'ü' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            c => c.to_ascii_lowercase(),
        })
        .collect()
}

fn is_boundary(c: char) -> bool {
    c.is_whitespace() || matches!(c, '.' | '-' | '_' | ':' | '/' | '\\' | '(')
}

/// Score d'une correspondance ; `None` si `query` n'est pas une sous-séquence de `text`.
/// Bonus pour les caractères consécutifs, les débuts de mot et la sous-chaîne exacte.
pub fn score(query: &str, text: &str) -> Option<i32> {
    let q: Vec<char> = fold(query.trim()).chars().filter(|c| !c.is_whitespace()).collect();
    if q.is_empty() {
        return Some(0);
    }
    let t: Vec<char> = fold(text).chars().collect();
    let mut score = 0i32;
    let mut ti = 0usize;
    let mut prev: Option<usize> = None;
    for &ch in &q {
        let found = (ti..t.len()).find(|&i| t[i] == ch)?;
        if prev.is_some_and(|p| found == p + 1) {
            score += 5;
        }
        if found == 0 || is_boundary(t[found - 1]) {
            score += 8;
        }
        score -= (found - ti).min(10) as i32;
        prev = Some(found);
        ti = found + 1;
    }
    let needle: String = q.iter().collect();
    if fold(text).contains(&needle) {
        score += 20;
    }
    Some(score)
}

/// Indices de `items` qui correspondent, du meilleur au moins bon (ordre
/// d'origine en cas d'égalité).
pub fn filter(query: &str, items: &[String]) -> Vec<usize> {
    if query.trim().is_empty() {
        return (0..items.len()).collect();
    }
    let mut hits: Vec<(i32, usize)> = items.iter().enumerate().filter_map(|(i, s)| score(query, s).map(|sc| (sc, i))).collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subsequence_and_ranking() {
        assert!(score("cfg", "config.toml").is_some());
        assert!(score("xyz", "config.toml").is_none());
        let items: Vec<String> = ["app/tauri.conf.json", "config/plugins.toml", "config/appearance.toml"].iter().map(|s| s.to_string()).collect();
        assert_eq!(filter("conf app", &items)[0], 2);
        assert_eq!(filter("", &items), vec![0, 1, 2]);
        assert!(score("theme", "Thème").is_some());
    }
}
