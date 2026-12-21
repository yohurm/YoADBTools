# Yohu ADB Tools — 架构（as-built）

> **状态：** 已落地（S1–S4 + 投屏主路径）；2026-08 起重规划：`yohu-runtime` ∥ `yohu-protocol` ∥ `yohu-motion`，壳 crate `yohu-adbtools`，前端壳 `@yohu/workbench`。  
> **需求：** [`docs/requirements/需求分析.md`](../requirements/需求分析.md)

**一句话：** Rust 领域核心 + Tauri 2 窗口/IPC + SolidJS WebView UI（YoUI）。交付 Windows x64、macOS 与 Linux（WebKitGTK）；投屏解码编译期选 OS 原生后端（ADR-v6-028/029/030/041），macOS = VideoToolbox + NSView，Linux 工作台可运行，投屏像素仍是 VA-API 预留。

## 文档地图

| 文档 | 内容 |
|------|------|
| [identity.md](identity.md) | 产品名 / crate / 前端包 / 路径目录单源（[ADR-v6-031](adr/ADR-v6-031.md)） |
| [layers.md](layers.md) | runtime ∥ protocol ∥ motion → domain → adb → capability → 壳 |
| [ipc.md](ipc.md) | invoke 命令、事件、背压 |
| [youi.md](youi.md) | `@yohu/ui`（对外名 YoUI） |
| [workbench.md](workbench.md) | `@yohu/workbench` + `apps/shell` |
| [modules/](modules/) | terminal / files / [preview](modules/preview.md) / logs / mirror / [download](modules/download.md) / [textparsing](modules/textparsing.md) / update / **device** / [device-wireless（方案）](modules/device-wireless.md) |
| [文件预览模块软件开发计划书](文件预览模块软件开发计划书.md) | 文件预览模块的架构、协议、缓存、测试和分阶段开发计划 |
| [adr/](adr/) | ADR-v6-001～055 |
| [UI设计系统-v6.md](UI设计系统-v6.md) | token / 密度 / 主题 |
| [动画系统-v6.md](动画系统-v6.md) | 动效（ADR-v6-017） |
| [右键菜单-v6.md](右键菜单-v6.md) | 右键引擎（ADR-v6-019） |
| [文件传输-v6.md](文件传输-v6.md) | 上下载 / 拖入拖出 / 进度 / 清单 / YoToast 传输通知 |
| [文件拖拽-v6.md](文件拖拽-v6.md) | Explorer 拖出协议细节（ADR-v6-018）；作业入口以传输文为准 |
| [剪贴板-v6.md](剪贴板-v6.md) | 文件页复制/剪切/粘贴：多格式载荷、路由、设备侧直搬、冲突策略（ADR-v6-051） |
| [投屏交互-v6.md](投屏交互-v6.md) | 投屏指针/滚轮/键盘/文本剪贴板：一帧一包、壳内状态机、双向剪贴板（ADR-v6-052） |
| [投屏粘贴-v7.md](投屏粘贴-v7.md) | 投屏粘贴：剪贴板内容模型 → 目标能力 → 计划 → 执行（ADR-v6-054） |
| [../reviews/](../reviews/) | 架构审查 / 全量复审记录（六段式） |

架构审查与复审记录见 [../reviews/](../reviews/)；ADR 索引见 [adr/README.md](adr/README.md)。

## 依赖方向（硬规则）

```text
UI → @yohu/api → IPC ← commands ← core
yohu-runtime ∥ yohu-protocol ∥ yohu-motion ∥ yohu-search（互不依赖）
yohu-domain → yohu-protocol（禁止 yohu-search）
yohu-adb → yohu-runtime + protocol + domain
yohu-{files,logsrv,mirror} → yohu-adb（设备运输）
yohu-download ∥ yohu-textparsing ∥ runtime / protocol / motion / search（零产品类型）
yohu-update → yohu-download + yohu-textparsing + protocol + runtime（禁止 adb）
yohu-adbtools = 唯一 Tauri crate（动效原语依赖 yohu-motion）
```

禁止：core 引 Tauri；capability 互引；模块引 `@yohu/workbench` / `@tauri-apps/*`；runtime 知道产品 wire 类型。
