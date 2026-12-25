# IPC 协议

事件名 `/` 分层（ADR-v6-020，Tauri 2.9 禁止点号）；invoke **命令名**仍点分。常量：`yohu-protocol::event_names` ↔ `@yohu/api` `EVENT_NAMES`。

错误：各 crate 自有 Error → 壳 `ipc_map` 映射 `IpcError { code, message }`。`require_online` 只返回领域 `DeviceSessionError`，命令用 `ipc_session` 收码。不设统一 `YohuError`。

## invoke

| 命令 | 说明 |
|------|------|
| `device.list` | 读目录快照，不跑 adb |
| `device.refresh` | `start-server` + `devices -l` 整表替换目录并立刻推 `devices/changed`；与启动预热单飞；先前 Online 且本次不再 Online 的 serial 推 `device/offline`，浏览同一拍关当前槽；采集/投屏后台收敛；Online 集合同步 `DeviceStatusHub`（先 getprop 再 dumpsys） |
| `device.status` | 读运行时状态缓存（可选 `serial`）；不触发扫描 |
| `device.setNightMode` | 写连接设备深浅色，返回更新后的 `DeviceStatus` 并推 `device/status` |
| `adb.exec` | 短命令 |
| `terminal.eval` / `terminal.exec` / `block.run` / `group.run` / `group.cancel` | `eval` 按库 id 填充执行（UI 不用）；`exec` 发送命令行；`block.run` 跑组下同级命令块（步间按块级间隔）；组编排；取消兼取消块 |
| `commandlib.load` / `save` / `preview` / `apply` | 命令库 schemaVersion 3 only；缺文件写默认库；损坏或其他 schema 则备份后写默认库。`preview` 读拖入 JSON（缺省 schema 补当前版本，显式其他版本拒绝），不写盘。`apply` 重读同一批路径，按条目 id 合并后原子提交。产品库加载不接受缺省 schema |
| `files.session.attach` / `files.session.detach` | 浏览能力会话（ADR-v6-033）。`attach(serial)` 返回 BrowseAttach { serial, generation, adopted }（Empty→Starting→Live 或 adopt）。attach Ok 表示该世代在槽位提交时已发布 Live；不表示稍后一次 IPC 观察时槽位仍 Live。握手 `Unsupported`（无 `-T` 或 非 sh / 从未打印 `__YOHU_SHELL_READY__`）才记 oneshot；Timeout / Cancelled / DeviceOffline 不记 oneshot。files.session.detach(serial, generation) 走 browse_runs::release：世代不符空操作（不关槽、不 replace 取消在途 list，不得杀掉更新 Live）；命中才关槽并取消在途 list。UI 持有 `BrowseAttach.generation`。视图卸载 / `bindSerial(null)` 带所持世代 detach。went_offline（壳目录，不是 IPC）：browse_runs.replace + FileBrowser.detach(serial) 与 replace 同一拍强制关当时槽，不得把无世代 detach 接在采集 join 之后。改 `adb.path`：`drop_workers`、槽位仍 Live、世代不变 |
| `files.list` / `push` / `pull` / `cancel` / `delete` / `mkdir` / `create` / `rename` / `dragOut` | 安全根在 core。files.list(serial, path, generation)：无槽 / Closed → NotAttached；世代不符 → Cancelled；Starting 且同世代则等待；Live 且同世代才 list。后一次取消前一次。永不在 list 里偷偷 attach。files.dragOut / FileBrowser.list_tree(serial, remotes, generation)携带 BrowseAttach.generation；禁止 peek 槽位世代。设备侧 `ls`/`rm`/`push` 失败由 `yohu-files::file_error_from_adb` 分类为 `RemoteNotFound` / `NotADirectory` / `PermissionDenied` 等；未分类 BadExit → `RemoteFailed(path)`，不带 stderr。`FileError` 不 `From<AdbError>`。拖出树触顶 `TreeLimit(项)` / `TreeDepth(层)` fail-closed，禁止当成功截断。壳 `ipc_file`：远端不存在 → `not_found`，本地不存在与其余路径类（含 `TreeLimit` / `TreeDepth` / `NotAttached`）→ `invalid_args`，`Adb`（含 `Cancelled`）→ `ipc_adb`。禁止把 `执行失败(退出码 n): ls: ...` 原文交给 UI；UI 禁止再扫 stderr。`files.rename(serial, path, name)` 只收新条目名，落点由 core 拼在同目录（`sibling_rename`），不是跨目录移动；设备 `mv` 静默覆盖同名条目，所以落点先 `ls -d` 问占用，占用即 `AlreadyExists` → `invalid_args`；`readlink -f` 对「只有末段不存在」仍退出 0 并打印规范路径，答不了占用，禁止拿它当探测 |
| `clipboard.write` / `read` / `paste` / `cancel` | 文件页剪贴板（ADR-v6-051）。`write(serial, generation, mode, items)` 同时写系统格式（`PreferredDropEffect` / `FileGroupDescriptorW` / `FileContents` / `CF_UNICODETEXT`；mac `NSPasteboardTypeFileURL` / `String`）与私有 `YohuDeviceFiles`（`serial + generation + cut + items`）；**不** `OleFlushClipboard`（复制时不下载）。目录树后台 `list_tree`，触顶只丢系统文件格式（`tree_fault`），私有格式照写。`read` 只回元数据（`device` / `host_paths` / `text`），`OpenClipboard` 5×20ms 重试，占用 → `clipboard_busy`。`paste(serial, dest_dir)` **不收**冲突策略（唯一主人是设置 `files_paste_conflict`）、**不收** generation（`cp` 不碰浏览槽位）；路由私有格式 > 本机文件 > 文本；同 serial 走 `FileMutator::copy_batch`（`cp -R` / `mv`，零本机字节），跨 serial 先全 pull 再 push（`cache/clipboard/<job>/`），本机文件走 `files.push` 同一 `TransferJob`。粘贴任务中心只有一条（`paste_runs`；内部 `transfer_runs::run_untracked`）。事件 `clipboard/ready`（可丢）与 `clipboard/paste`（终态必达）用 `/`（ADR-v6-020） |
| `log.capture.start/stop/status` | 仅 Live adopt；generation |
| `log.clear` / `log.clearDevice` / `log.processSnapshot` / `log.packageSnapshot` | 环 / logcat -c / ps / 已安装包名 |
| `log.range` | 从设备环按 seq 取原始行；**列式二进制**（诊断/导出型低层读，不参与 UI 文档，ADR-v6-049/050） |
| `log.freeze` | 输入 `serial`，返回只读历史的数字 ID，空环返回 null |
| `log.release` | 输入 `snapshotId`，幂等释放该历史 |
| `log.query` | `serial,filter,from_seq,to_seq,limit,direction,snapshot_id?` → `{serial,lines,has_more,ring_empty,ring_first_seq,ring_last_seq}`。向后读时 from 是上界，to 是下界 |
| `log.export` | 按窗口下界和过滤条件导出。指定 `snapshot_id` 时仅读取该设备的指定快照 |
| `mirror.start/stop/closeControl/present.setActive/layout/input/screenshot` | 投屏槽位；画面在壳内 Present（ADR-v6-024/026/027）。`mirror.start` 只传 `serial/control/connection/session_quality_touched`。**舞台开关** `mirror.present.setActive(active, dark)` 只由 `@yohu/workbench` 在模块身份变化时调用（离开 `screen-mirror` 同一拍 `false` 并拆 HWND；已经是目标开闭则不再 shutdown）。`dark` 是调用当时文档里已解析的主题。回来用上次可呈现 avail 建窗时，用这次的 `dark` 覆盖缓存里的铬色。`mirror.layout` 为相对主窗客户区的物理矩形：**.yohu-mirror__avail 格子**。另带会话旗标 `dpr/fullscreen/paused/control/has_device/failed/error/dark`。`dark` 跟工作台 `data-theme`。未激活时一切 layout（含 `visible=true`）丢弃。禁止 `video_width` / `stroke_px` / layout `epoch`。HWND 按 FramePipe 编码尺寸 contain 并画占用卡片，idle 铺满 avail。**`mirror.input`（ADR-v6-052）是唯一输入入口**：与 layout 同一坐标系、**一帧一包**（`MirrorInputBatch{serial,generation,events[]}`，≤32 条/包、≤60 包/秒；连续 move 只留最后一条、滚轮累加、`down/up/key/text/device_key/device_command` 不合并），UI 不算 dest；`generation` 与 `Stage.generation` 不符或为 `0` 时整包丢弃。事件词汇：`pointer`（`primary/secondary/middle/fourth/fifth`）、`wheel`（单位＝格）、`key`（DOM `code` + `meta`）、`text`、`device_key`（`back/home/app_switch/volume_*/power/brightness_*`）、`device_command`（`back_or_screen_on/display_power/expand_*/collapse_panels/rotate_device/clipboard_copy/clipboard_cut`）。**已删除** `mirror.pointer` 与 `mirror.inject`（设备栏按键改走 `device_key`，keycode 不再出现在 UI）。复制/剪切走 `device_command`，不另立命令。剪贴板正文不进 JS，也不进 `AppEvent`（走 `MirrorService` 独立通道）。阶段只信 `mirror/state`。界面重建读 `mirror.session`（槽位 + 呈现闩，ADR-v6-040）。禁止 `mirror.status`，禁止 `mirror.sync` |
| `mirror.paste` | `req{serial,generation,intent}`，读取一次本机剪贴板。返回 `MirrorPasteOutcome`。文件传输全部完成才在 `note` 返回设备目录，取消与传输错误走 IPC 拒绝。 |
| `mirror.clipboard.send` | `{serial,generation,text}`，仅用于输入法正文。和粘贴共用计划与返回模型。文本成功表示同代控制队列收下整组消息，设备应用未回执。 |
| `mirror.clipboard.peek` | 返回无正文的 `ClipSummary`，供菜单筛选。 |
| `mirror.session` | 当前投屏投影列表（Starting/Live；阶段、世代、尺寸、编码、控制、已出画、上一拍 fps、暂停、全屏）。hydrate 读一次。`has_frame` 与 fps 在呈现服务上：拆 HWND 不清，`stop` 与掉线才清。状态栏：Live 且有尺寸显示宽×高，fps 大于 0 才接上 |
| `task.list` | 任务当前列表，与 `task/summary` 同一 `TaskInfo` 结构。hydrate 读一次；之后只信推送全量替换 |
| `settings.set` | 更新单键；推 `settings/changed` 全量快照。读走 `system.info` / 事件注入 |
| `system.info` / `openPath` / `reportError` / `log` | 关于 / 打开路径 / 上报。`paths` 含 `install_dir` / `config_dir` / `cache_dir` / `webview_dir` / `update_cache_dir`（ADR-v6-031；无 `settings_dir`） |
| `boot.showMain` | 揭窗**唯一入口**。`commands/boot` 薄转发 `window_boot::show_if_hidden`。工作台已 hydrate：Windows 上同屏铺满后再揭主窗内容 / 异屏出场后再揭；其它平台直接揭窗。幂等。禁止超时双轨。 |
| `update.check` / `info` / `download` / `install` / `cancel` / `open` | ADR-v6-022 |

