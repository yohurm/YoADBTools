# Yohu-Windows-ADBTools

## 项目定位
多模块桌面设备工具工作台（Yohu ADB Tools）。**v6 全新架构（2026-08-14 定稿）：推倒重来，不兼容旧设计与旧代码**。C#/WPF（v5）已下线，不再作为实现依据。交付 Windows x64 与 macOS（ADR-v6-029/030）。

- 需求：`docs/requirements/需求分析.md`（v6 版）
- 架构：`docs/architecture/README.md`（分层/IPC/模块/ADR-v6-001～054）；右键菜单见 `docs/architecture/右键菜单-v6.md`；剪贴板见 `docs/architecture/剪贴板-v6.md`（文件页）；投屏交互见 `docs/architecture/投屏交互-v6.md`；投屏粘贴见 `docs/architecture/投屏粘贴-v7.md`

## 技术栈
- **核心**：Rust（tokio），Cargo workspace：`yohu-runtime`（进程/原子写/OS 根）∥ `yohu-protocol`（wire，零 IO）∥ `yohu-motion`（时长/曲线；Windows DComp 采样，仅壳消费）∥ `yohu-search`（目录级检索引擎：分词/命中/拼音/评分/组扩展/高亮，零产品类型）← `yohu-domain`（命令库/安全根/过滤；禁止持检索引擎）← `yohu-adb`（设备运输）← `yohu-logsrv` / `yohu-files` / `yohu-mirror`；`yohu-update` 只依赖 protocol+runtime。**core 零 Tauri 依赖**（ADR-v6-005）。`yohu-motion` / `yohu-search` 禁止进 runtime 与 domain，禁止含启动 overlay / 投屏 clip
- **桌面壳**：Tauri 2（窗口/sidecar/升级；IPC = invoke 命令 + 批量事件）；`app/yohu-adbtools` 是唯一引用 Tauri 的 crate；`commands/` 只转发，编排在 `device_catalog` / `library_store` / `group_runs`；设备运行时状态在 `yohu-adb::DeviceStatusHub`
- **UI**：TypeScript + SolidJS + Vite，pnpm workspace（`--filter`，含 `ui/turbo.json` 任务声明）：`@yohu/api`（类型化 IPC）→ `@yohu/ui`（YoUI）→ `@yohu/workbench`（壳）+ `@yohu/modules/*`
- **组件库**：YoUI / `@yohu/ui` 第一公民（公开组件 `Yo*` 标注；token 单源；lint 禁硬编码色值/字号/动效时长/圆角）；见 `docs/architecture/youi.md`
- **右键菜单（ADR-v6-019）**：引擎在 `@yohu/ui` `context-menu/`（`defineContextMenu` / `openContextMenu` / 壳唯一 `YoContextMenuHost`）；场景表按模块 `menu.ts` 收口；禁止模块自挂 `YoContextMenu`。详见 `docs/architecture/右键菜单-v6.md`
- **目标平台**：Windows 10/11 x64（WebView2）；macOS 12+（系统 WKWebView）；Linux x64/arm64（系统 WebKitGTK 4.1，ADR-v6-043）。Linux 投屏像素与拖出仍预留
- **打包**：Windows = Tauri NSIS per-user + WebView2 embedBootstrapper；macOS = `.app` / `.dmg`；Linux = `.deb`（WebKitGTK 系统依赖）。sidecar 官方 platform-tools `adb`（不重实现 ADB 协议，ADR-v6-008/029/043）

