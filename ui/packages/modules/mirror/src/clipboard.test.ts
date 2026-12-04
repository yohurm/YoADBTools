import { describe, expect, it } from "vitest";

import { clipboardToast } from "./clipboard";
import { FocusState } from "./input/focus";

describe("剪贴板 toast 判定", () => {
  it("设备→本机成功", () => {
    expect(
      clipboardToast({ direction: "device_to_host", chars: 5, ok: true, truncated: false }),
    ).toEqual({ text: "已同步设备剪贴板（5 字）", tone: "neutral" });
  });

  it("设备→本机截断", () => {
    const t = clipboardToast({ direction: "device_to_host", chars: 5, ok: true, truncated: true });
    expect(t?.tone).toBe("neutral");
    expect(t?.text).toContain("已截断");
  });

  it("设备→本机失败是 danger", () => {
    const t = clipboardToast({ direction: "device_to_host", chars: 0, ok: false, truncated: false });
    expect(t?.tone).toBe("danger");
  });

  it("本机→设备成功不弹", () => {
    expect(
      clipboardToast({ direction: "host_to_device", chars: 5, ok: true, truncated: false }),
    ).toBeNull();
  });

  it("本机→设备失败不弹（走 IpcError）", () => {
    expect(
      clipboardToast({ direction: "host_to_device", chars: 0, ok: false, truncated: false }),
    ).toBeNull();
  });
});

describe("焦点与捕获", () => {
  it("无焦点不能开捕获", () => {
    const f = new FocusState();
    expect(f.setCapture(true)).toBe(false);
    expect(f.capturing).toBe(false);
  });

  it("舞台焦点可开捕获，关闭回舞台", () => {
    const f = new FocusState();
    f.focusStage();
    expect(f.setCapture(true)).toBe(true);
    expect(f.capturing).toBe(true);
    expect(f.setCapture(false)).toBe(true);
    expect(f.capturing).toBe(false);
    expect(f.current).toBe("stage");
  });

  it("失焦回 none", () => {
    const f = new FocusState();
    f.focusStage();
    f.blur();
    expect(f.current).toBe("none");
  });
});
