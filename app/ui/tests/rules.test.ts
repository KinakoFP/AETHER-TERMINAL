import { describe, expect, it } from "vitest";
import { emptyRule, matches, ruleEffects, sshHostOf, sshHostOfCommand, type PaneFacts } from "../src/rules";

const facts = (f: Partial<PaneFacts>): PaneFacts => ({ profile: "pwsh", cwd: "C:\\projets\\client", command: null, title: "pwsh", ssh: null, ...f });

describe("règles de fenêtres", () => {
  it("trouve l'hôte SSH d'une commande", () => {
    expect(sshHostOfCommand("ssh -p 2222 -i ~/.ssh/k moi@srv-prod-01 uptime")).toBe("moi@srv-prod-01");
    expect(sshHostOfCommand("TERM=xterm ssh srv")).toBe("srv");
    expect(sshHostOfCommand("C:\\Windows\\System32\\OpenSSH\\ssh.exe box")).toBe("box");
    expect(sshHostOfCommand("echo ssh srv")).toBeNull();
    expect(sshHostOfCommand("git status")).toBeNull();
    expect(sshHostOf(["-l", "root", "web"])).toBe("web");
  });

  it("expression invalide : cherchée telle quelle, sans casse", () => {
    expect(matches("PROD", "srv-prod")).toBe(true);
    expect(matches("a(b", "xa(bx")).toBe(true);
    expect(matches("x", null)).toBe(false);
  });

  it("toutes les conditions doivent correspondre, la dernière règle l'emporte", () => {
    const rules = [
      { ...emptyRule(), name: "SSH", ssh: "prod", border: "#ff0000", label: "PROD", confirm_close: true },
      { ...emptyRule(), name: "Client", cwd: "projets[\\\\/]client", border: "#00ff00", opacity: 0.8 },
      { ...emptyRule(), name: "Docker", command: "^docker", cwd: "ailleurs", label: "docker" },
      { ...emptyRule(), name: "Off", profile: "pwsh", label: "jamais", enabled: false },
    ];
    expect(ruleEffects(rules, facts({})).names).toEqual(["Client"]);
    const fx = ruleEffects(rules, facts({ ssh: "srv-prod" }));
    expect(fx.names).toEqual(["SSH", "Client"]);
    expect([fx.border, fx.label, fx.opacity, fx.confirm_close]).toEqual(["#00ff00", "PROD", 0.8, true]);
    expect(ruleEffects(rules, facts({ command: "docker ps" })).label).toBeNull();
    // Une règle sans condition ne s'applique jamais.
    expect(ruleEffects([{ ...emptyRule(), label: "x" }], facts({})).names).toEqual([]);
  });
});
