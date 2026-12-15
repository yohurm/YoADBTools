#!/usr/bin/env node
/**
 * 开发构建磁盘预算（ADR-v6-053）。
 *
 * 根 `Cargo.toml` 的 dev profile 必须保持收紧：默认 dev = debug 2（全量调试信息）
 * + incremental = true 会把 `target/debug` 撑到几十 GB。三条缺一即失败。
 * 只读 Cargo.toml 文本，不跑 cargo。
 */

import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const ROOT = resolve(import.meta.dirname, "..");
const text = readFileSync(resolve(ROOT, "Cargo.toml"), "utf8");

const sections = new Map();
let current = "";
for (const line of text.split(/\r?\n/)) {
  const header = line.match(/^\[(.+?)\]\s*$/);
  if (header) {
    current = header[1].trim();
    sections.set(current, "");
    continue;
  }
  if (sections.has(current)) sections.set(current, `${sections.get(current)}\n${line}`);
}

const dev = sections.get("profile.dev") ?? "";
const deps = sections.get('profile.dev.package."*"') ?? "";

const failures = [];
if (!/^\s*debug\s*=\s*"line-tables-only"\s*$/m.test(dev)) {
  failures.push('[profile.dev] 缺 debug = "line-tables-only"（本工作区 crate 只留行表）');
}
if (!/^\s*incremental\s*=\s*false\s*$/m.test(dev)) {
  failures.push("[profile.dev] 缺 incremental = false（target/debug/incremental 是第二份）");
}
if (!/^\s*debug\s*=\s*false\s*$/m.test(deps)) {
  failures.push('[profile.dev.package."*"] 缺 debug = false（依赖不带调试信息）');
}

if (failures.length > 0) {
  for (const failure of failures) console.error(`check-cargo-profile: ${failure}`);
  process.exit(1);
}
console.log("check-cargo-profile: ok");
