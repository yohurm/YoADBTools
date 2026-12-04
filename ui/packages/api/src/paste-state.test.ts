/**
 * 粘贴状态的单点约束：`PasteState` 字符串比较只允许出现在 `paste-state.ts`。
 *
 * 与 `transfer-state.ts` 同一纪律：判定函数是唯一主人，别处只问函数。
 */

import { describe, expect, it } from "vitest";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { pasteIsCancelled, pasteIsDone, pasteIsFailed, pasteIsRunning, pasteIsTerminal } from "./paste-state";

const HERE = dirname(fileURLToPath(import.meta.url));

describe("paste-state 判定", () => {
  it("四个状态各自唯一成立", () => {
    expect(pasteIsRunning("running")).toBe(true);
    expect(pasteIsDone("running")).toBe(false);
    expect(pasteIsFailed("running")).toBe(false);
    expect(pasteIsCancelled("running")).toBe(false);

    expect(pasteIsDone("done")).toBe(true);
    expect(pasteIsFailed("failed")).toBe(true);
    expect(pasteIsCancelled("cancelled")).toBe(true);
  });

  it("终态 = 非 running（迟到的 running 不能覆盖终态）", () => {
    expect(pasteIsTerminal("running")).toBe(false);
    for (const state of ["done", "failed", "cancelled"] as const) {
      expect(pasteIsTerminal(state), state).toBe(true);
    }
  });
});

describe("粘贴状态比较只写一处", () => {
  it("生产源里只有 paste-state.ts 比较 PasteState 字面量", () => {
    const sources = readdirSync(HERE).filter(
      (name) =>
        (name.endsWith(".ts") || name.endsWith(".tsx")) &&
        !name.includes(".test.") &&
        // 只扫与粘贴有关的源：`transfer-state.ts` 管的是 `TransferState`，与粘贴无关。
        name.includes("paste"),
    );
    expect(sources).toContain("paste-state.ts");
    for (const name of sources) {
      if (name === "paste-state.ts") continue;
      const text = readFileSync(join(HERE, name), "utf8");
      for (const literal of ['"running"', '"done"', '"failed"', '"cancelled"']) {
        const direct = new RegExp(`(===|!==)\\s*${literal}|${literal}\\s*(===|!==)`);
        expect(direct.test(text), `${name} 直接比较 ${literal}`).toBe(false);
      }
    }
  });
});
