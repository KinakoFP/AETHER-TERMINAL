import { describe, expect, it } from "vitest";
import { parseOsc133, parseOsc7, parseOsc9 } from "../src/osc";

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
