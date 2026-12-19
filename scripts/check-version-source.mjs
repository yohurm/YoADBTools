#!/usr/bin/env node
/**
 * 产品版本单源门禁。
 *
 * Cargo workspace 是唯一版本 owner。Tauri 配置和前端 workspace 包都不应
 * 自己声明 version，否则会出现 UI、启动信息和安装包来自不同版本的情况。
 */

import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { spawnSync } from "node:child_process";

const ROOT = resolve(import.meta.dirname, "..");

function fail(message) {
  console.error(`check-version-source: ${message}`);
  process.exitCode = 1;
}

function cargoWorkspaceVersion() {
  const text = readFileSync(resolve(ROOT, "Cargo.toml"), "utf8");
  let inWorkspacePackage = false;
  for (const line of text.split(/\r?\n/)) {
    const header = line.match(/^\s*\[([^\]]+)\]\s*$/);
    if (header) {
      inWorkspacePackage = header[1] === "workspace.package";
      continue;
    }
    if (inWorkspacePackage) {
      const match = line.match(/^\s*version\s*=\s*"([^"]+)"\s*$/);
      if (match) return match[1];
    }
  }
  throw new Error("Cargo.toml 缺少 [workspace.package].version");
}

function packageJsonFiles(dir) {
  const out = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (["node_modules", "dist", ".vite"].includes(entry.name)) continue;
    const path = resolve(dir, entry.name);
    if (entry.isDirectory()) out.push(...packageJsonFiles(path));
    else if (entry.isFile() && entry.name === "package.json") out.push(path);
  }
  return out;
}

const expected = cargoWorkspaceVersion();
const failures = [];

const tauriPath = resolve(ROOT, "app/yohu-adbtools/tauri.conf.json");
const tauri = JSON.parse(readFileSync(tauriPath, "utf8"));
if (Object.hasOwn(tauri, "version")) {
  failures.push(`${tauriPath} 不应声明 version，Tauri 应从 Cargo manifest 读取`);
}

for (const path of packageJsonFiles(resolve(ROOT, "ui"))) {
  const json = JSON.parse(readFileSync(path, "utf8"));
  if (Object.hasOwn(json, "version")) {
    failures.push(`${path} 不应声明 version，前端版本应读取 system.info.identity.version`);
  }
}

const metadata = spawnSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
  cwd: ROOT,
  encoding: "utf8",
});
if (metadata.status !== 0) {
  failures.push(`cargo metadata 失败：${metadata.stderr || "unknown error"}`);
} else {
  const parsed = JSON.parse(metadata.stdout);
  for (const pkg of parsed.packages) {
    if (pkg.version !== expected) {
      failures.push(`Rust 包 ${pkg.name}=${pkg.version}，应为 workspace=${expected}`);
    }
  }
}

if (failures.length > 0) {
  for (const failure of failures) fail(failure);
  process.exit(1);
}

console.log(`check-version-source: ok (Cargo workspace ${expected})`);
