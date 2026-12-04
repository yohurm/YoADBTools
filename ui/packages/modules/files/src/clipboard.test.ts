import { describe, expect, it } from "vitest";

import { copyNoteTone, treeFaultText } from "./clipboard";

/**
 * 目录树触顶的提示句（ADR-v6-051 §6.5）。
 *
 * 关键语义：触顶**不是复制失败**——只丢系统文件格式，应用内粘贴仍可用。
 * 这句话必须同时说出「为什么」和「还能做什么」。
 */
describe("treeFaultText", () => {
  it("树触顶说明上限并指出仍可应用内粘贴", () => {
    const text = treeFaultText({ kind: "tree_limit", limit: 4096 });
    expect(text).toContain("4096");
    expect(text).toContain("仅应用内可粘贴");
  });

  it("层级触顶同样点名层数", () => {
    const text = treeFaultText({ kind: "tree_depth", depth: 24 });
    expect(text).toContain("24");
    expect(text).toContain("仅应用内可粘贴");
  });

  it("非树故障也给出兜底句，不留空串", () => {
    const text = treeFaultText({ kind: "remote_failed", path: "/sdcard/a" });
    expect(text.length).toBeGreaterThan(0);
    expect(text).toContain("仅应用内可粘贴");
  });

  it("不把触顶说成复制失败", () => {
    for (const fault of [
      { kind: "tree_limit", limit: 4096 } as const,
      { kind: "tree_depth", depth: 24 } as const,
    ]) {
      expect(treeFaultText(fault)).not.toContain("失败");
    }
  });
});

/**
 * 语气分流：降级走 info，真失败走 error。
 *
 * 这条挡的是「把所有复制提示都当错误弹」——树触顶时私有格式照写，
 * 用户不该看到红色错误。
 */
describe("copyNoteTone", () => {
  it("树触顶按提示弹", () => {
    expect(copyNoteTone(treeFaultText({ kind: "tree_limit", limit: 4096 }))).toBe("info");
    expect(copyNoteTone(treeFaultText({ kind: "tree_depth", depth: 24 }))).toBe("info");
  });

  it("真失败按错误弹", () => {
    expect(copyNoteTone("剪贴板里没有可粘贴的内容")).toBe("error");
    expect(copyNoteTone("先选一台在线设备")).toBe("error");
    expect(copyNoteTone("路径不在安全根内")).toBe("error");
  });
});
