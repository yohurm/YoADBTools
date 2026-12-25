//! 输出解析器（纯函数，独立可测）。
//!
//! 高内聚：每个解析器只认一种输出格式；宽容解析——格式漂移降级为 None/跳过，不 panic。

pub mod browse;
pub mod devices;
pub mod ls;
pub mod offline;
pub mod packages;
pub mod ps;
pub mod readlink;
mod remote_stderr;
pub use remote_stderr::{classify as classify_remote_stderr, RemoteStderr};
pub mod shell_option;
pub mod status;
pub mod uimode;
