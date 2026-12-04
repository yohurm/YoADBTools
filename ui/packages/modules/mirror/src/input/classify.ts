/**
 * 产品策略：这段字符能否用 `INJECT_TEXT` 送。
 *
 * 服务端 `injectText` 走 `KeyCharacterMap`，非 ASCII（CJK / emoji）拿不到字形会逐字丢弃。
 * 所以只有**纯 ASCII 可打印**才走 `Text`；其余整段走剪贴板粘贴。
 */

const ASCII_PRINTABLE_MIN = 0x20;
const ASCII_PRINTABLE_MAX = 0x7e;

/** 单段文本是否全部是 ASCII 可打印字符（不含控制符 / 换行 / 非 ASCII）。 */
export function isAsciiPrintable(text: string): boolean {
  if (text.length === 0) return false;
  for (let i = 0; i < text.length; i += 1) {
    const code = text.charCodeAt(i);
    if (code < ASCII_PRINTABLE_MIN || code > ASCII_PRINTABLE_MAX) {
      return false;
    }
  }
  return true;
}

/**
 * 分类：`"text"` 走 `INJECT_TEXT`；`"clipboard"` 走粘贴（含 CJK / emoji / 控制字符）。
 * 空串返回 `null`（无动作）。
 */
export function classifyText(text: string): "text" | "clipboard" | null {
  if (text.length === 0) return null;
  return isAsciiPrintable(text) ? "text" : "clipboard";
}
