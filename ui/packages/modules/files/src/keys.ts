/**
 * 文件页快捷键策略：绑定表 + 远程路径复制格式。
 */

import { joinPath } from "@yohu/api";
import { whenList, whenPanel, type KeyBinding } from "@yohu/ui";

export type FilesKeyAction =
  | "select-all"
  | "copy"
  | "cut"
  | "paste"
  | "delete"
  | "refresh"
  | "go-up"
  | "open"
  | "edit-path";

export function filesKeyIsSelectAll(action: FilesKeyAction): boolean {
  return action === "select-all";
}

export function filesKeyIsCopy(action: FilesKeyAction): boolean {
  return action === "copy";
}

export function filesKeyIsCut(action: FilesKeyAction): boolean {
  return action === "cut";
}

export function filesKeyIsPaste(action: FilesKeyAction): boolean {
  return action === "paste";
}

export function filesKeyIsDelete(action: FilesKeyAction): boolean {
  return action === "delete";
}

export function filesKeyIsRefresh(action: FilesKeyAction): boolean {
  return action === "refresh";
}

export function filesKeyIsGoUp(action: FilesKeyAction): boolean {
  return action === "go-up";
}

export function filesKeyIsEditPath(action: FilesKeyAction): boolean {
  return action === "edit-path";
}

export function filesKeyIsOpen(action: FilesKeyAction): boolean {
  return action === "open";
}

export const FILES_LIST_SELECTOR = ".yohu-files__table-list";

export const FILES_KEY_BINDINGS: readonly KeyBinding<FilesKeyAction>[] = [
  { action: "select-all", key: "a", ctrl: true, when: whenList },
  { action: "copy", key: "c", ctrl: true, when: whenList },
  { action: "cut", key: "x", ctrl: true, when: whenList },
  // 粘贴落点是当前目录，不要求列表有焦点（列表可能为空）。
  { action: "paste", key: "v", ctrl: true, when: whenPanel },
  { action: "delete", key: "delete", when: whenList },
  { action: "open", key: "enter", when: whenList },
  { action: "go-up", key: "backspace", when: whenList },
  { action: "refresh", key: "f5", when: whenPanel },
  { action: "edit-path", key: "l", ctrl: true, when: whenPanel },
];

export function copyRemotePaths(dir: string, names: readonly string[]): string {
  return names.map((name) => joinPath(dir, name)).join("\n");
}
