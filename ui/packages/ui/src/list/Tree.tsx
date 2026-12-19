/**
 * YoTree —— 泛型树（L4 视图）。
 * HarmonyOS 对照：Tree；命令库等层级导航。
 * 受控 API：data / onSelect / expandedKeys / defaultExpandedKeys / onToggle。
 *
 * 键盘：
 * - ↑/↓ 在可见节点间移动焦点；→ 展开（有子节点时，否则移到下一节点）；← 收起（已展开时，否则移到父节点）
 * - Enter / 空格：目录开合，叶子选中（不滚动）
 *
 * ARIA：`role=tree/treeitem` + `aria-expanded` + roving tabindex（仅焦点节点 tabindex=0）。
 * 受控展开（expandedKeys）或默认展开（defaultExpandedKeys）。
 * 受控且提供 onToggle 时，开合把 key 交回调用方；没有回调则受控树不改展开。
 * 子树用 YoCollapse，关闭后仍挂载（aria-hidden），高度走 MotionSpec。
 * 选中只挂 yohu-interactive--selected + 配方 selected（项内弹出，禁止滑块换行）。
 */
import { For, Show, createMemo, createSignal } from "solid-js";
import type { JSX } from "solid-js";
import { Icon, type IconName } from "../icons";
import { Layout } from "../tokens/layout";
import { YoCollapse } from "../motion/engines/collapse";
import { flattenVisible, treeActivateIsToggle, treeHasChildren, treeKeySelector } from "./tree-model";
import {
  isTreeControlled,
  isTreeExpanded,
  resolveTreeKeyAction,
  toggleExpandedSet,
  treeActionIsFocus,
  treeActionIsToggle,
  treeRowAttrs,
} from "./tree-policy";
import "./Tree.css";

export interface TreeNode<T = unknown> {
  /** 节点唯一 key */
  key: string;
  /** 显示标签 */
  label: string;
  /** 可选图标 */
  icon?: IconName;
  /** 子节点 */
  children?: TreeNode<T>[];
  /** 业务数据 */
  data?: T;
  /** 尾部徽章文案；绘制由 YoTree.renderBadge 组合，树不 import YoBadge */
  badge?: string;
  /** 无障碍名（如完整命令模板）；不画气泡 */
  title?: string;
}

export interface YoTreeProps<T = unknown> {
  /** 树数据 */
  data: TreeNode<T>[];
  /** 受控展开 key（提供时为受控模式） */
  expandedKeys?: string[] | Set<string>;
  /** 默认展开 key（非受控模式） */
  defaultExpandedKeys?: string[];
  /** 受控开合。提供后目录行 / 箭头 / 键盘把 key 交回，树不改本地展开。 */
  onToggle?: (key: string) => void;
  /** 选中回调 */
  onSelect?: (key: string, node: TreeNode<T>) => void;
  /** 行高（px）；缺省走 --yohu-row-height-header，禁止套数据行 --yohu-row-height */
  rowHeight?: number;
  /** 调用方组合徽章（如 YoBadge）。缺省画纯文案。 */
  renderBadge?: (text: string) => JSX.Element;
}

/**
 * 渲染一棵可展开/选中的树。
 */
