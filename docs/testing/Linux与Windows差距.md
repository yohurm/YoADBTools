# Linux 与 Windows 产品对齐

本文记录当前实现的跨平台边界。共享业务链路由同一套 Rust core、Tauri 壳和 YoUI 模块提供，平台代码只承担窗口、呈现、剪贴板、拖出和安装器差异。日期为 2026-12-19。

## 共享链路

| 模块 | 共享架构 |
| --- | --- |
| 设备 | `yohu-adb` 扫描目录，`DeviceStatusHub` 提供运行时状态 |
| 日志 | 每设备一路 logcat，设备环是唯一正文源，`log/appended` 水位通知，UI 视口使用 `log.query` 过滤分页 |
| 文件 | `yohu-files` 负责安全根、浏览、变更和传输，模块只做状态投影 |
| 终端 | `terminal_eval` 和 `group_runs` 负责命令拆分、组编排、取消和结果归并 |
| 投屏 | `yohu-mirror` 负责 scrcpy 协议，壳负责原生呈现，模块负责输入语义和会话状态 |
| 设置与更新 | `settings_apply`、`update_runs` 和对应 core crate 负责校验、持久化、下载和终态 |

模块不按操作系统复制第二套业务实现。UI 不直接读取平台 API，平台差异经壳服务或 `@yohu/api` 契约进入模块。

## 平台差异

| 能力 | Windows | macOS | Linux |
| --- | --- | --- | --- |
| 原生呈现 | Media Foundation、D3D11、HWND | VideoToolbox、NSView | GTK/X11 呈现，OpenH264 可按设置单独下载 |
| 系统剪贴板 | OLE owner | NSPasteboard owner | GTK/桌面剪贴板接口 |
| 文件拖出 | 已实现 | 已实现 | 按 ADR-v6-042/043 保持不支持 |
| 安装与更新 | NSIS per-user 覆盖安装 | DMG 打开 | deb 交给系统安装器 |
| 启动窗口 | `native_splash` | 原生窗口启动流程 | `window_boot`，工作台 hydrate 后显示 |

投屏画面始终由原生呈现面承载。UI 只提交可用区域和控制事件，不能在 CSS 中重做平台呈现几何。Linux 没有 Windows 的 HWND 和 DComp，因此只替换承载层，保持 `Stage.dest()`、输入世代和会话生命周期契约一致。

## 验收边界

代码级验证统一执行以下命令。

```text
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
pnpm -C ui run typecheck
pnpm -C ui run lint
pnpm -C ui run test -- --run
```

真实 Explorer/Finder 往返、真实输入框投屏粘贴、Linux/macOS 原生呈现、OpenH264 下载和安装器行为需要对应平台设备验收。代码审查不能替代这些实机步骤。
