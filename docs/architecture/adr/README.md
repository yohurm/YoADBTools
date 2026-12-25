# ADR-v6 索引

主表曾在单体 `架构设计-v6.md` §14。现以本目录为准。

| ID | 决策 | 结论 |
|----|------|------|
| 001 | 重建 | 推倒重来；v5 已下线 |
| 002 | 语言 | Rust core + TypeScript UI |
| 003 | 载体 | Tauri 2 + WebView |
| 004 | 框架 | SolidJS |
| 005 | core 边界 | core 零 Tauri |
| 006 | 采集 | 每设备一路；过滤在消费端；replay 读环 |
| 007 | 批量 IPC | 100–200ms；丢推送不丢环；投屏帧见 024 |
| 008 | ADB | sidecar 官方 adb.exe |
| 009 | 终端结果 | 只展示输入/输出；不配置成功/失败正则；wire `ok` 仅反映退出码 |
| 010 | 日志分离 | AppLog 内存环 vs logcat |
| 011 | 组件库 | YoUI / `@yohu/ui` token 单源 |
| 012 | 模块 | 静态组合；`apps/shell` 组合点 |
| 013 | 安全根 | check / check_descendant |
| 014 | 部署 | NSIS per-user + WebView2 bootstrapper；安装根见 [031](ADR-v6-031.md) |
| 015 | 投屏 | scrcpy-server 4.1 + 自写客户端 + 壳内呈现 |
| 016 | 采集控制面 | 槽位 + generation；仅 Live adopt |
| 017 | 动效 | 见 `动画系统-v6.md` |
| 018 | 拖拽 | 见 `文件拖拽-v6.md` |
| 019 | 右键 | 见 `右键菜单-v6.md` |
| 020 | 事件名 | `/` 分层；invoke 仍点分 |
| [021](ADR-v6-021.md) | 日志导出真相 | **已采纳：** 导出扫环；采集不落盘 |
| [022](ADR-v6-022.md) | 更新通道 | GitHub Releases；非 plugin-updater |
| [023](ADR-v6-023.md) | 投屏画质（旧） | **被 024 取代：** Channel + WebCodecs |
| [024](ADR-v6-024.md) | 投屏原生呈现 | 进程内系统硬解 + 嵌入表面；Windows = MF + HWND；禁止 ffmpeg.exe |
| [025](ADR-v6-025.md) | 设备状态 | 目录 ≠ 运行时；Hub 统一采样；禁模块轮询 |
| [026](ADR-v6-026.md) | 投屏舞台占用 | HWND 独占舞台像素；解码会话 ≠ 表面生命周期 |
| [027](ADR-v6-027.md) | 投屏占用 | 舞台透明洞；Windows HWND 铺满主窗客户区；可见卡片是 DComp clip（Fill=avail，Dest=contain）；Fill→Dest=`SpatialPanel`，Dest→Fill=`SpatialEnter`；侧栏禁止 SetWindowPos |
| [028](ADR-v6-028.md) | 投屏多平台后端 | 编译期 OS 原生硬解；Linux 预留；禁止 FFmpeg |
| [029](ADR-v6-029.md) | 多平台产品 | Windows + macOS 工作台；sidecar/打包/标题栏按 OS |
| [030](ADR-v6-030.md) | macOS 像素 | VideoToolbox + NSView 出画；Finder 拖出；Linux 仍预留 |
| [031](ADR-v6-031.md) | 路径家园 | 安装根 ≠ 产品家园；config / data / cache / logs |
| [032](ADR-v6-032.md) | 投屏呈现分层 | Fit / Convert / Scale / Compose / Present；`gpu.rs` 只装配；禁 libplacebo/FFmpeg |
| [033](ADR-v6-033.md) | 文件浏览会话 | FileListing 同构：工具窗 attach/detach；`DeviceShell` 是 008 补偿；失败回退短命令 |
| [034](ADR-v6-034.md) | HTTP 下载原语 | `yohu-download`；update 只编排 |
| [035](ADR-v6-035.md) | GitHub Provider | manifest → Atom → Web Latest → REST；免配额优先 |
| [036](ADR-v6-036.md) | 文本解析引擎 | `yohu-textparsing`：Html / Markdown / Xml / Plain；update 只调 API |
| [037](ADR-v6-037.md) | 命令库拖入导入 | 预览/合并在 domain；虚线只复用 YoPanel；确认框在终端 |
| [038](ADR-v6-038.md) | 盒子归组件 | 产品数据链路不改层；禁止用 prop 换掉调用方选择器 |
| [039](ADR-v6-039.md) | 命令库默认展开 | 一键 `terminal_library_expand`；默认全部折叠；指定组认 id；停留开合不写回 |
| [040](ADR-v6-040.md) | 流程标准步骤 | 每条流程单独登记；hydrate 读设置/目录/任务/投屏投影；禁止预写阶段与 `mirror.sync` |
| [041](ADR-v6-041.md) | 日志长会话 | **已采纳：** 环是唯一全文；窗口命中索引在 Rust；界面持有过滤后的文档，滚动只改可见行；滚轴按行号 |
| [042](ADR-v6-042.md) | Linux 投屏像素 | **已接受：** 有 H.264 VLD 用 libva，否则 `linux/` 私有 OpenH264 仍画进已记下的 `GtkWindow` 的 GDK 子窗口。没有 `/dev/dri` 不是永久失败。不把二进制打进 `.deb`。`Caps.id` 仍是 `vaapi`。FFmpeg 另案，本页不接受 |
| [043](ADR-v6-043.md) | Linux 工作台 | WebKitGTK + XDG / `~/.local/opt` + `.deb`；像素见 042；拖出仍不交付 |
| [044](ADR-v6-044.md) | Linux 签收 | **已接受（设计）：** OpenH264 由用户点一下才从 Cisco 单独下载；关于页分列安装根与本次程序；发布仓库保持 022 的名字，标签改为「发布仓库」；无设备与掉线沿用 025。本页不改产品代码 |
| [045](ADR-v6-045.md) | 三端安装包 CI/Release | **已接受：** CI 推 main 打 NSIS/DMG/deb；tag 汇总多平台 `update-manifest.json`；macOS 默认未签名 |
| [046](ADR-v6-046.md) | 日志解耦与 `/` Tag 缺陷 | **已采纳：** 解析层用第一个 `/`；采集服务/工作区/采集客户端单一职责；删死双轨 |
| [047](ADR-v6-047.md) | 日志深层架构 | **已采纳：** 状态机闭合、数据链路闭环、单一数据源；P0/P1 清零 |
| [048](ADR-v6-048.md) | 日志消费投影 | **已采纳（S1 落地）：** 连续 seq 游标 + 单一对账原语 + 空洞自愈；删 `bumpPage` 双代际；S2/3 收敛 reducer |
| [049](ADR-v6-049.md) | 日志实时取数 | **历史迁移依据：** 环为唯一数据源；水位事件保留；UI 原始 `log.range` 主链已由 050 取代 |
| [050](ADR-v6-050.md) | 日志数据面视口化 | **已采纳：** core 侧 `log.query` 过滤分页；UI 只持视口窗口；删全量文档/三份正文/旧审查文档 |
| [051](ADR-v6-051.md) | 文件页剪贴板 | **已实施（P0–P3）：** 一条载荷两种通道（系统格式 + 私有 `YohuDeviceFiles`）；UDMF 对齐（一 Record 多 Entry、小数据直写、退出前 3s 提交）；设备内 `cp -R`/`mv` 直搬、跨设备才过本机；粘贴任务中心一条；冲突默认改名；虚拟文件源抽 `vfiles/` |
| [052](ADR-v6-052.md) | 投屏交互 | **已实施（core+壳+UI）：** `mirror.input` 一帧一包；鼠标语义（右键/中键/滚轮）；键盘两路；设备↔本机文本剪贴板（autosync + `SET_CLIPBOARD`，`paste=false` + 转发 `Ctrl+V`）；系统剪贴板复用既有 `clipboard/` 单 owner |
| [053](ADR-v6-053.md) | 开发构建磁盘预算 | **已实施（2026-12-15）：** 根 `Cargo.toml` dev profile `debug="line-tables-only"` + `incremental=false` + `[profile.dev.package."*"] debug=false`；`scripts/check-cargo-profile.mjs` 钉 CI |
| [054](ADR-v6-054.md) | 投屏粘贴 v7 | **已接受（2026-12-15）：** 键盘归属单一真源（`document.activeElement`）+ 剪贴板内容→能力→计划→执行五层管道；P0 键盘归属已实施，P1–P4 设计定稿（[投屏粘贴-v7.md](../投屏粘贴-v7.md)） |
| [055](ADR-v6-055.md) | 文件预览资源协议与 P0 契约 | **已采纳：** 预览文件经过 `yohu-files` 安全复核后进入 `cache/previews`，WebView 只经窄 scope asset protocol 读取；协议使用 `serial + generation + id` 对账，文本、图片、音频和视频共用可取消缓存链路 |
| [056](ADR-v6-056.md) | 日志阅读与历史 | 离底冻结、设备水位、停止快照、分页与导出共用只读数据源 |