export function YoTree<T = unknown>(props: YoTreeProps<T>): JSX.Element {
  const [expanded, setExpanded] = createSignal<ReadonlySet<string>>(new Set(props.defaultExpandedKeys ?? []));
  const [selected, setSelected] = createSignal<string | null>(null);
  const [focusedKey, setFocusedKey] = createSignal<string | null>(null);
  let root: HTMLDivElement | undefined;

  const isExpanded = (key: string): boolean => isTreeExpanded(key, props.expandedKeys, expanded());

  const toggle = (key: string): void => {
    if (isTreeControlled(props.expandedKeys)) {
      props.onToggle?.(key);
      return;
    }
    setExpanded((prev) => toggleExpandedSet(prev, key));
  };

  const select = (node: TreeNode<T>): void => {
    setSelected(node.key);
    props.onSelect?.(node.key, node);
  };

  const rows = createMemo(() => flattenVisible(props.data, isExpanded));

  function treeRememberFocus(key: string): void {
    setFocusedKey(key);
  }

  const focusKey = (key: string): void => {
    treeRememberFocus(key);
    const el = root?.querySelector<HTMLElement>(treeKeySelector(key));
    el?.focus();
  };

  const onTreeKeyDown = (event: KeyboardEvent): void => {
    const action = resolveTreeKeyAction(event.key, rows(), focusedKey(), selected(), isExpanded);
    if (!action) return;
    event.preventDefault();
    if (treeActionIsFocus(action)) {
      focusKey(action.key);
      return;
    }
    const current = rows().find((row) => row.node.key === action.key)?.node;
    if (!current) return;
    if (treeActionIsToggle(action)) {
      toggle(current.key);
      return;
    }
    select(current);
  };

  const renderNodes = (nodes: TreeNode<T>[], depth: number): JSX.Element => (
    <For each={nodes}>
      {(node) => {
        const hasChildren = treeHasChildren(node);
        const expandedNow = (): boolean => hasChildren && isExpanded(node.key);
        const attrs = () =>
          treeRowAttrs({
            key: node.key,
            selectedKey: selected(),
            focusedKey: focusedKey(),
            hasChildren,
            expanded: expandedNow(),
          });
        return (
          <>
            <div
              data-tree-key={node.key}
              class="yohu-tree__row yohu-interactive yohu-recipe-selected yohu-focus-ring--inset"
              classList={{
                "yohu-interactive--selected": attrs().selected,
              }}
              role="treeitem"
              aria-expanded={attrs()["aria-expanded"]}
              aria-selected={attrs()["aria-selected"]}
              // 组节点没有完整命令标题时仍必须有稳定的无障碍名称。
              // UIA 选择器按该名称找组，再通过 ExpandCollapsePattern 开合。
              aria-label={node.title ?? node.label}
              tabindex={attrs().tabindex}
              style={{
                "padding-left": `calc(${depth} * var(--yohu-space-lg))`,
              }}
              onClick={() => {
                treeRememberFocus(node.key);
                if (treeActivateIsToggle(hasChildren)) {
                  toggle(node.key);
                  return;
                }
                select(node);
              }}
            >
              {hasChildren ? (
                <button
                  type="button"
                  class="yohu-tree__chevron"
                  aria-label={expandedNow() ? "收起" : "展开"}
                  tabindex={-1}
                  onClick={(event) => {
                    event.stopPropagation();
                    treeRememberFocus(node.key);
                    toggle(node.key);
                  }}
                >
                  <span classList={{ "yohu-recipe-tree-chevron": true, "yohu-recipe-tree-chevron--open": expandedNow() }}>
                    <Icon name="chevron-down" size={Layout.IconInline} />
                  </span>
                </button>
              ) : (
                <span class="yohu-tree__chevron" data-leaf="" />
              )}
              {node.icon ? <Icon name={node.icon} size={Layout.IconSm} /> : null}
              <span class="yohu-tree__label">{node.label}</span>
              {node.badge ? (
                props.renderBadge ? (
                  props.renderBadge(node.badge)
                ) : (
                  <span class="yohu-tree__badge">{node.badge}</span>
                )
              ) : null}
            </div>
            <Show when={hasChildren}>
              <YoCollapse open={expandedNow()}>{renderNodes(node.children!, depth + 1)}</YoCollapse>
            </Show>
          </>
        );
      }}
    </For>
  );

  return (
    <div
      ref={root}
      class="yohu-tree"
      role="tree"
      aria-label="树"
      tabindex={0}
      onKeyDown={onTreeKeyDown}
      style={
        props.rowHeight !== undefined ? { "--yohu-tree-row-height": `${props.rowHeight}px` } : undefined
      }
    >
      {renderNodes(props.data, 0)}
    </div>
  );
}
