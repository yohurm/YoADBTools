import { describe, expect, it } from "vitest";

import { washGrid, washPaint, washSpanOpen } from "./markup-wash";
describe("Markup BACKGROUND 文本节点字符格", () => {
  it("EXACT_RANGE：三格宽、字母在正中", () => {
    const grid = washGrid(10, 13);
    expect(grid).toEqual({ from: 10, span: 3 });
    expect(grid!.from + grid!.span / 2).toBe(11.5);
    expect(washGrid(10, 10)).toBeNull();
    const paint = washPaint([{ from: 10, to: 13, fill: "var(--yohu-level-i)" }]);
    expect(paint.size).toBe("calc(3 * 1ch) 100%");
    expect(paint.position).toBe("calc(10 * 1ch) 0");
    expect(paint.image).toContain("var(--yohu-level-i)");
    expect(washPaint([])).toEqual({
      image: "none",
      size: "0px 100%",
      position: "0 0",
    });
  });
});
