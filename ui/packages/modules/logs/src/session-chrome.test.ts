import { describe, expect, it } from "vitest";

import {
  sessionCaptureButton,
  sessionCaptureButtonTone,
  sessionCaptureLabel,
  sessionCaptureOccupies,
  sessionCaptureIsLive,
  sessionCapturePhase,
  sessionEmptyView,
  sessionEmptyIsWait,
  sessionPhaseIsLive,
  sessionStatusTone,
  sessionTabDot,
} from "./session-chrome";

describe("sessionCapturePhase", () => {
  it("采集订阅优先于启动中", () => {
    expect(sessionCapturePhase({ capturing: true, starting: true })).toBe("live");
    expect(sessionCapturePhase({ capturing: false, starting: true })).toBe("starting");
    expect(sessionCapturePhase({ capturing: false, starting: false })).toBe("stopped");
    expect(sessionCaptureIsLive({ capturing: true, starting: true })).toBe(true);
    expect(sessionCaptureIsLive({ capturing: false, starting: true })).toBe(false);
  });
});

describe("session chrome", () => {
  it("Tab 圆点、状态行、空态只认采集相", () => {
    expect(sessionTabDot("live")).toEqual({ tone: "success" });
    expect(sessionTabDot("starting")).toEqual({ tone: "accent" });
    expect(sessionTabDot("stopped")).toBeUndefined();
    expect(sessionCaptureLabel("live")).toBe("采集中");
    expect(sessionCaptureLabel("starting")).toBe("启动中");
    expect(sessionCaptureLabel("stopped")).toBe("已停止");
    expect(sessionCaptureButton("starting")).toBe("取消启动");
    expect(sessionCaptureButton("live")).toBe("停止");
    expect(sessionCaptureButton("stopped")).toBe("开始");
    expect(sessionCaptureButtonTone("stopped")).toBe("accent");
    expect(sessionCaptureButtonTone("starting")).toBe("danger");
    expect(sessionCaptureOccupies("starting")).toBe(true);
    expect(sessionCaptureOccupies("stopped")).toBe(false);
    expect(sessionEmptyView("stopped", false)).toMatchObject({ kind: "idle", title: "未采集", action: "开始采集" });
    expect(sessionEmptyView("stopped", true).kind).toBe("filtered");
    expect(sessionEmptyView("starting", true).kind).toBe("wait");
    expect(sessionEmptyView("live", false).kind).toBe("wait");
    expect(sessionStatusTone("live")).toBe("success");
    expect(sessionStatusTone("stopped")).toBe("offline");
    expect(sessionPhaseIsLive("live")).toBe(true);
    expect(sessionPhaseIsLive("starting")).toBe(false);
    expect(sessionEmptyIsWait(sessionEmptyView("starting", false))).toBe(true);
    expect(sessionEmptyIsWait(sessionEmptyView("stopped", false))).toBe(false);
  });
});
