# 模块：日志分析

> 采集环见 ADR-v6-050，阅读状态与停止快照见 [ADR-v6-056](../adr/ADR-v6-056.md)。

## 模块边界

日志模块由四层组成。

| 层 | 目录 | 唯一职责 |
| --- | --- | --- |
| 采集能力 | `core/yohu-logsrv` | 管理每设备采集槽位、logcat 跟流、批量器、进程索引和设备环 |
| 壳编排 | `app/yohu-adbtools/src/capture_runs.rs`、`log_reads.rs`、`commands/log.rs` | 执行在线鉴权、采集任务账本、阻塞读调度、导出目录策略和 IPC 错误映射 |
| IPC 门面 | `ui/packages/api` | 定义日志命令、事件和 wire 类型，转发 invoke/listen，不实现业务规则 |
| UI 投影 | `ui/packages/modules/logs` | 管理会话、设备投影、跟随状态、视口分页和显示文档 |

UI 模块只依赖 `@yohu/api` 与 `@yohu/ui`。core 不依赖 Tauri、DOM 或 UI 类型。

## 证据链路

### 采集与实时显示

```text
adb logcat -v long,uid,year
  → yohu-adb DeviceShell
  → yohu-logsrv MessageAssembler
  → RingStore（每设备唯一正文源）
  → Batcher
  → AppEvent::LogAppended{serial,last_seq}
  → @yohu/api onLogAppended
  → capture-subscriptions
  → session-reader / stream/read-queue
  → log.query（core 过滤和分页）
  → panel / stream/reading
  → LogDocument / LogAnalyzerView
```

`log/appended` 只携带设备环的最新序号，不携带正文。只有跟随窗口收到水位后才以 `lastSeenSeq` 发起 `log.query`。过滤表达式由会话生成，过滤执行在 core，返回结果始终按序号升序排列。

### 启停与世代

```text
窗口 hold 从 0 变为 1
  → log.capture.start
  → CaptureSlots Starting → Live
  → generation 绑定 capture、index、batch 三类句柄
  → log/captureState running

窗口 hold 从 1 变为 0
  → 切换到历史阅读状态
  → log.capture.stop
  → CaptureSlots Stopping → Empty
  → log/captureState stopped
  → log.freeze 保留窗口历史
  → CaptureRuns 关闭对应 (serial,generation) 任务
```

同一设备只有一个采集槽位。已有 Live 槽位只返回 adopt。跟流进程意外退出时，同一世代重新跟流并保留环。设备掉线、显式停止或取消才释放槽位并发出 stopped。

### 导出与诊断

`log.export` 由 `capture_runs::export` 读取实时环或窗口指定的停止快照，按 domain 过滤后落盘。`log.range` 是离线可用的低层原始环读取接口，只服务诊断和集成工具，不参与 UI 视口主链。UI 实时显示只使用 `log.query`。

## core 组件职责

- `slots.rs` 是采集槽位状态机和世代 owner。
- `capture.rs` 组合槽位、环和进程索引，暴露 start、stop、status、query 与 export 所需能力。
- `assembler.rs`、`parse.rs`、`stack_trace.rs` 将 logcat 流组装为一条 `LogLine`。正文可以包含硬换行。
- `ring.rs`、`ring_store.rs` 管理每设备环、容量和快照读取。
- `batch.rs` 只负责水位事件的批量发送，不复制正文到事件。
- `index.rs` 维护进程索引，索引快照带 generation，迟到世代丢弃。
- `export.rs` 只处理环过滤和文件写入。

## 壳与 IPC 规则

- `commands/log.rs` 只做 Tauri 参数边界、在线鉴权、服务转发和错误分类。
- `capture_runs.rs` 是采集任务账本、环容量入口、默认导出目录和导出编排的 owner。
- `log_reads.rs` 在 `spawn_blocking` 中执行环查询和原始范围读取，避免阻塞 Tauri 主线程。
- `CaptureState`、`LogAppended` 和 `ProcessIndexSnapshot` 都带 serial。采集状态与进程索引都带 generation，UI 只接受当前或更高世代。
- `LogQueryRequest` 的 `direction` 为 `forward` 或 `backward`。`has_more` 表示当前方向仍有命中，`ring_empty` 明确区分空环与仅有 `seq=0` 的环，`ring_first_seq` 和 `ring_last_seq` 提供环边界。
- IPC 错误经 `ipc_map` 映射为稳定分类码，设备进程、文件路径和系统错误原文不直接进入 UI 结果。

## UI 投影职责

```text
log-model
  ← device-projection
  ← session-lifecycle
  ← panel / stream/reading / stream/read-queue / stream/archives
  ← session-reader
  ← workspace
```

- `device-projection` 按 serial 保存 generation、环边界、容量和离线状态。
- `session-lifecycle` 管理窗口创建、关闭、重命名、复制和设备绑定。
- `capture-orchestrator` 只负责启停和世代对账。
- `capture-subscriptions` 只负责事件订阅和解绑。
- `session-reader` 处理设备水位、离底阅读、暂停、筛选和分页。
- `stream/reading` 定义阅读状态转移，`stream/read-queue` 合并追尾并废弃迟到的响应。
- `stream/archives` 管理停止快照的生命周期和离线后备页。
- `panel` 负责不可变文档的追加、替换、前插和信号计数。
- `workspace` 只装配切片并转发窗口命令。
- `LogAnalyzerView` 负责 DOM、可见性和原生 Selection。store 不导入 DOM API。

视口窗口有固定上限 `docCap(bufferCapacity)`。换过滤、首次开始和恢复从环尾使用 backward 查询。实时水位使用 forward 查询。向上和向下滚动分别使用 `loadOlder` 与 `loadNewer`。UI 不把整个设备环复制成全量文档。

## 领域规则单源

- 日志过滤只使用 `yohu_domain::log_filter` 与 `@yohu/api` 的 wire 镜像。`matchesWireFilter` 是 UI 唯一公开匹配入口。
- 时间标准化使用 `canonicalize_datetime`，日志原始时间为 `YYYY-MM-DD HH:mm:ss.SSS`。
- 日志级别、信号扫描、显示格式、颜色方案和文本解析均由 domain、protocol 或 testdata 提供单源，模块只做投影和控件状态。
- 导出复用与会话相同的过滤表达式，不能在 UI 重新实现一套导出过滤。

## 已移除的旧路径

以下名称不属于当前主链，生产代码和现行文档不得重新引入。

- `log/hits` 正文事件
- `log.window.bind`、`log.window.release` 和 `log.replay`
- UI 同步/异步双通路查询适配
- 以 `buffer_capacity` 为上限的全量 UI 文档
- `LOG_PAGE_LINES`、`pageFromQuery` 和 `pageSync`

`log.range` 仍保留为低层诊断接口，这是 ADR-v6-050 明确保留的边界，不得把它重新接回 UI 实时显示。

## 验证入口

```text
node scripts/check-core-deps.mjs
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
pnpm -C ui exec vitest run packages/modules/logs
pnpm -C ui run typecheck
pnpm -C ui run lint
```

架构变更需要同时更新本页、对应 ADR、IPC 类型和模块测试，不能只修改其中一层。
