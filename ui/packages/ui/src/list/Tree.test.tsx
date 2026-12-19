import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@solidjs/testing-library";
import { loadMotionCss } from "../motion/css";
import { YoTree } from "./Tree";

const here = dirname(fileURLToPath(import.meta.url));
const treeCss = readFileSync(resolve(here, "Tree.css"), "utf-8");
const motionCss = loadMotionCss();

const DATA = [
  {
    key: "root1",
    label: "根1",
    children: [
      { key: "c1", label: "子1" },
      { key: "c2", label: "子2" },
    ],
  },
  { key: "root2", label: "根2" },
];

describe("YoTree", () => {
  it("默认折叠：仅可见根节点（子节点 aria-hidden）", () => {
    render(() => <YoTree data={DATA} />);
    expect(screen.getByText("根1")).toBeTruthy();
    expect(screen.getByText("根2")).toBeTruthy();
    const child = document.querySelector('[data-tree-key="c1"]');
    expect(child?.closest(".yohu-collapse__inner")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("点击目录或箭头只开合，叶子才 onSelect", () => {
    const onSelect = vi.fn();
    render(() => <YoTree data={DATA} onSelect={onSelect} />);
    fireEvent.click(screen.getByText("根1"));
    expect(screen.getByText("子1")).toBeTruthy();
    expect(onSelect).not.toHaveBeenCalled();
    fireEvent.click(screen.getByLabelText("收起"));
    expect(document.querySelector('[data-tree-key="c1"]')?.closest(".yohu-collapse__inner")?.getAttribute("aria-hidden")).toBe(
      "true",
    );
    expect(onSelect).not.toHaveBeenCalled();
    fireEvent.click(screen.getByLabelText("展开"));
    expect(screen.getByText("子1")).toBeTruthy();
    fireEvent.click(screen.getByText("子1"));
    expect(onSelect).toHaveBeenCalledTimes(1);
    expect(onSelect).toHaveBeenCalledWith("c1", expect.objectContaining({ key: "c1" }));
  });

  it("defaultExpandedKeys 默认展开", () => {
    render(() => <YoTree data={DATA} defaultExpandedKeys={["root1"]} />);
    expect(screen.getByText("子1")).toBeTruthy();
    expect(screen.getByText("子2")).toBeTruthy();
  });

  it("受控 expandedKeys 决定展开状态", () => {
    render(() => <YoTree data={DATA} expandedKeys={["root1"]} />);
    expect(screen.getByText("子2")).toBeTruthy();
  });

  it("组节点在没有 title 时仍暴露稳定的无障碍名称", () => {
    render(() => <YoTree data={DATA} />);
    expect(document.querySelector('[data-tree-key="root1"]')?.getAttribute("aria-label")).toBe("根1");
    expect(document.querySelector('[data-tree-key="root2"]')?.getAttribute("aria-label")).toBe("根2");
  });

  it("受控且有 onToggle 时把开合交回，自己不改展开", () => {
    const onToggle = vi.fn();
    render(() => <YoTree data={DATA} expandedKeys={[]} onToggle={onToggle} />);
    fireEvent.click(screen.getByText("根1"));
    expect(onToggle).toHaveBeenCalledWith("root1");
    expect(document.querySelector('[data-tree-key="c1"]')?.closest(".yohu-collapse__inner")?.getAttribute("aria-hidden")).toBe(
      "true",
    );
    const tree = screen.getByRole("tree");
    tree.focus();
    fireEvent.keyDown(tree, { key: "ArrowRight" });
    expect(onToggle).toHaveBeenCalledWith("root1");
    expect(onToggle).toHaveBeenCalledTimes(2);
  });

  it("键盘 → 展开，← 收起", () => {
    render(() => <YoTree data={DATA} />);
    const tree = screen.getByRole("tree");
    // 初始焦点在首个可见节点（root1）
    tree.focus();
    fireEvent.keyDown(tree, { key: "ArrowRight" });
    expect(screen.getByText("子1")).toBeTruthy();
    fireEvent.keyDown(tree, { key: "ArrowLeft" });
    expect(document.querySelector('[data-tree-key="c1"]')?.closest(".yohu-collapse__inner")?.getAttribute("aria-hidden")).toBe(
      "true",
    );
  });

  it("键盘 Enter 在目录上只开合", () => {
    const onSelect = vi.fn();
    render(() => <YoTree data={DATA} onSelect={onSelect} />);
    const tree = screen.getByRole("tree");
    tree.focus();
    fireEvent.keyDown(tree, { key: "Enter" });
    expect(screen.getByText("子1")).toBeTruthy();
    expect(onSelect).not.toHaveBeenCalled();
  });

  it("键盘 ↓ 移动焦点（roving tabindex），Enter 选中", () => {
    const onSelect = vi.fn();
    render(() => <YoTree data={DATA} defaultExpandedKeys={["root1"]} onSelect={onSelect} />);
    const tree = screen.getByRole("tree");
    tree.focus();
    fireEvent.keyDown(tree, { key: "ArrowDown" }); // root1 → 子1
    expect(document.activeElement?.getAttribute("data-tree-key")).toBe("c1");
    fireEvent.keyDown(tree, { key: "Enter" });
    expect(onSelect).toHaveBeenCalledWith("c1", expect.objectContaining({ key: "c1" }));
  });

  it("点击选中只挂 yohu-interactive--selected，不另写选中色 class 配方", () => {
    render(() => <YoTree data={DATA} />);
    fireEvent.click(screen.getByText("根2"));
    const row = document.querySelector('[data-tree-key="root2"]');
    expect(row?.classList.contains("yohu-interactive--selected")).toBe(true);
    expect(row?.classList.contains("yohu-recipe-selected")).toBe(true);
    expect(row?.classList.contains("yohu-tree__row--selected")).toBe(false);
    expect(row?.getAttribute("aria-selected")).toBe("true");
    expect(document.querySelector(".yohu-tree .yohu-recipe-indicator--fill")).toBeNull();
  });

  it("树不自铺表面，底色只跟所在面板", () => {
    expect(treeCss).toMatch(/\.yohu-tree\s*\{[^}]*background-color:\s*transparent/);
    expect(treeCss).not.toMatch(/\.yohu-tree\s*\{[^}]*var\(--yohu-surface\)/);
  });

  it("行高走 header 尺，不套数据行，不被 collapse 盖成 min-content", () => {
    expect(treeCss).toContain("min-height: var(--yohu-tree-row-height, var(--yohu-row-height-header))");
    expect(treeCss).not.toMatch(/min-height:\s*var\(--yohu-row-height\)/);
    expect(treeCss).toContain("gap: var(--yohu-space-sm)");
    expect(motionCss).not.toMatch(/\.yohu-collapse__inner\s*>\s*\*[^{]*\{[^}]*min-height:\s*min-content/);
  });

  it("rowHeight 只写覆盖变量，不锁行 height", () => {
    render(() => <YoTree data={DATA} rowHeight={40} />);
    const tree = screen.getByRole("tree");
    expect(tree.style.getPropertyValue("--yohu-tree-row-height")).toBe("40px");
    expect(document.querySelector(".yohu-tree__row")?.getAttribute("style") ?? "").not.toMatch(/height:\s*40px/);
  });

  it("键盘 ← 未展开时跳到父节点", () => {
    render(() => <YoTree data={DATA} defaultExpandedKeys={["root1"]} />);
    const tree = screen.getByRole("tree");
    tree.focus();
    fireEvent.keyDown(tree, { key: "ArrowDown" }); // 焦点到子1
    fireEvent.keyDown(tree, { key: "ArrowLeft" }); // 未展开 → 父 root1
    expect(document.activeElement?.getAttribute("data-tree-key")).toBe("root1");
  });
});

describe("树记下焦点", () => {
  it("键盘与点击经 treeRememberFocus 记下焦点键", () => {
    const source = readFileSync(resolve(here, "Tree.tsx"), "utf-8");
    expect(source.split("setFocusedKey(" + "key)").length - 1).toBe(1);
    expect(source.split("setFocusedKey(" + "node.key)").length - 1).toBe(0);
    expect(source.split("function treeRememberFocus").length - 1).toBe(1);
    expect(source.split("export function treeRememberFocus").length - 1).toBe(0);
    expect(source.split("treeRememberFocus(key)").length - 1).toBe(1);
    expect(source.split("treeRememberFocus(node.key)").length - 1).toBe(2);
    expect(source.split("el?.focus()").length - 1).toBe(1);
    expect(source.split("event.stopPropagation()").length - 1).toBe(1);
    expect(source).toContain("const focusKey");
  });
});
