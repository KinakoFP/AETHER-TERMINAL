import { describe, expect, it } from "vitest";
import { fuzzyFilter, fuzzyScore } from "../src/fuzzy";

describe("fuzzy", () => {
  it("trouve par sous-séquence, sans accents", () => {
    expect(fuzzyScore("nvo", "Nouvel onglet")).not.toBeNull();
    expect(fuzzyScore("theme", "Thème : Nord")).not.toBeNull();
    expect(fuzzyScore("xyz", "Nouvel onglet")).toBeNull();
  });
  it("classe les correspondances exactes et en début de mot d'abord", () => {
    const items = ["Diviser verticalement", "Rechercher dans la sortie", "Recharger la configuration"];
    expect(fuzzyFilter("rech", items, (s) => s)[0]).toBe("Rechercher dans la sortie");
    expect(fuzzyFilter("config", items, (s) => s)).toEqual(["Recharger la configuration"]);
    expect(fuzzyFilter("", items, (s) => s)).toEqual(items);
  });
});
