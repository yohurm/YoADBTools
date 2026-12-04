import { describe, expect, it } from "vitest";

import { LINES_PER_PAGE, PIXELS_PER_NOTCH, wheelUnits } from "./wheel";

describe("滚轮归一化", () => {
  it("像素模式按 PIXELS_PER_NOTCH 折格", () => {
    expect(wheelUnits({ deltaY: PIXELS_PER_NOTCH, deltaX: 0, deltaMode: 0 }).v).toBeCloseTo(1);
  });

  it("行模式一行一格", () => {
    expect(wheelUnits({ deltaY: 3, deltaX: 0, deltaMode: 1 }).v).toBeCloseTo(3);
  });

  it("页模式一页 LINES_PER_PAGE 格", () => {
    expect(wheelUnits({ deltaY: 1, deltaX: 0, deltaMode: 2 }).v).toBeCloseTo(1 / LINES_PER_PAGE);
  });

  it("方向保留（负值向下反向）", () => {
    expect(wheelUnits({ deltaY: -PIXELS_PER_NOTCH, deltaX: 0, deltaMode: 0 }).v).toBeCloseTo(-1);
  });

  it("横向轴单独计算", () => {
    const out = wheelUnits({ deltaY: 0, deltaX: PIXELS_PER_NOTCH, deltaMode: 0 });
    expect(out.h).toBeCloseTo(1);
    expect(out.v).toBeCloseTo(0);
  });
});
