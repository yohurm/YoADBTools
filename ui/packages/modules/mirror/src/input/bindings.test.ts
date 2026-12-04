import { describe, expect, it } from "vitest";
import { matchesChord } from "@yohu/ui";

import { MIRROR_BINDINGS } from "./bindings";

/**
 * P3-i / P3-l / P3-m 的**语义层**断言。
 *
 * `MirrorView` 里「绑定表只在捕获开启时生效」是一条门控，结构断言在
 * `control-ready.test.ts`；这里断言绑定表本身与 `matchesChord` 的组合，
 * 保证命令修饰键（mac 的 Cmd）与 `Ctrl+Alt` 偏离都被正确识别。
 */

function keyEvent(init: KeyboardEventInit & { key: string; code?: string }): KeyboardEvent {
  return new KeyboardEvent("keydown", { ...init, bubbles: true, cancelable: true });
}

function bindingFor(action: string) {
  const found = MIRROR_BINDINGS.find((b) => b.action === action);
  if (!found) throw new Error(`缺少绑定 ${action}`);
  return found;
}

describe("绑定表 × matchesChord", () => {
  it("粘贴：命令修饰键 + V 命中", () => {
    const paste = bindingFor("paste");
    // `ctrlKey` 是 DOM 的 Ctrl；在 mac 上 Cmd 也置 ctrlKey，
    // `matchesChord` 再用 `isModKey` 按平台判定。
    expect(matchesChord(keyEvent({ key: "v", ctrlKey: true }), paste.chord)).toBe(true);
    expect(matchesChord(keyEvent({ key: "v" }), paste.chord)).toBe(false);
  });

  it("粘贴：带 Shift 不命中（避免吞掉 Ctrl+Shift+V 纯文本粘贴）", () => {
    const paste = bindingFor("paste");
    expect(matchesChord(keyEvent({ key: "v", ctrlKey: true, shiftKey: true }), paste.chord)).toBe(
      false,
    );
  });

  it("复制：Ctrl+Alt+C 命中（对上游 MOD 的显式偏离）", () => {
    const copy = bindingFor("copy");
    expect(matchesChord(keyEvent({ key: "c", ctrlKey: true, altKey: true }), copy.chord)).toBe(true);
    // 只有 Ctrl 不算——那是工作台的复制。
    expect(matchesChord(keyEvent({ key: "c", ctrlKey: true }), copy.chord)).toBe(false);
  });

  it("剪切：Ctrl+Alt+X 命中，Ctrl+X 不命中", () => {
    const cut = bindingFor("cut");
    expect(matchesChord(keyEvent({ key: "x", ctrlKey: true, altKey: true }), cut.chord)).toBe(true);
    expect(matchesChord(keyEvent({ key: "x", ctrlKey: true }), cut.chord)).toBe(false);
  });

  it("Esc 不带修饰键：Ctrl+Esc 不命中", () => {
    const esc = bindingFor("escape");
    expect(matchesChord(keyEvent({ key: "Escape" }), esc.chord)).toBe(true);
    expect(matchesChord(keyEvent({ key: "Escape", ctrlKey: true }), esc.chord)).toBe(false);
  });

  it("injectPaste 与 copy/cut 共用 Ctrl+Alt 前缀但键不同", () => {
    const inject = bindingFor("injectPaste");
    expect(matchesChord(keyEvent({ key: "v", ctrlKey: true, altKey: true }), inject.chord)).toBe(true);
    const copy = bindingFor("copy");
    // 同一个 Ctrl+Alt+V 不会同时命中 copy。
    expect(matchesChord(keyEvent({ key: "v", ctrlKey: true, altKey: true }), copy.chord)).toBe(false);
  });

  it("绑定表内没有重复 chord（否则分发会撞车）", () => {
    const seen = new Set<string>();
    for (const b of MIRROR_BINDINGS) {
      const sig = `${b.chord.key}|${Boolean(b.chord.ctrl)}|${Boolean(b.chord.shift)}|${Boolean(b.chord.alt)}`;
      expect(seen.has(sig), `重复 chord: ${sig}`).toBe(false);
      seen.add(sig);
    }
  });
});