## 核心功能
1. **设备管理** — `yohu-adb` 的 `devices -l` 扫描（device/unauthorized/offline + 型号）是**目录**唯一源（空列表即无设备）；在线设备运行时状态（夜览/电量/SDK/亮屏等）由 `DeviceStatusHub` 统一采样，经 `device/status` 投影到设备栏与 `DeviceSession.deviceStatuses`（ADR-v6-025，禁止模块自轮询）；全局焦点 + 每模块选择作用域（终端 MultiOptional，文件/日志 SingleRequired）；手动刷新 + 启动预热 + 可选自动刷新（`devices_auto_refresh`，开关，默认开，周期 2 秒产品常量）
2. **命令终端** — 命令库/命令组（组下叶子为同级命令或命令块；占位符 `{0}{1}`）/多设备并行/组内串行（组条目之间无额外间隔、不因失败中断）；命令块按选定间隔顺序执行各步；结果为统一输入/输出块（`>>>` / `<<<` + 时间 + 内容，一次输入对应整段输出）；流自上而下；发送栏整栏收缩；预设命令/命令块排队后纸飞机发送；设置 `terminal_prepend_adb`（默认关）、`terminal_time_format`（默认时分秒.毫秒）、`terminal_library_expand`（默认全部折叠）；命令管理窗口（深拷贝编辑、全量提交、取消零污染；新增命令不配置成功/失败正则）
3. **文件管理** — `ls` 浏览、push/pull（`transfer/progress` 事件 200ms 节流 + 可取消）、删除/新建目录/重命名（同目录换名，落点占用先问不覆盖）；**复制/剪切/粘贴多格式剪贴板**（ADR-v6-051：系统格式 + 私有 `YohuDeviceFiles` 同时写；UDMF 规范对齐——一 Record 多 Entry、小选择 ≤16 项且 ≤8 MB 直写 `CF_HDROP`、大选择延迟渲染且**退出前 3s 内提交**；设备内 `cp -R`/`mv` 直搬零本机字节、跨设备才过本机中转；冲突默认改名不覆盖；`clipboard/ready` 回报目录树触顶）；**core 侧 SafetyRoot 强制校验**（`/sdcard`、`/storage` 子路径，拒绝 `..`，不信任 UI，ADR-v6-013）
4. **日志分析** — core **每设备一路** logcat（`adb logcat -v long,uid,year`，组装为 logd 记录）+ 设备级共享环形缓冲（`buffer_capacity` 默认 100000；窗口文档按同一上限驻留，滚动只改可见行）；日志/终端墙钟 `YYYY-MM-DD HH:mm:ss.SSS`（`canonicalize_datetime`）；文件修改时间 `YYYY-MM-DD HH:mm:ss`（`ls -lla` + `canonicalize_datetime_seconds`）；**窗口/过滤在 UI 消费端**（ADR-v6-006）：多窗口 Tab（默认 System，Scope=all；可按包名/PID 再开）；每窗口绑定 serial + capturing/fromSeq；启停只打当前窗口，设备流按窗口引用计数 0↔1 / 1↔0；切焦点不停其他设备；进程索引（`ps` 2.5s 周期）+ 包名 PID 自动重绑（历史 PID 集上限 8）；窗口第一次点开始先 `processSnapshot` 再 `fromSeq=0` 按过滤从当前环补齐；AS 风格过滤栏（级别独立精确筛选/包名含子进程开关/精确 PID/Tag 逗号多选 OR/关键字，无正则）；每窗口独立暂停（Space）与滚动挂起（离开底部视口不动，新行仍进入文档并计数）；清设备缓冲 = `logcat -c` + 清共享缓冲；导出 txt 走 core（`log.export`，当前窗口过滤后的环快照）；快捷键 Space/Ctrl+L/Ctrl+F/Ctrl+T/Ctrl+W/Ctrl+Tab；掉线只停该 serial 的采集，已画出的行保留
5. **投屏显示** — 官方 `scrcpy-server` 4.1 sidecar + `yohu-mirror` 自写客户端（USB reverse 优先，`tcp:` 默认 forward）；投屏协议 usb/wifi；帧在壳内 **系统硬解** 呈现（Windows = Media Foundation → D3D11 YUV HWND；macOS = VideoToolbox → NSView，ADR-v6-024/028/030；禁止 FFmpeg）；**舞台像素由嵌入表面独占**（空态/加载/暂停也在同一表面，ADR-v6-026）；**UI 只报 avail**（Windows：HWND 铺满主窗客户区，占用卡片 DComp clip = Fill avail / Dest contain；macOS：NSView 铺满 avail，占用卡片圆角层 = dest；缩小面积核、禁止 mip / 整数缩小 dest；fill↔dest 禁止 CSS / 运行时 `containInZone`；侧栏禁止 `SetWindowPos` 跟弹簧）；呈现五层 Fit / Convert / Scale / Compose / Present（ADR-v6-032；`gpu.rs` 只装配，核不进该文件）；默认可操作，页眉可切仅显示；设备深浅色读统一状态 Hub，不是工作台 theme；每设备一路 + generation；**输入与剪贴板（ADR-v6-052，core+壳+UI 已实施）**：**唯一入口 `mirror.input`** 一帧一包（带 generation，连续 move 合并、滚轮累加、≤32 条/包；空批与超长批记 warn 丢弃；已删 `mirror.pointer` 与 `mirror.inject`）；语义在 UI、`Stage.dest()` 映射在壳、Android keycode 与字节只在 core（`mirror_present/input/` 是唯一翻译点，`control.rs` 补齐 4.1 全部字节布局）；左键 finger 保 tap/long-press，右键 `BACK_OR_SCREEN_ON`、`Shift+右键` 转发次级按钮，中键 Home，第 4 键多任务，第 5 键通知面板（窗口内双击 → 设置面板），滚轮 `INJECT_SCROLL_EVENT`（i16 定点）；键盘 keycode+`metaState`（`yohu-domain::mirror_key` 唯一表），非 ASCII 走剪贴板粘贴；设备↔本机**文本**剪贴板双向（argv 钉 `clipboard_autosync=true`，控制通道读半走 `devicemsg` 解析且 type 0/1/2 全识别，`SET_CLIPBOARD` 字节序 `sequence → paste → len → text`，`paste=false` + 转发 `Ctrl+V` 避免双贴，`sequence` 恒 0 不解析 ack，去环靠内容幂等，系统剪贴板复用既有 `clipboard/` 单 owner，正文不进 JS 也不进 `AppEvent`，由 `mirror_clipboard.rs` 自有 task 消费四道门控）
6. **设置面板** — `adb_path`（立即）/`data_root`（重启）/`devices_auto_refresh`（开关，立即，默认开）/`buffer_capacity`（窗口立即、采集环下次启动）/`clear_device_on_start`（下次采集）/`theme`（立即，默认 system）/`density`（立即，默认 comfortable＝鸿蒙 PC）/`terminal_prepend_adb`（立即，默认关）/`terminal_library_expand`（立即，默认全部折叠；可全部展开或指定命令组 id）/`files_drop_into_folder`（立即，默认关）/`files_paste_conflict`（立即，默认 `rename`＝同名加 `(1)` 后缀；`skip`＝跳过点名；都不覆盖）/`terminal_time_format`（立即，默认 `time_millis`）/`log_time_format`（立即，默认 `datetime_millis`）/`log_color_scheme`（立即，默认 `yohu`；`logcat` = 官方 Android Studio Logcat V2）/`log_line_layout`（立即，默认 `clip`＝LogCat Soft-Wrap 关：hang 空格写入文档、超宽横滑；`wrap`＝Soft-Wrap 开，续行第 0 列）/`mirror_force_forward`（下次启动；协议/长边/码率/帧率只在投屏页）/`mirror_right_click`（立即，默认 `back`＝右键 `BACK_OR_SCREEN_ON`；`forward`＝转发次级按钮；`none`）/`mirror_middle_click`（立即，默认 `home`；`forward` / `none`）/`mirror_clipboard_sync`（立即，默认开＝设备→本机文本剪贴板同步）/`mirror_shortcuts`（立即，默认开＝舞台焦点态投屏编辑快捷键 Ctrl+Z/Y/A/C/X 等）/`mirror_openh264`（立即，默认开＝Linux 缺 H.264 VLD 时 `dlopen` 单独下载的 Cisco OpenH264）；设置根固定产品家园 `YohuAdbTools/config/`（Windows `%LOCALAPPDATA%`，macOS `~/Library/Application Support`）；安装根 Windows `%LOCALAPPDATA%\Programs\YohuAdbTools`；关于页身份与路径来自 `system.info`；检查更新后 Windows 可应用内下载 NSIS 并 `/S /UPDATE /NS` 覆盖安装，macOS 打开 DMG（`update.download` / `update.install`）

