import { describe, expect, it } from "vitest";
import { findHints, labels } from "../src/hints";

describe("findHints", () => {
  it("repère liens, chemins, hash, IP, e-mails sans chevauchement", () => {
    const hs = findHints([
      "voir https://exemple.fr/doc et src/app.ts:42",
      "commit 3fa9c1e2 par moi@exemple.fr depuis 192.168.1.20:8080",
      "PID 48213 · uuid 123e4567-e89b-12d3-a456-426614174000",
    ]);
    const kinds = hs.map((h) => `${h.row}:${h.kind}:${h.text}`);
    expect(kinds).toEqual([
      "0:url:https://exemple.fr/doc",
      "0:path:src/app.ts:42",
      "1:hash:3fa9c1e2",
      "1:email:moi@exemple.fr",
      "1:ip:192.168.1.20:8080",
      "2:number:48213",
      "2:uuid:123e4567-e89b-12d3-a456-426614174000",
    ]);
    const p = hs.find((h) => h.kind === "path")!;
    expect([p.target, p.line]).toEqual(["src/app.ts", 42]);
  });

  it("ignore les mots ordinaires et les petits nombres", () => {
    expect(findHints(["bonjour 12 fois, deadbeef n'est pas un hash"]).map((h) => h.kind)).toEqual([]);
  });
});

describe("labels", () => {
  it("une lettre tant que possible", () => {
    expect(labels(3)).toEqual(["f", "j", "d"]);
  });
  it("sans préfixe commun au-delà de l'alphabet", () => {
    for (const n of [27, 60, 200, 676]) {
      const l = labels(n);
      expect(l.length).toBe(n);
      expect(new Set(l).size).toBe(n);
      for (const a of l) for (const b of l) if (a !== b) expect(b.startsWith(a)).toBe(false);
    }
  });
});
