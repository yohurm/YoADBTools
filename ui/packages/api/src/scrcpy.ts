/**
 * 投屏协议常量（与 yohu-protocol::scrcpy / MIRROR_MIN_LAYOUT_PX 对齐）。
 *
 * Android keycode 数值**不在 UI**：唯一表在 `yohu-protocol::identity::android_key`，
 * DOM `code` → keycode 的转换在 `yohu-domain::mirror_key`。UI 只发语义事件。
 */

/** 官方 scrcpy-server 钉死版本。 */
export const SCRCPY_SERVER_VERSION = "4.1";

/** 投屏可用区最小物理像素。 */
export const MIRROR_MIN_LAYOUT_PX = 64;

/**
 * 单批输入事件上限（`yohu-protocol::mirror::INPUT_BATCH_MAX`）。
 *
 * **权威在 core**：壳 `mirror_input` 用同一个常量拒收超长批，UI 组包按它切。
 * 两侧各有契约用例断言相等（`types.test.ts` ↔ `yohu-protocol`）。
 */
export const MIRROR_INPUT_BATCH_MAX = 32;
