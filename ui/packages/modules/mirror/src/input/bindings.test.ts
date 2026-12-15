import { describe, expect, it } from "vitest";
import { matchesChord } from "@yohu/ui";

import { bindingApplies, MIRROR_BINDINGS, MIRROR_SHORTCUT_CHORDS, mirrorShortcutMatches } from "./bindings";

/**
 * P3-i / P3-l / P3-m / P3-n 的**语义层**断言。
 *
 * `MirrorView` 里的焦点态门控（`bindingApplies(binding, focus.current)`）在
 * `control-ready.test.ts` 钉结构；这里断言绑定表本身、焦点态资格与 `matchesChord`
 * 的组合，保证命令修饰键（mac 的 Cmd）与 `Ctrl+Alt` 偏离都被正确识别。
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

/**
 * §7.1 三级捕获表的「焦点态资格」是绑定表的一部分。
 * 舞台焦点（未开键盘捕获）只放行 Ctrl+V——否则要么 Ctrl+V 不生效（本次缺陷），
 * 要么把 Ctrl+Alt+C 等捕获专用键也放给了舞台焦点。
 */
describe("焦点态资格（§7.1 三级表）", () => {
  function actionsIn(mode: "stage" | "capture" | "none"): string[] {
    return MIRROR_BINDINGS.filter((b) => b.action !== "escape" && bindingApplies(b, mode)).map(
      (b) => b.action,
    );
  }

  it("舞台焦点只有 Ctrl+V 归设备", () => {
    expect(actionsIn("stage")).toEqual(["paste"]);
  });

  it("键盘捕获整张表生效", () => {
    expect(actionsIn("capture")).toEqual(["paste", "copy", "cut", "injectPaste"]);
  });

  it("无焦点全部让给工作台", () => {
    expect(actionsIn("none")).toEqual([]);
    for (const b of MIRROR_BINDINGS) expect(bindingApplies(b, "none")).toBe(false);
  });

  it("每条绑定都显式声明至少一个焦点态，且不含 none", () => {
    for (const b of MIRROR_BINDINGS) {
      expect(b.modes.length).toBeGreaterThan(0);
      expect(b.modes).not.toContain("none");
    }
  });
});

describe("投屏快捷键（mirror_shortcuts 设置）", () => {
  it("Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z / Ctrl+A / Ctrl+C / Ctrl+X 都是编辑类快捷键", () => {
    for (const chord of [
      { key: "z", ctrlKey: true },
      { key: "y", ctrlKey: true },
      { key: "z", ctrlKey: true, shiftKey: true },
      { key: "a", ctrlKey: true },
      { key: "c", ctrlKey: true },
      { key: "x", ctrlKey: true },
    ]) {
      expect(mirrorShortcutMatches(new KeyboardEvent("keydown", chord))).toBe(true);
    }
    expect(mirrorShortcutMatches(new KeyboardEvent("keydown", { key: "z" }))).toBe(false);
    expect(mirrorShortcutMatches(new KeyboardEvent("keydown", { key: "z", ctrlKey: true, altKey: true }))).toBe(false);
  });

  it("编辑快捷键表不与 MIRROR_BINDINGS 撞 chord（Ctrl+V 只能归 paste）", () => {
    const sig = (c: { key: string; ctrl?: boolean; shift?: boolean; alt?: boolean }) =>
      `${c.key}|${Boolean(c.ctrl)}|${Boolean(c.shift)}|${Boolean(c.alt)}`;
    const taken = new Set(MIRROR_BINDINGS.map((b) => sig(b.chord)));
    for (const chord of MIRROR_SHORTCUT_CHORDS) expect(taken.has(sig(chord))).toBe(false);
    expect(MIRROR_SHORTCUT_CHORDS.some((c) => c.key === "v" && c.ctrl)).toBe(false);
  });
});