本机选路走 `@yohu/api` 的 `dialogOpen*` / `dialogSaveFile`（封装 `tauri-plugin-dialog`）。窗口三键走 `@yohu/api` 的 `windowMinimize` 等（封装 `@tauri-apps/api/window`）；启动是原生小窗（Win32 GDI，进程入口）→ 主窗 hydrate → `windowShow`（`boot.showMain`）按同屏/异屏交接。工作台不直连 Tauri。`mirror.present.setActive(active, dark)` 由工作台调用，`dark` 取当时 `data-theme`；回放上次 avail 时用它覆盖缓存铬色。页内改主题仍走 `mirror.layout.dark`。设备夜览只走月亮钮 / `deviceStatuses.night`。

## `@yohu/api` 门面

薄 IPC：类型、invoke 转发、`listen` 原样转发。禁止几何换算、禁止把 string/object 嗅成同一错误、禁止用延时重试顶启动时序。

### 设计前（invoke / 事件，已废除）

```text
invoke 失败
  → JS unknown（字符串 ∥ {message} ∥ JSON.stringify）
  → error.ts 双形态嗅探 → 文案

core AppEvent ──emit──► Tauri
  → events.ts listen<unknown>
  → asRecord(object|JSON 字符串)、空负载 return、补 kind
  → 调用方

wry tauri://drag-* 物理点（Physical ∥ {x,y}）
  → events.ts cssPointFromPhysical(devicePixelRatio)
  → NativeDragDropEvent CSS 点
  → FileView elementFromPoint

listen 失败
  → 40×250ms 退避（约 10s）顶「IPC 还没好」
  → 耗尽才 reject；拖放再额外 catch 重试一次
```

