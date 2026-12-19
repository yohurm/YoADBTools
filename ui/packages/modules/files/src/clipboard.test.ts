import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ClipboardPasteTicket, PasteProgress } from "@yohu/api";

const mock = vi.hoisted(() => ({
  paste: vi.fn<() => Promise<ClipboardPasteTicket>>(),
  refresh: vi.fn(),
  notify: (_progress: PasteProgress) => {},
}));

vi.mock("@yohu/api", async (importOriginal) => ({
  ...await importOriginal<typeof import("@yohu/api")>(),
  clipboardPaste: mock.paste,
  clipboardWrite: async () => ({ formats: [], expanding: false }),
  onClipboardPaste: async (handler: typeof mock.notify) => {
    mock.notify = handler;
    return () => { mock.notify = () => {}; };
  },
  onClipboardReady: async () => () => {},
}));

vi.mock("./listing", () => ({
  browseGenerationAbsent: (generation: number) => generation === 0,
  listingStore: {
    serial: () => "S1",
    generation: () => 1,
    session: { path: "/sdcard/out" },
    entries: [{ name: "a", kind: "file", size: 1 }],
    childPathRejected: (child: { ok: boolean }) => !child.ok,
    requestListing: mock.refresh,
  },
}));

import { copyNoteTone, createClipboardStore, treeFaultText } from "./clipboard";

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

describe("文件粘贴作业与剪切标记", () => {
  const ticket: ClipboardPasteTicket = { job_id: 1, route: "device_move", planned: 1 };
  const done: PasteProgress = { job_id: 1, state: "done", done: 1, planned: 1 };

  beforeEach(() => {
    mock.paste.mockReset().mockResolvedValue(ticket);
    mock.refresh.mockReset();
  });

  async function started() {
    const store = createClipboardStore();
    await store.subscribe();
    await store.cut(["a"]);
    expect(store.state.cut).toBe(true);
    return store;
  }

  it("先收到终态，收到回执后只消费本次剪切", async () => {
    const store = await started();
    mock.paste.mockImplementationOnce(async () => {
      mock.notify(done);
      mock.notify({ ...done, state: "running", done: 0 });
      return ticket;
    });
    await store.paste();
    expect(store.state.cut).toBe(false);
    expect(store.state.copied).toEqual([]);
    expect(mock.refresh).toHaveBeenCalledWith("transfer");
    mock.notify(done);
    expect(mock.refresh).toHaveBeenCalledTimes(1);
    store.dispose();
  });

  it("同一浏览世代重新剪切相同文件，旧作业不得清掉新选择", async () => {
    const store = await started();
    await store.paste();
    await store.cut(["a"]);
    mock.notify(done);
    expect(store.state.cut).toBe(true);
    expect(store.state.copied).toEqual(["a"]);
    store.dispose();
  });

  it("下一次粘贴没有拿到回执，当前作业仍能收口", async () => {
    const store = await started();
    await store.paste();
    mock.notify({ ...done, state: "running", done: 0 });
    expect(store.busy()).toBe(true);
    mock.paste.mockRejectedValueOnce({ code: "clipboard_busy", message: "剪贴板被占用" });
    await store.paste();
    mock.notify(done);
    expect(store.busy()).toBe(false);
    expect(store.state.cut).toBe(false);
    store.dispose();
  });

  it("迟到终态不覆盖较新的粘贴进度", async () => {
    const store = await started();
    await store.paste();
    await store.cut(["a"]);
    mock.paste.mockResolvedValueOnce({ ...ticket, job_id: 2, route: "host_relay" });
    await store.paste();
    mock.notify({ ...done, job_id: 2, state: "running", done: 0 });
    mock.notify(done);
    expect(store.busy()).toBe(true);
    expect(store.state.cut).toBe(true);
    mock.notify({ ...done, job_id: 2 });
    expect(store.busy()).toBe(false);
    expect(store.state.cut).toBe(false);
    store.dispose();
  });

  it.each<PasteProgress>([
    { ...done, state: "cancelled" },
    { ...done, state: "failed" },
    { ...done, done: 0, skipped: [{ name: "a", fault: { kind: "already_exists", path: "/sdcard/a" } }] },
    { ...done, job_id: 99 },
  ])("取消、失败、跳过、未知作业不清剪切标记 %o", async (progress) => {
    const store = await started();
    await store.paste();
    mock.notify(progress);
    expect(store.state.cut).toBe(true);
    expect(store.state.copied).toEqual(["a"]);
    store.dispose();
  });

  it("普通复制和卸载后到达的事件不会消费选择", async () => {
    const store = await started();
    await store.copy(["a"]);
    mock.paste.mockResolvedValueOnce({ ...ticket, route: "host_relay" });
    await store.paste();
    mock.notify(done);
    expect(store.state.copied).toEqual(["a"]);
    await store.cut(["a"]);
    await store.paste();
    store.dispose();
    mock.notify(done);
    expect(store.state.cut).toBe(true);
  });
});
