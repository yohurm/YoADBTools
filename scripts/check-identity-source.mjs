#!/usr/bin/env node
/**
 * 产品身份与跨层 wire 约定门禁。
 *
 * protocol 是原生身份 owner，UI 只保留无法运行前读取的模块/安全根编译期镜像。
 * system.info 回来前不展示任何 UI 自写的产品身份，避免壳和后端各自成为真相。
 */

import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

const ROOT = resolve(import.meta.dirname, "..");
const rust = readFileSync(resolve(ROOT, "core/yohu-protocol/src/identity.rs"), "utf8");
const ts = readFileSync(resolve(ROOT, "ui/packages/api/src/identity.ts"), "utf8");
const tauri = JSON.parse(readFileSync(resolve(ROOT, "app/yohu-adbtools/tauri.conf.json"), "utf8"));
const html = readFileSync(resolve(ROOT, "ui/apps/shell/index.html"), "utf8");
const failures = [];

function tauriConfigFiles() {
  const dir = resolve(ROOT, "app/yohu-adbtools");
  return readdirSync(dir)
    .filter((name) => /^tauri(?:\.[^.]+)*\.conf\.json$/.test(name))
    .map((name) => resolve(dir, name));
}

function rustConst(name) {
  const match = new RegExp(`pub const ${name}:\\s*&str\\s*=\\s*"([^"]+)"`).exec(rust);
  if (!match) throw new Error(`protocol 缺少 ${name}`);
  return match[1];
}

function rustModule(module, name) {
  const block = new RegExp(`pub mod ${module}\\s*\\{([\\s\\S]*?)\\n\\}`).exec(rust)?.[1] ?? "";
  const match = new RegExp(`pub const ${name}:\\s*&str\\s*=\\s*"([^"]+)"`).exec(block);
  if (!match) throw new Error(`protocol ${module} 缺少 ${name}`);
  return match[1];
}

function tsModule(module, name) {
  const block = new RegExp(`export const ${module}\\s*=\\s*\\{([\\s\\S]*?)\\} as const`).exec(ts)?.[1] ?? "";
  const match = new RegExp(`${name}:\\s*"([^"]+)"`).exec(block);
  if (!match) throw new Error(`UI ${module} 缺少 ${name}`);
  return match[1];
}

function check(label, actual, expected) {
  if (actual !== expected) failures.push(`${label}=${JSON.stringify(actual)}，应为 ${JSON.stringify(expected)}`);
}

check("tauri.productName", tauri.productName, rustConst("PRODUCT_NAME"));
check("tauri.identifier", tauri.identifier, rustConst("IDENTIFIER"));
check("tauri.window.title", tauri.app?.windows?.[0]?.title, rustConst("DISPLAY_NAME"));

for (const path of tauriConfigFiles()) {
  const name = path.split(/[\\/]/).pop();
  if (name === "tauri.conf.json") continue;
  const override = JSON.parse(readFileSync(path, "utf8"));
  for (const field of ["version", "productName", "identifier"]) {
    if (Object.hasOwn(override, field)) {
      failures.push(`${name} 不应声明 ${field}，产品身份由 protocol/base Tauri 配置提供`);
    }
  }
  for (const [index, window] of (override.app?.windows ?? []).entries()) {
    if (Object.hasOwn(window, "title")) {
      failures.push(`${name} app.windows[${index}].title 不应声明，窗口标题由 protocol/base Tauri 配置提供`);
    }
  }
}

for (const [uiName, rustName] of [
  ["Terminal", "TERMINAL"],
  ["Files", "FILES"],
  ["Logs", "LOGS"],
  ["Mirror", "MIRROR"],
  ["Settings", "SETTINGS"],
]) {
  check(`ModuleId.${uiName}`, tsModule("ModuleId", uiName), rustModule("module_id", rustName));
  check(`ModuleTitle.${uiName}`, tsModule("ModuleTitle", uiName), rustModule("module_title", rustName));
}

const uiRoots = [...ts.matchAll(/export const SAFETY_ROOTS = \[([^\]]+)\]/g)]
  .flatMap((match) => match[1]?.match(/"[^"]+"/g) ?? [])
  .map((value) => value.slice(1, -1));
const rustRoots = [...rust.matchAll(/pub const (SDCARD|STORAGE): &str = "([^"]+)"/g)].map(
  (match) => match[2],
);
if (JSON.stringify(uiRoots) !== JSON.stringify(rustRoots)) {
  failures.push(`SAFETY_ROOTS=${JSON.stringify(uiRoots)}，应为 ${JSON.stringify(rustRoots)}`);
}

if (!/<title><\/title>/.test(html)) {
  failures.push("index.html 不得复制产品标题，运行时标题必须由 system.info.identity 回填");
}

const fallback = /export const APP_IDENTITY: AppIdentity = \{([\s\S]*?)\n\};/.exec(ts)?.[1] ?? "";
for (const field of ["name", "display_name", "identifier", "version", "description", "copyright"]) {
  const match = new RegExp(`${field}:\\s*"([^"]*)"`).exec(fallback);
  if (!match || match[1] !== "") failures.push(`APP_IDENTITY.${field} 必须为空，不能成为身份副本`);
}

if (failures.length > 0) {
  for (const failure of failures) console.error(`check-identity-source: ${failure}`);
  process.exit(1);
}

console.log("check-identity-source: ok (protocol owner + system.info runtime projection)");