问题：门面夹带换算与容错；Physical∥CSS、错误双形态、kind 补丁都是兼容层；延时重试掩盖真实启动顺序。

### 设计后

```text
各 crate Error → 壳 IpcError {code,message} → invoke reject
  → error.ts 一次解码 IpcError
  → errorText / ipcErrorCode

core AppEvent ──emit──► Tauri（负载已是 AppEvent）
  → events.ts listen<AppEvent> 原样 handler(payload)
  → 工作台 / 模块 store

wry WindowEvent::DragDrop 物理点（主窗 WindowContent）
  → Tauri 官方 tauri://drag-enter|over|drop|leave
  → @yohu/api onNativeDragDrop（getCurrentWebview().onDragDropEvent；handler(payload) 原样；禁止几何换算）
  → FileView DropSession（enter 即热）
  → files dest：cssPointFromPhysical(position, scale) 只细化目录

App onMount bindIpc()（listen 已可用）→ 各 store 订阅
  listen 失败立即 reject，禁止 api 重试
```

不做什么：不保留 Physical∥CSS 双轨；不在 api 补 kind / 吞空负载；不把 `commandBlockGapLabel` 放进 api（展示文案在 `@yohu/module-terminal`）。`DeviceSession` 在 `session.ts`，不是 wire。`system.log` 失败不得空 catch。`formatLogTs` 解析失败给空串，不回脏原文。