## 架构约定（v6，ADR 全量见 `docs/architecture/adr/`）
- **依赖方向**：`UI → @yohu/api → IPC ← commands ← core crates`；`yohu-runtime ∥ yohu-protocol ∥ yohu-motion ∥ yohu-search`；`yohu-adb → runtime+protocol+domain`；设备 capability → adb；`yohu-update` 禁止 adb。`yohu-domain` 禁止依赖 `yohu-search`。`apps/shell` 是唯一组合点（`registerModule`）；模块只依赖 `@yohu/api` + `@yohu/ui`。禁止 core 引用 Tauri、UI 模块互 import / 依赖 `@yohu/workbench`（`scripts/check-ui-deps.mjs`）、跨层绕过 IPC
- **批量 IPC（ADR-v6-007）**：logcat 行/传输进度 100–200ms 聚合（单批 ≤1000 行 / 512KB，先到先发），**禁逐行**；背压：下游事件队列有界，溢出**丢推送不丢环**（RingBuffer seq 单调），UI 经 `log/overflow` 提示后重新 `log.window.bind` 当前窗口补齐。**导出现状**见 ADR-v6-021（环快照，仅用户导出时落盘）。**投屏帧**不进 JS（ADR-v6-024），壳内 Present；`mirror/painted` 报首帧与 fps。**Tauri 2.9 事件名禁止点号**（ADR-v6-020），事件用 `/`（如 `log/hits`），invoke 命令名仍点分（`log.export`）
- **采集模型（ADR-v6-006/016）**：每设备至多一路 logcat 流（多设备可并行）；槽位 Empty/Starting/Live/Stopping；`start` **仅 Live adopt**，Starting/Stopping 等待；`CaptureState` 带 generation 且必达；窗口=会话订阅（serial/capturing/fromSeq），过滤/可见列表仍在 UI；设备流按窗口引用计数；切焦点不停其他设备；`start` 失败与成功均以 `log.capture.status` 快照对账；启动中可并发 `stop` 取消 Starting
- **会话与过滤**：Scope（All=System / Package / Pid）；包名匹配 = PidSet ∪ HistoryPidSet；PID 精确相等；级别精确集合（空=不限，非空=独立多选）；Tag 逗号分隔多针 OR 精确命中 / 关键字包含（OrdinalIgnoreCase）；过滤变更仅当前窗口重建可见区（且只重放 seq≥fromSeq）
- **终端结果（ADR-v6-009）**：只展示输入与输出行；不配置成功/失败正则；wire `ok` 仅反映退出码；库命令与发送栏同一 `terminal.exec`
- **应用日志 vs 设备日志严格分离（ADR-v6-010）**：设备 logcat 自持；应用操作日志内存环形（不落盘）；崩溃经 Rust panic hook 写 `logs/panic-*.log`
- **模块静态组合（ADR-v6-012）**：无插件热加载；模块 descriptor（id/title/icon/selectionMode/Component）注册进 `@yohu/workbench` 注册表
- **右键菜单（ADR-v6-019）**：场景表在各模块 `menu.ts`；`openContextMenu` 打开；壳唯一 Host。禁止 View 自挂 `YoContextMenu`
- **编辑即快照**：命令管理深拷贝编辑、保存全量提交（原子写：临时文件 + rename，损坏备份 `.corrupt-<ts>`）
- **后台任务**：长任务（采集/传输/命令组/投屏）登记任务中心，状态栏展示；退出序列 = 根 CancellationToken cancel → 任务收敛（超时 3s 强杀 adb 进程树）→ 设置 flush
- **新增模块**：实现 `ModuleDescriptor`（见 `docs/architecture/workbench.md`）→ 在 `apps/shell` 静态 `registerModule`
- **数据与路径（ADR-v6-031）**：安装根 Windows `%LOCALAPPDATA%\Programs\YohuAdbTools\`；产品家园 `%LOCALAPPDATA%\YohuAdbTools\`（`config/` `data/` `cache/` `logs/`，无管理员权限）。命令库 `data/modules/adb-terminal/config/library.json`（schemaVersion 3 only；缺文件写默认库；损坏或其他 schema 则备份后写默认库。无 v2 迁移）

## 目录结构（v6 目标，见架构文档 §4.1）
```
docs/
├── requirements/需求分析.md            # v6 需求（量化成功标准 §3）
└── architecture/                       # README.md + identity/layers/ipc/youi/workbench/modules/adr
core/
├── yohu-runtime/                       # 宿主：process / persist / os_paths（零产品类型）
├── yohu-protocol/                      # wire 类型（serde，无 IO）：DeviceInfo/LogLine/AppEvent…
├── yohu-motion/                        # 动效原语：时长/曲线；Windows 时钟与 DComp 采样（零产品 HWND、零 Tauri）
├── yohu-search/                        # 检索引擎：分词/命中/拼音/评分/组扩展/高亮（零产品类型、零 Tauri、零 domain）
├── yohu-domain/                        # 纯领域：命令库/GroupExecutor/RemotePath/SafetyRoot/设置模型
├── yohu-adb/                           # ADB 客户端：tool(sidecar)/client/parse/DeviceStatusHub（进程在 runtime）
├── yohu-logsrv/                        # 采集服务：CaptureService/RingBuffer/Batcher/ProcessIndexService
├── yohu-files/                         # 文件：browse/transfer/mutate
├── yohu-mirror/                        # 投屏：官方 scrcpy-server + 自写客户端
└── yohu-update/                        # 更新检查（GitHub Releases）
app/
└── yohu-adbtools/                      # Tauri 壳：commands(薄)/state/sidecar/panic
ui/
├── packages/
│   ├── api/                            # @yohu/api：类型化 invoke + 事件订阅
│   ├── ui/                             # YoUI / @yohu/ui：tokens + 组件 + keymap + context-menu
│   ├── workbench/                      # @yohu/workbench：壳（设备栏/导航/状态栏/设置/注册表）
│   └── modules/{terminal,files,logs,mirror}/
└── apps/shell/                         # Vite 入口（frontendDist）
tools/
├── adb sidecar（Windows：adb.exe + 两个 dll；macOS/Linux：adb）+ scrcpy-server + fake-adb
├── scrcpy-server                       # 官方 scrcpy-server 4.1（scripts/setup-scrcpy-server.ps1）
└── fake-adb/                           # 脚本化假 adb（core 集成测试 fixture）
scripts/verify-v6-{smoke,full,logs-perf}.ps1
```

## 构建命令
```bash
# Rust：构建（含 fake-adb 明文 bin，集成测试依赖）→ 测试 → 静态检查
cargo build --workspace
cargo test --workspace
cargo clippy --all-targets -- -D warnings

