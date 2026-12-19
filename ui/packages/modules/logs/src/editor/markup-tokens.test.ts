import { describe, expect, it } from "vitest";

import { LOGCAT_TAG_SWATCHES, MARKUP_HIGHLIGHT_ORDER } from "./markup-tokens";
import {
  LOGCAT_TAG_SWATCHES as UI_LOGCAT_TAG_SWATCHES,
  LogcatTagLight,
} from "@yohu/ui";
/** markup.css 里 `::highlight(name)` 选择器的全部名字。 */
function cssHighlightNames(css: string): Set<string> {
  const names = new Set<string>();
  const re = /::highlight\(([^)]+)\)/g;
  let match: RegExpExecArray | null;
  while ((match = re.exec(css)) !== null) {
    names.add(match[1]!.trim());
  }
  return names;
}

describe("Markup 高亮名单与 CSS 契约", () => {;

  it("关键字 mark 排在最后（压在级别底之上），wash 级别底先登记", () => {
    const markIndex = MARKUP_HIGHLIGHT_ORDER.indexOf("yohu-log-mark");
    expect(markIndex).toBe(MARKUP_HIGHLIGHT_ORDER.length - 1);
    const firstWash = MARKUP_HIGHLIGHT_ORDER.indexOf("yohu-wash-level-v");
    expect(firstWash).toBeGreaterThanOrEqual(0);
    expect(firstWash).toBeLessThan(markIndex);
  });

  it("Logcat Tag 档数跨包单源：模块导出的 80 === @yohu/ui 档数 === LogcatTagLight.length", () => {
    expect(LOGCAT_TAG_SWATCHES).toBe(80);
    expect(UI_LOGCAT_TAG_SWATCHES).toBe(80);
    expect(LogcatTagLight).toHaveLength(80);
    expect(UI_LOGCAT_TAG_SWATCHES).toBe(LogcatTagLight.length);
    expect(LOGCAT_TAG_SWATCHES).toBe(UI_LOGCAT_TAG_SWATCHES);
  });

  it("Logcat Tag 档数覆盖 0..LOGCAT_TAG_SWATCHES-1", () => {
    for (let index = 0; index < LOGCAT_TAG_SWATCHES; index += 1) {
      expect(MARKUP_HIGHLIGHT_ORDER).toContain(`yohu-ink-logcat-tag-${index}`);
    }
    expect(MARKUP_HIGHLIGHT_ORDER).not.toContain(`yohu-ink-logcat-tag-${LOGCAT_TAG_SWATCHES}`);
  });
});