## 事件

| 事件 | 节流 |
|------|------|
| `devices/changed` / `device/offline` | 扫描 / 掉线即发（offline 必达） |
| `device/status` | 运行时快照内容变化才发（可丢）；对账走 `device.status` |
| `log/appended` | 100–200ms；设备环水位 `last_seq`（不含正文）；可丢（下次水位补齐） |
| `log/processIndex` | 2.5s |
| `log/captureState` | 必达 |
| `transfer/progress` | Running 200ms 可丢；终态必达 |
| `group/progress` / `task/summary` | 命令/任务；`TaskInfo.run_id` 仅组/块 |
| `settings/changed` | 必达；带全量快照 |
| `mirror/state` | 必达 |
| `mirror/painted` | 首帧必达；之后 1s 窗口 fps |
| `mirror/clipboard` | 每次文本剪贴板同步一条；自动方向失败也发（`ok=false`）；只报 `direction/chars/ok/truncated`，**不含正文** |
| `update/progress` | 下载 200ms 可丢；阶段切换必达 |
| 官方 `tauri://drag-*` | 框架把 wry 拖放发给 webview；不是 AppEvent；`@yohu/api` `onNativeDragDrop` 原样转发。禁止门面做几何换算。物理点除以 scale 在 `@yohu/ui` placement。禁止自造 `window/drag` |

## 背压

RingBuffer seq 单调；Batcher 聚合为设备水位信号（`log/appended`），有界 mpsc 满则丢信号不丢环；UI 持 seq 游标，按水位调用 `log.query` 从环过滤分页补齐（ADR-v6-049）。

按 [ADR-v6-056](adr/ADR-v6-056.md)，首次读取、换过滤、恢复、增量和滚动分页统一走 `log.query`。停止后查询和导出都指定相同的历史 ID。`log.range` 用于原始范围诊断。

**投屏帧：** 不进 JS。`yohu-mirror::FramePipe` 有界 8 帧，sticky 最后一份 config（先丢 delta，不丢 config）；**呈现线程 `try_recv` 直取**，禁止再泵进无界通道。满则丢待发帧，不影响设备 TCP。`mirror.start` 只传 `serial/control/connection/session_quality_touched`。

### 设计后（commands 薄转发）

