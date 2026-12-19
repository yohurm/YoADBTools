import { describe, expect, it } from "vitest";

import { tokenToneIsInk, tokenToneIsPlain, tokenToneIsWash } from "./token-tone";

describe("日志着色调", () => {
  it("plain / ink / wash 各判一次", () => {
    expect(tokenToneIsPlain("plain")).toBe(true);
    expect(tokenToneIsPlain("ink")).toBe(false);
    expect(tokenToneIsPlain(undefined)).toBe(false);
    expect(tokenToneIsInk("ink")).toBe(true);
    expect(tokenToneIsInk("wash")).toBe(false);
    expect(tokenToneIsWash("wash")).toBe(true);
    expect(tokenToneIsWash("plain")).toBe(false);
  });
});
