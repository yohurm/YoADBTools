/**
 * 滚轮归一化：`deltaMode` → 格（唯一换算点）。
 *
 * 后端的定点换算在 core（`SCROLL_FP_PER_UNIT`）。本文件只把浏览器三种 `deltaMode`
 * 归一成「格」，壳不再重算。
 */

/** `deltaMode = 0`（像素）：多少像素算一格。 */
export const PIXELS_PER_NOTCH = 100;

/** `deltaMode = 2`（页）：一页算几格。 */
export const LINES_PER_PAGE = 3;

export interface WheelDelta {
  deltaY: number;
  deltaX: number;
  deltaMode: number;
}

/**
 * 归一成一格为单位的位移。方向约定：正 = 向下/向右（与 DOM `deltaY` 一致）。
 */
export function wheelUnits(delta: WheelDelta): { h: number; v: number } {
  const perUnit = (() => {
    switch (delta.deltaMode) {
      case 0:
        return PIXELS_PER_NOTCH;
      case 1:
        // 行模式：一行算一格。
        return 1;
      case 2:
        // 页模式：一页 = LINES_PER_PAGE 格，故每格 = 1/LINES_PER_PAGE 页。
        return LINES_PER_PAGE;
      default:
        return PIXELS_PER_NOTCH;
    }
  })();
  return {
    h: delta.deltaX / perUnit,
    v: delta.deltaY / perUnit,
  };
}
