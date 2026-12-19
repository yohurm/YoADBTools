//! yohu-logsrv — logcat 采集服务（ADR-v6-006/007 的核心落地）。
//!
//! 高内聚边界：本 crate 只负责「单流采集 + 共享环形缓冲 + 环上查询分页 + 水位推送 + 进程索引 + 环快照导出」。
//! 槽位持意图与代际资源；跟流工人可同世代重启。UI 提交过滤条件，core 在共享环上执行查询（ADR-v6-050）。

mod assembler;
mod batch;
mod capture;
mod export;
mod follow;
mod index;
mod limits;
mod parse;
mod record;
mod ring;
mod ring_store;
mod slots;
mod stack_trace;
mod task;

pub use capture::{CaptureService, LogError};
pub use export::LogExporter;
pub use ring_store::RingStore;