# 前端：依赖 / 类型检查 / 测试 / 构建
pnpm install
pnpm -C ui typecheck
pnpm -C ui test          # Vitest（消费端过滤 filter/stack/panel / 信号扫描 / 组件）
pnpm -C ui build

# 开发运行（WebView2 + dev server）
cargo tauri dev

# 发布（NSIS；WebView2 模式见架构文档 §11.2）
cargo tauri build
```

## 发布检查清单（v6 版）
1. `cargo build --workspace && cargo test --workspace` — 全部通过（含 fake-adb 集成：单流采集/世代/取消/掉线清缓冲）
2. `cargo clippy --all-targets -- -D warnings` — 0 警告
3. `pnpm -C ui typecheck && pnpm -C ui test` — 全部通过（含 @yohu/api ↔ yohu-protocol 契约测试）
4. `scripts/verify-v6-smoke.ps1` — 冒烟全绿（启动/导航/设备/设置）
5. `scripts/verify-v6-full.ps1` — 全功能联调全绿（需设备；覆盖终端/文件/日志多会话）
6. `scripts/verify-v6-logs-perf.ps1` — 性能验收：默认 10k 缓冲 + 3 会话 + 虚拟列表，批量 IPC < 16ms/批，UI 交互不掉帧
7. `cargo tauri build` — 产出 NSIS 安装包
8. 安装启动冒烟确认

## 实施状态
- 架构设计定稿（2026-08-14）；实现按 **S1–S5 strangler-fig**（架构文档 §15）推进，总工期约 9–12 周（2 人）
- **S1 骨架已落地**：Cargo workspace + Tauri 壳（`app/yohu-adbtools`，含 `log.capture.status`）+ YoUI + `@yohu/api` + `@yohu/workbench` + sidecar adb
- **S2 终端模块已落地**：命令库（默认库 3 组 9 命令，首次启动写入）/ 命令组 / 多设备并行 / 组内串行（无延时、不因失败中断）/ 命令管理窗口（快照编辑、全量提交、取消零污染）/ 占位符填值对话框 / 统一输入输出行（`>>>` / `<<<` + 时间 + 内容）/ 可收缩发送栏与排队发送；GroupProgress 回流为 IO 行
- **S3 文件模块已落地**：设备目录浏览（YoVirtualList 虚拟化）/ 上传（tauri-plugin-dialog 选文件）/ 下载（save 对话框）/ 删除（确认框 + core 侧 SafetyRoot）/ 新建目录 / 重命名（右键单选一条，`RenameDialog` 预填源名；core 只收新条目名，`sibling_rename` 拼落点，`ls -d` 问占用即 `AlreadyExists` 不覆盖）/ 传输面板（进度条/取消/状态徽章）
- **S4 日志模块已落地**：多窗口 Tab（默认 System；按包名/PID 再开，每窗口绑定设备）/ 每设备一路 `logcat -v long,uid,year` + 组装为 logd 记录 / 窗口引用计数启停 / 切焦点不停其他设备 / AS 风格过滤栏（级别独立精确筛选/Tag 逗号多选 OR/关键字，无正则）/ 进程索引重绑（历史 PID 集上限 8）/ 信号扫描（崩溃/ANR 徽章）/ 堆叠折叠 / 溢出回补（log.window.bind）/ 导出 / 快捷键（Space/Ctrl+L/F/T/W/Tab）/ 消费端过滤在 `filter.ts` + `stack.ts` + `panel.ts`
- **体积优化**：release profile 启用 lto + codegen-units=1 + strip + panic=abort → exe 6.4 MB
- **NSIS 安装包已打通**：`cargo tauri build` 产出安装包（含 sidecar adb 内嵌 + WebView2 embedBootstrapper 引导）；原生 tauri-cli（cargo install）；tauri.conf 路径约定（frontendDist 相对 config 目录、beforeX 命令 cwd=app/）；NSIS 工具链离线缓存方案（winget NSIS → `%LOCALAPPDATA%\tauri\nsis-3.11`）；scripts/build-release.ps1 全流程封装
- **fake-adb 集成测试已落地**：tools/fake-adb（脚本化假 adb，零共享状态：测试拷贝 exe + 同名 json 到独立临时目录）；yohu-logsrv 集成测试含 adopt / stop 期间 start 等世代；期间修复两个真实缺陷：run_capture 关闭通道忙循环（饿死 stderr 读任务）与 Batcher 生产端结束丢尾部批次（现冲刷 flush）
- **真机测试已落地**（motorola edge 60 pro，自动跳过无设备环境）：yohu-adb 6 用例（扫描/型号/进程/组命令端到端）、yohu-logsrv 4 用例（采集 1000 行/导出/清缓冲/导出过滤）、yohu-files 3 用例（浏览/push-pull/传输中途取消）；yohu-adb 另含 3 用例自愈式扫描（fallback.rs）
- **Phase A/B UI 打磨已落地**：三层 token + 双主题语义板 + 密度变量 + 级别板 + 动效 token（HarmonyOS 100/160/300/350ms + 标准/减速曲线，motion.ts ↔ theme.css 契约测试，lint 扩展动效时长纪律）；YoDialog/YoSelect/YoTabs/YoTree 键盘/ARIA 补全；YoVirtualList 选择模式（roving tabindex + ↑/↓/Home/End/Enter/Space + listbox/option 语义）；Dialog/Toast 入场动画（prefers-reduced-motion 降级）
- **Phase C 壳重绘已落地**：设备卡片化（surface 卡片 + 选中 accent-soft 底 + 2px accent 左边条 + listbox/option 键盘选择）；导航键盘可达（aria-current + Enter/Space）；状态栏任务悬停明细（TaskInfo.detail，core 任务中心扩展）；设置页分组卡片 + 生效徽章（立即/重启/下次采集）+ 保存 toast + adb_path 浏览按钮 + density 设置（core 全链路：protocol → settings.set / settings/changed → settingsStore → UI 应用 data-density）；壳组件测试 11 用例（vi.mock @yohu/api + plugin-dialog）
- **Phase D 三模块重绘已落地**：① 日志——官方 Document（Soft-Wrap 关 hang 空格写入文档；开则续行第 0 列）、STANDARD BOTH+AppName、无表格表头、级别条 / Fatal wash / 信号行底、检索框放大镜+accent 边框、三态空态、状态行采集指示、会话右键菜单；② 终端——统一 IO 块（一次输入一整段输出，自上而下）、发送栏整栏收缩、纸飞机发送、预设命令排队预览、设置 `terminal_prepend_adb`、命令库树命令数徽章+`adb` 模板 title（YoTree badge/title）；③ 文件——面包屑路径栏（逐级可点）、双栏（目录下钻 | 文件列表含 ls 修改时间列，core RemoteEntry.mtime 全链路）、扩展名分类色图标、传输卡片（方向图标/速度采样/终态 3s 淡出自动移除）
- **模块级测试扩展**：logs store 34 用例（窗口生命周期/System 默认/同设备引用计数/多设备并行/切焦点不停流/消费端过滤/溢出回补/掉线按 serial）+ filter/stack 用例（行级信号标记）；files 纯函数 13 用例（新增 splitPath/fileCategory）；Vitest 累计 **248** 用例；Rust 侧 ls 解析新增 mtime 断言、settings 契约 4 用例
- **验收现状**：`cargo build --workspace && cargo test --workspace` 全绿（含 7 集成 + 4 设置契约 + 13 真机）、clippy -D warnings 通过、Vitest **2946** 用例全绿、tsc -b 0 错误、`pnpm lint`（ADR-v6-011 token 纪律：色值/字号/动效时长/圆角，scripts/check-ui-tokens.mjs）通过、**verify-v6-smoke.ps1 已实际跑通**（进程存活/无 panic/sidecar 解压/默认命令库写入；期间修复 events.rs 必须在 tauri 异步运行时 spawn 的启动崩溃）
- **剪贴板三项收尾（2026-12-03）**：① `tree_fault` 降级提示接通（`treeFaultText` 说清「为什么 + 还能做什么」，`copyNoteTone` 让降级走 `info`、真失败走 `error`——树触顶私有格式照写，不是复制失败）；② 「粘贴不覆盖」统一到 `FileMutator::resolve_drop_target`，跨机 `push` 与设备内 `cp`/`mv` 共用同一探测（此前 `adb push` 会覆盖）；③ macOS 平台层按 `objc2 0.6.4` 源码逐个签名核对并修掉两处真缺陷——`NSPasteboard` 文件写入必须 `writeObjects:`（`public.file-url` 的 plist 是单个 NSURL，塞数组 Finder 不认），`objc2-foundation` 缺 `NSData` feature 导致 macOS 侧此前编译不过。macOS 无法在 Windows 交叉 `cargo check`（`objc2-exception-helper` 需 Apple clang），改用源码契约测试（`clipboard::tests::macos_contract` 4 条 + `dnd::tests::macos_contract` 4 条），任何平台都执行
- **非 ASCII 输入的正文归属（2026-12-03）**：发现并修掉一个语义错误——UI 捕获 CJK / emoji 时原来调 `pasteToDevice()`（读**本机剪贴板**送设备），而用户刚敲的字不在剪贴板里，粘出来是上一次复制的内容。新增 `mirror.clipboard.send`（`serial` + `text`，正文由调用方带来，不读剪贴板），壳侧 `mirror_clipboard::send` 与 `paste` 共用同一段 `SET_CLIPBOARD(paste=false)` + 转发 `Ctrl+V`。UI 走 `mirrorStore.sendTextToDevice`，与 `sendInput` / `pasteToDevice` 共用同一条门控表达式（`store.test.ts` 守唯一判据）。`input/classify.ts` 的分流边界由 `classify.test.ts` 10 条用例钉住：只要有一个非 ASCII（含换行/制表）就整段走剪贴板——服务端 `injectText` 拿不到字形会**逐字静默丢弃**
- **投屏交互 P0–P3 落地（2026-12-03，ADR-v6-052）**：协议层 `MirrorInputBatch`/六种 `MirrorInputEvent`/`Touch{action_button,buttons}`/`Scroll{buttons}`/`Key{repeat,meta_state}`/`Text`/`SetClipboard`/`GetClipboard` + `IpcErrorCode` 四个剪贴板码 + `AppEvent::MirrorClipboard`（**无正文**）；`yohu-domain::mirror_key`（DOM `code` → keycode、`meta_state`、`device_keycode`，数值单源 `yohu-protocol::identity::android_key`，fixture 只存常量名）；`yohu-mirror` 的 `devicemsg`（type 0/1/2 全识别，未知类型才 fault）+ `text_chan`（独立正文通道，不进 `AppEvent`）；壳 `mirror_present/input/`（`pointer`/`wheel`/`key`/`mapping` 四模块 + `InputMachine`，`inject` 改 `try_send` 不阻塞，第 5 键窗口内双击 → 设置面板）；`mirror_clipboard.rs`（四道门控 + 内容幂等去环 + 自有 task）+ `clipboard/{read,write}_text`；`mirror.input` 空批/超长批/世代不符全部丢弃。UI：`input/` 八文件（`model`/`wheel`/`classify`/`text`/`bindings`/`pump`/`focus`/`attach`）+ `menu.ts`（`mirror.stage`）+ `clipboard.ts`（toast 判定），`MirrorView` 接指针/滚轮/右键/键盘捕获/IME sink/失焦抬全部/`更多` 菜单。**已删** `mirror.pointer`、`mirror.inject`、`control_hand.rs`、`pointer.rs`、`UI AndroidKey`
- **输入专道与背压（2026-12-03，补 §10 双通道合流）**：`Cmd::Input` 从无界 `Cmd` 通道拆出独立**有界** `InputChan`（`CMD_INPUT_CAP = 8`）。丢的判据只有一条（`backend::droppable`）：该批是否**只含** `Move`/`Wheel`——纯移动批满则整批丢（下一拍还会来）；含任何离散事件（`Down`/`Up`/`Key`/`Text`/`DeviceKey`/`DeviceCommand`/`Cancel`）的批**不得丢**，满时降级转投无界 `Cmd` 通道，顺序由呈现线程「先排空输入、再排 `Cmd`」的合流保持（三平台 `drain_input` 同形）。`shutdown` 先断输入道再发 `Shutdown`（呈现线程见 `InputPoll::Stop` 即退）。用例：`backend::tests::{droppable_only_for_move_and_wheel, full_input_chan_drops_only_pure_move_batches, input_chan_disconnect_is_reported_as_stop}` + `service::tests::inject_does_not_block_when_control_channel_is_full`
- **投屏验收项补齐（2026-12-03）**：① `mirror.input` 补空批/超长批 warn 丢弃与世代不符 debug 丢弃（P0-e/f/g）；② 第 5 键双击 → `ExpandSettings`（`mapping::FifthClick`，300ms 窗口，三连击重新从单击算起；P1-g）；③ 绑定表**只在捕获开启时生效**——捕获关闭时 `Ctrl+T` 等必须能穿到工作台（P3-i 的语义修正）；④ `blur`/`visibilitychange` 抬全部并关捕获（P3-k）；⑤ 舞台补 `touch-action:none` / `user-select:none` / `draggable=false` / `lostpointercapture` / `focus({preventScroll:true})`（§9 表）；⑥ `TEXT_FLUSH_IDLE_MS` 接上空闲 flush 定时器（浏览器不发 `compositionend` 时兜底）；⑦ `scripts/verify-v6-full.ps1` 用 65 条 P0–P3 真机检查替换已过时的「投屏显示开发中页」占位项（覆盖 §14 全部 P0-a…P3-n id；P0-e/f/g/i 只走单测，脚本头注明不造步骤）
- **验收现状（终版）**：`cargo build --workspace` 0 错误 0 警告、`cargo clippy --all-targets -- -D warnings` 0 警告、Rust 单测全绿（protocol 76 / domain 122 / mirror 75 / files 45 / logsrv 94 / adb 69 / 壳 lib **340**）、`pnpm typecheck` 0 错误、Vitest **2946** 用例全绿（321 文件）、`pnpm lint` 三项通过；`mf_live::real_hevc_mf_keeps_emitting_nv12` 唯一失败是 Media Foundation HEVC 解码缓冲区硬件限制（`0xC00D36B1`，`control:false` 不经过输入/剪贴板路径）
- **投屏启动死锁修复（2026-12-04，真机复现→修复→验证）**：`ensure_surface` 里 `if let Some(bits) = lock_present(&self.inner).input_bits { self.set_input_mapping(bits) }` 让 `if let` 的临时 `MutexGuard` 活到分支结束，而 `set_input_mapping` 内部又 `lock_present(&self.inner)`——`Inner` 是 `std::sync::Mutex`，同线程二次 `lock()` 是**永久死锁**而非 panic。后果链：主线程卡在 `layout → ensure_surface`（窗口 Not Responding）→ `attach` 永远拿不到锁 → `DecodeSeat` 从未启动（`投屏解码座已启动` 零条）→ `FramePipe` 无消费者 → 帧队列恒满、每 4.5s 丢 50 帧（累计 4950+）。修法不是「把取值挪出锁」而是**结构性消除重入**：新增 `note_mapping(&mut Inner, bits) -> Option<Sender<Cmd>>`，只碰传入的 guard、自己不加锁，两个调用点（`set_input_mapping` / `ensure_surface`）都在锁内调它、发送在锁外做。回归用例 `backend::tests::surface_prime_never_holds_inner_lock_across_set_input_mapping` 按源码形状钉住（跳过注释行、只看 `mod tests` 之前的生产代码）。真机验证：`投屏解码座已启动` + `MF 解码器已启动 hevc=true d3d11=true` + `MF 首帧 1220x2712 gpu=true` + `MF 解码节拍 fed=10 decoded=10` + `投屏帧队列满` **0 条**，画面正常嵌入舞台
- **投屏 Ctrl+V 舞台焦点断链修复（2026-12-15，ADR-v6-052 §7.1 归位）**：`FocusState` 的三级模型（none/stage/capture）只有 `capturing` 被读过，`MirrorView.onStageKeyDown` 把整张绑定表包在 `if (focus.capturing)` 里 → 「舞台焦点：仅 Ctrl+V 归设备」的 `stage` 态是**没有语义的死状态**（点击设备输入框后按 Ctrl+V 无反应，只有开键盘捕获才生效）。修法不是补一句 `if`：`bindings.ts` 每条 `MirrorBinding` 声明 `modes: ("stage"|"capture")[]`（`paste` = stage+capture，其余只 capture），唯一判据 `bindingApplies(binding, focus.current)` 取代布尔门控；未命中不 preventDefault（P3-i 照旧）。补 §14 P3-n + 真机脚本 65 条 + `bindingApplies` 单测（stage 只有 paste / capture 整表 / none 全 false）
- **开发构建磁盘预算（2026-12-15，ADR-v6-053）**：dev/test profile 默认 `debug=2` + `incremental=true`，本工作区 503 包 × 15 crate 的测试目标把 `target/debug` 撑到几十 GB。根 `Cargo.toml` 三行收紧：`[profile.dev] debug="line-tables-only"` + `incremental=false` + `[profile.dev.package."*"] debug=false`（依赖不带调试信息，工作区 crate 留行表）；`scripts/check-cargo-profile.mjs` 三端 CI 钉住，改回默认即红
- **投屏粘贴架构 v7（2026-12-15，ADR-v6-054，[投屏粘贴-v7.md](docs/architecture/投屏粘贴-v7.md)）**：复测「Ctrl+V 仍不能粘」的直接断点是 `lostpointercapture`→`reportPointerLeave`→`focus.blur()` 每次点击后立刻清掉 `FocusState.stage`（上一轮把 stage 接进 `bindingApplies` 也走不到）。**P0 已落**：删 `FocusState` 私有状态机 → `stageHasFocus(document.activeElement, avail)` + `capturing` 闩 → `mirrorFocusMode` 推导；指针事件只 `cancelPointers()` 不写键盘归属；`onStageFocusOut` 才关捕获；退出捕获 `avail.focus()` 还焦点。**设计主体**：五层管道 **HostClip 快照 → ClipContent（Text/Html/Rtf/Png/Dib/Files/Uri，一位多表示）→ PasteContext 能力 → plan_paste 纯函数 → PasteExecutor**；`PasteIntent`（Auto/Text/Files/Image/PasteAndSend/ClipboardOnly）、`PasteRefusal` 枚举、`PasteJob`、`ClipSummary` 无正文；文本统一 `SetClipboard(paste=false)+CtrlV`，图片/文件走 `files.push` 暂存区不假装剪贴板
- **设置页分区导航（2026-12-15）**：设置页从一页长表单改成「左分区导航 + 右单区内容」——`settings-sections.ts` 单源 7 区×3 组，`SettingsNav` 走 `YoListItem role=button size=nav`（roving tabindex/aria-current），`SettingsPane` 一次只画一个分区并按用途分 `YoSubheader`（连接/鼠标/键盘与剪贴板；显示/采集/导出）；`ImmediateBadge` 只在分区标题一颗，`EffectBadge` 只给延后生效（重启/下次采集/下次启动）；`settings-copy.ts` 收正文案；补 `files_paste_conflict` 界面；新增 `mirror_shortcuts` 设置「投屏快捷键」（Ctrl+Z/Y/A/C/X、Ctrl+Shift+Z 等编辑键）；Vitest 2954 全绿
- 待续（S5，需设备，脚本已备）：安装包安装冒烟、全功能联调、日志性能验收、产线镜像预置 WebView2
- **v5 已下线**：C#/WPF 与存档文档均已移除，不再作为实现依据
- **sidecar 二进制**：`tools/adb*` 等被 .gitignore 排除（不入库）；新机器构建前 Windows 运行 `scripts/setup-adb.ps1` 与 `scripts/setup-scrcpy-server.ps1`，macOS 运行 `scripts/setup-adb.sh` 与 `scripts/setup-scrcpy-server.sh`

## 需求文档
详见 `docs/requirements/需求分析.md`
