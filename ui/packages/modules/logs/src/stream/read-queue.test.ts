import { describe, expect, it, vi } from "vitest";
import { createReadQueue } from "./read-queue";

function deferred() {
  let resolve!: () => void;
  const done = new Promise<void>(finish => { resolve = finish; });
  return { done, resolve };
}

describe("会话读取队列", () => {
  it("水位风暴合并为一个在途请求和一次追尾", async () => {
    const slow = deferred();
    const read = vi.fn().mockImplementationOnce(() => slow.done);
    const queue = createReadQueue(read);
    const run = queue.request(1, "append");
    for (let burst = 0; burst < 10000; burst++) queue.request(1, "append");
    expect(read).toHaveBeenCalledTimes(1);
    slow.resolve();
    await run;
    expect(read).toHaveBeenCalledTimes(2);
  });

  it("同一方向分页复用请求，切过滤后旧页与待办一起作废", async () => {
    const slow = deferred();
    const committed: string[] = [];
    const queue = createReadQueue(async (_id, kind, current) => {
      if (kind === "older") await slow.done;
      if (current()) committed.push(kind);
    });
    const page = queue.request(1, "older");
    expect(queue.request(1, "older")).toBe(page);
    void queue.request(1, "append");
    await queue.request(1, "replace");
    slow.resolve();
    await page;
    expect(committed).toEqual(["replace"]);
  });

  it("不同窗口互不等待，关闭窗口后迟到的响应无效", async () => {
    const pending = deferred();
    const committed: number[] = [];
    const queue = createReadQueue(async (id, _kind, current) => {
      if (id === 1) await pending.done;
      if (current()) committed.push(id);
    });
    const closing = queue.request(1, "newer");
    await queue.request(2, "append");
    queue.invalidate(1);
    pending.resolve();
    await closing;
    expect(committed).toEqual([2]);
  });
});
