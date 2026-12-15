import { describe, expect, it } from "vitest";

import { mirrorFocusMode, stageHasFocus } from "./focus";

function stageWith(child: Element): HTMLElement {
  const stage = document.createElement("div");
  stage.appendChild(child);
  return stage;
}

describe("键盘归属推导（§7.1 三级表）", () => {
  it("document.activeElement 在舞台（或其内 IME sink）里才 stage", () => {
    const sink = document.createElement("div");
    const stage = stageWith(sink);
    expect(stageHasFocus(stage, stage)).toBe(true);
    expect(stageHasFocus(sink, stage)).toBe(true);
    expect(stageHasFocus(document.body, stage)).toBe(false);
    expect(stageHasFocus(null, stage)).toBe(false);
    expect(stageHasFocus(stage, null)).toBe(false);
  });

  it("capture 是舞台内的显式闩；未捕获时由 DOM 焦点推 stage/none", () => {
    expect(mirrorFocusMode(true, true)).toBe("capture");
    expect(mirrorFocusMode(true, false)).toBe("stage");
    expect(mirrorFocusMode(false, false)).toBe("none");
    expect(mirrorFocusMode(false, true)).toBe("none");
  });
});
