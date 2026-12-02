import { describe, expect, it } from "vitest";
import { parseOsc133, parseOsc52, parseOsc6973, parseOsc7, parseOsc9 } from "../src/osc";

describe("osc", () => {
  it("OSC 7", () => {
    expect(parseOsc7("file://pc/home/moi/projets%20x")).toBe("/home/moi/projets x");
    expect(parseOsc7("file://pc/C:/Users/moi")).toBe("C:/Users/moi");
    expect(parseOsc7("http://x")).toBeNull();
  });
  it("OSC 9;9", () => {
    expect(parseOsc9('9;"C:\\Users\\moi"')).toBe("C:\\Users\\moi");
    expect(parseOsc9("9;C:\\x")).toBe("C:\\x");
    expect(parseOsc9("4;1;50")).toBeNull();
  });
  it("OSC 133;D", () => {
    expect(parseOsc133("D;0")).toEqual({ kind: "end", code: 0 });
    expect(parseOsc133("D;127")).toEqual({ kind: "end", code: 127 });
    expect(parseOsc133("D")).toEqual({ kind: "end", code: null });
    expect(parseOsc133("A")).toBeNull();
  });
});

describe("OSC 52 et 6973", () => {
  it("décode une copie en UTF-8", () => {
    expect(parseOsc52("c;" + btoa(unescape(encodeURIComponent("café ✓"))))).toBe("café ✓");
    expect(parseOsc52(";aGk=")).toBe("hi");
  });
  it("refuse la lecture et les données invalides", () => {
    expect(parseOsc52("c;?")).toBeNull();
    expect(parseOsc52("c;%%%")).toBeNull();
    expect(parseOsc52("x;aGk=")).toBeNull();
    expect(parseOsc52("pasdepointvirgule")).toBeNull();
  });
  it("n'ouvre que des profils", () => {
    expect(parseOsc6973("open;ssh-prod")).toEqual({ kind: "open", profile: "ssh-prod" });
    expect(parseOsc6973("open;../x y")).toBeNull();
    expect(parseOsc6973("run;rm")).toBeNull();
  });
});