```text
invoke update.check/info/download/install/cancel/open → commands/update → update_runs
invoke files.session.attach → commands/files require_online → browse_runs → FileBrowser.attach → BrowseAttach { serial, generation, adopted }。attach Ok 表示该世代在槽位提交时已发布 Live；不表示稍后一次 IPC 观察时槽位仍 Live。握手 `Unsupported`（无 `-T` 或 非 sh / 从未打印 `__YOHU_SHELL_READY__`）才记 oneshot；Timeout / Cancelled / DeviceOffline 不记 oneshot。→ UI 持有 BrowseAttach.generation
invoke files.list(serial, path, generation) → commands/files require_online → browse_runs → FileBrowser.list。files.list(serial, path, generation)：无槽 / Closed → NotAttached；世代不符 → Cancelled；Starting 且同世代则等待；Live 且同世代才 list。后一次取消前一次。永不在 list 里偷偷 attach。→ DeviceShell.exec 或 oneshot → file_error_from_adb → ipc_file
invoke files.session.detach(serial, generation) → files.session.detach(serial, generation) 走 browse_runs::release：世代不符空操作（不关槽、不 replace 取消在途 list，不得杀掉更新 Live）；命中才关槽并取消在途 list。视图卸载带所持世代
went_offline（壳目录，不是 IPC）：browse_runs.replace + FileBrowser.detach(serial) 与 replace 同一拍强制关当时槽，不得把无世代 detach 接在采集 join 之后。
invoke files.push/pull/cancel → commands/files → transfer_runs::spawn / run
invoke files.dragOut → commands/files → dnd drag_roots（立刻 DoDragDrop）→ 目录后台 files.dragOut / FileBrowser.list_tree(serial, remotes, generation)携带 BrowseAttach.generation；禁止 peek 槽位世代。（TreeLimit / TreeDepth fail-closed → ipc_file）→ GetData 才 transfer_runs::run
invoke files.delete/mkdir/create → commands/files → mutator（超时在 mutate.rs）→ file_error_from_adb → ipc_file
invoke files.rename → commands/files → mutator.rename：normalize_mut(源) → sibling_rename(落点，只换末段) → 两端各一次 readlink -f 复核 → ls -d 问占用（占用即 AlreadyExists，不覆盖）→ mv → file_error_from_adb → ipc_file
invoke files.preview.open/get/cancel/openExternal/clear → commands/preview → PreviewRuns → yohu-files::PreviewService：generation 复核 → 普通文件确认 → 格式/大小上限 → cache/previews 临时文件 → TransferRunner pull → 原子改名；事件 `preview/progress` 只带 `id + serial + generation + preview_kind + bytes + fault`，Ready 后 `get` 返回文本或受控缓存路径，UI 以 Tauri asset protocol 加载媒体
invoke clipboard.write(serial, generation, mode, items) → commands/clipboard require_online → clipboard::write：vfiles::drag_roots（同步 SafetyRoot）→ 目录后台 list_tree（触顶只丢系统文件格式，tree_fault 回 UI）→ run_on_main_thread(OleSetClipboard)（Windows）/ NSPasteboard（macOS）。**不** OleFlushClipboard → ClipboardWriteResult { formats, expanding, tree_fault }
invoke clipboard.read → commands/clipboard → clipboard::read（主线程 OpenClipboard 重试 5×20ms；占用 → ClipboardError::Busy）→ ClipboardSnapshot { device, host_paths, text }（只元数据，不回字节）
invoke clipboard.paste(serial, dest_dir) → commands/clipboard require_online → paste_runs::spawn → 读剪贴板 → pickRoute（私有格式 > 本机文件 > 文本）→ DeviceCopy/DeviceMove（同 serial，cp -R / mv）/ HostRelay（跨 serial，先全 pull 再 push，过 cache/clipboard/<job>/）/ HostPush（本机文件）/ Empty（IpcError，不建作业）→ ClipboardPasteTicket { job_id, route, planned }
invoke clipboard.cancel(job_id) → commands/clipboard → paste_runs::cancel
clipboard/ready（事件，`/`）→ ClipboardWriteResult（expanding:false）
clipboard/paste（事件）→ PasteProgress { job_id, state, done, planned, skipped[] }（终态必达）
invoke mirror.start → commands/mirror → mirror_sessions（present.attach 只绑管道）
invoke log.capture.start → commands/log → capture_runs
invoke log.export → commands/log → capture_runs::export（默认目录策略）
invoke settings.set → commands/settings → settings_apply
invoke boot.showMain → commands/boot → window_boot::show_if_hidden
```

`PresentHost::attach` 未 active 不 `ensure_surface`。建窗只走 `setActive(true, dark)` + `layout`。回放覆盖缓存 `dark`。

**日志任务与诊断（ADR-v6-047/049）：** `log.clear` 无 UI 调用方，仅诊断入口（离线可用）。`log/processIndex` 负载 `ProcessIndexSnapshot` 必带 `generation`；实时取数为设备环水位 `log/appended` + `log.query` 游标查询，过滤在 core，信号由 UI 从可见行派生。任务中心按 `(serial, generation)` 收口。
