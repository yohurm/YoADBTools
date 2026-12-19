#!/usr/bin/env node
/**
 * Core 依赖方向门禁。
 *
 * 依赖图是产品架构的一部分，不能只靠 README 约定。这个检查只看 workspace
 * crate 的正常依赖，不把测试 fixture 的 dev-dependency 当成生产链路。
 */

import { spawnSync } from "node:child_process";

const result = spawnSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
  encoding: "utf8",
});

if (result.status !== 0) {
  process.stderr.write(result.stderr || "check-core-deps: cargo metadata 失败\n");
  process.exit(result.status ?? 1);
}

const metadata = JSON.parse(result.stdout);
const coreNames = new Set([
  "yohu-runtime",
  "yohu-protocol",
  "yohu-motion",
  "yohu-search",
  "yohu-domain",
  "yohu-adb",
  "yohu-logsrv",
  "yohu-files",
  "yohu-mirror",
  "yohu-download",
  "yohu-textparsing",
  "yohu-update",
]);

const allowed = {
  "yohu-runtime": [],
  "yohu-protocol": [],
  "yohu-motion": [],
  "yohu-search": [],
  "yohu-textparsing": [],
  "yohu-download": [],
  "yohu-domain": ["yohu-protocol"],
  "yohu-adb": ["yohu-domain", "yohu-protocol", "yohu-runtime"],
  "yohu-logsrv": ["yohu-adb", "yohu-domain", "yohu-protocol"],
  "yohu-files": ["yohu-adb", "yohu-domain", "yohu-protocol"],
  "yohu-mirror": ["yohu-adb", "yohu-protocol", "yohu-runtime"],
  "yohu-update": ["yohu-download", "yohu-protocol", "yohu-runtime", "yohu-textparsing"],
};

const failures = [];
for (const pkg of metadata.packages) {
  if (!coreNames.has(pkg.name)) continue;
  const expected = new Set(allowed[pkg.name] ?? []);
  const productionDeps = pkg.dependencies
    .filter((dep) => dep.kind == null && coreNames.has(dep.name))
    .map((dep) => dep.name);
  for (const dep of productionDeps) {
    if (!expected.has(dep)) {
      failures.push(`${pkg.name} 禁止依赖 ${dep}`);
    }
  }
  for (const dep of expected) {
    if (!productionDeps.includes(dep)) {
      failures.push(`${pkg.name} 缺少声明的生产依赖 ${dep}`);
    }
  }
}

if (failures.length > 0) {
  for (const failure of failures) console.error(`check-core-deps: ${failure}`);
  process.exit(1);
}

console.log("check-core-deps: ok");
