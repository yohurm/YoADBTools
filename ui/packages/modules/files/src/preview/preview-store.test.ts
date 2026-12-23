import { beforeEach, describe, expect, it, vi } from "vitest";

import type { PreviewDescriptor, PreviewProgress, PreviewTicket } from "@yohu/api";
import type { PreviewEntry } from "./preview-model";

const mocks = vi.hoisted(() => ({
  open: vi.fn(),
  get: vi.fn(),
  cancel: vi.fn(),
  clear: vi.fn(),
  listeners: [] as Array<(progress: PreviewProgress) => void>,
}));

vi.mock("@yohu/api", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@yohu/api")>();
  return {
    ...actual,
    filesPreviewOpen: (...args: unknown[]) => mocks.open(...args),
    filesPreviewGet: (...args: unknown[]) => mocks.get(...args),
    filesPreviewCancel: (...args: unknown[]) => mocks.cancel(...args),
    filesPreviewClear: (...args: unknown[]) => mocks.clear(...args),
    onPreviewProgress: (handler: (progress: PreviewProgress) => void) => {
      mocks.listeners.push(handler);
      return Promise.resolve(() => undefined);
    },
  };
});

import { createPreviewStore } from "./preview-store";

const FILE: PreviewEntry = {
  name: "readme.txt",
  kind: "file",
  size: 4,
  permission: "-rw-r--r--",
  mtime: "",
};

const TICKET: PreviewTicket = { id: 7, serial: "S1", generation: 4 };
const DESCRIPTOR: PreviewDescriptor = {
  id: 7,
  name: "readme.txt",
  kind: "text",
  mime: "text/plain",
  size: 4,
  text_format: "plain",
  text: "read",
  truncated: false,
};

function progress(overrides: Partial<PreviewProgress> = {}): PreviewProgress {
  return {
    id: TICKET.id,
    serial: TICKET.serial,
    generation: TICKET.generation,
    state: "running",
    preview_kind: "text",
    bytes: 1,
    total: 4,
    ...overrides,
  };
}

let previewStore: ReturnType<typeof createPreviewStore>;

beforeEach(() => {
  previewStore = createPreviewStore();
  mocks.open.mockReset();
  mocks.get.mockReset();
  mocks.cancel.mockReset();
  mocks.cancel.mockResolvedValue(undefined);
  mocks.clear.mockReset();
  mocks.clear.mockResolvedValue(undefined);
  mocks.listeners.length = 0;
});

describe("previewStore", () => {
  it("过滤迟到事件并在 ready 后读取描述符", async () => {
    let resolveDescriptor!: (descriptor: PreviewDescriptor) => void;
    mocks.open.mockResolvedValue(TICKET);
    mocks.get.mockImplementation(
      () => new Promise<PreviewDescriptor>((resolve) => { resolveDescriptor = resolve; }),
    );

    previewStore.select(FILE, "S1", 4, "/sdcard/readme.txt");
    await vi.waitFor(() => expect(previewStore.state.ticket).toEqual(TICKET));
    expect(mocks.listeners).toHaveLength(1);

    mocks.listeners[0]!(progress({ id: 99, state: "ready" }));
    expect(previewStore.state.status).toBe("queued");

    mocks.listeners[0]!(progress({ state: "running", bytes: 2 }));
    expect(previewStore.state.status).toBe("running");
    expect(previewStore.state.progress?.bytes).toBe(2);

    mocks.listeners[0]!(progress({ state: "ready", bytes: 4 }));
    resolveDescriptor(DESCRIPTOR);
    await vi.waitFor(() => expect(previewStore.state.descriptor).toEqual(DESCRIPTOR));
    expect(previewStore.state.status).toBe("ready");
  });

  it("选择变化时取消旧任务并拒绝旧任务回写", async () => {
    const second: PreviewTicket = { id: 8, serial: "S1", generation: 4 };
    mocks.open.mockResolvedValueOnce(TICKET).mockResolvedValueOnce(second);
    mocks.get.mockReturnValue(new Promise<PreviewDescriptor>(() => undefined));

    previewStore.select(FILE, "S1", 4, "/sdcard/readme.txt");
    await vi.waitFor(() => expect(previewStore.state.ticket).toEqual(TICKET));
    previewStore.select({ ...FILE, name: "other.txt" }, "S1", 4, "/sdcard/other.txt");
    expect(mocks.cancel).toHaveBeenCalledWith(TICKET.id);
    await vi.waitFor(() => expect(previewStore.state.ticket).toEqual(second));

    mocks.listeners[0]!(progress({ id: TICKET.id, state: "ready" }));
    expect(previewStore.state.ticket).toEqual(second);
    expect(previewStore.state.status).toBe("queued");
  });

  it("清除缓存后保留当前选择并重新拉取", async () => {
    mocks.open.mockResolvedValue(TICKET);
    mocks.get.mockResolvedValue(DESCRIPTOR);
    previewStore.select(FILE, "S1", 4, "/sdcard/readme.txt");
    await vi.waitFor(() => expect(previewStore.state.ticket).toEqual(TICKET));

    await previewStore.clearCache();

    expect(mocks.clear).toHaveBeenCalledWith(TICKET.id);
    await vi.waitFor(() => expect(mocks.open).toHaveBeenCalledTimes(2));
    expect(previewStore.state.key).toBe("S1\u00004\u0000/sdcard/readme.txt");
  });
});
