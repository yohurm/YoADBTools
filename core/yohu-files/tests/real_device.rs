//! 真实设备集成测试（第三层：yohu-files 浏览/传输/变更 + SafetyRoot）。
//!
//! 覆盖：真实 /sdcard 浏览解析；push/pull 内容一致；mkdir + 重命名 + 删除；
//! SafetyRoot 拒绝危险路径。无在线设备时自动跳过。

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use yohu_adb::{AdbClient, ToolResolver};
use yohu_files::{
    FileBrowser, FileError, FileMutator, PreviewService, TransferRunner, TransferSpec,
};
use yohu_protocol::{AppEvent, Direction, TransferState};

fn real_adb() -> PathBuf {
    yohu_adb::repo_sidecar_adb()
}

/// 每个测试独立的临时目录（避免相对路径在 crate CWD 物化残留目录，M4）。
fn scratch(part: &str) -> PathBuf {
    std::env::temp_dir().join(format!("yohu-files-test-{}-{}", std::process::id(), part))
}

async fn online_device(client: &AdbClient) -> Option<String> {
    let devices = client.devices(CancellationToken::new()).await.ok()?;
    devices
        .into_iter()
        .find(|d| yohu_domain::device_is_online(d.state))
        .map(|d| d.serial)
}

#[tokio::test]
async fn real_browse_and_transfer_roundtrip() {
    let client = Arc::new(AdbClient::new(
        ToolResolver::new(Some(real_adb()), scratch("res-a"), scratch("data-a")),
        4,
    ));
    let Some(serial) = online_device(&client).await else {
        eprintln!("跳过：无在线设备");
        return;
    };

    // 1) 浏览 /sdcard
    let browser = FileBrowser::new(client.clone());
    let attached = browser
        .attach(&serial, CancellationToken::new())
        .await
        .expect("浏览会话");
    let entries = browser
        .list(
            &serial,
            "/sdcard",
            attached.generation,
            CancellationToken::new(),
        )
        .await
        .expect("浏览失败");
    assert!(!entries.is_empty());
    assert!(
        entries.iter().any(|e| e.mtime.is_some()),
        "ls -lla 解析应携带修改时间列（文件列表展示依据）"
    );
    for entry in entries.iter().filter(|e| e.mtime.is_some()) {
        let mtime = entry.mtime.as_deref().unwrap();
        assert_eq!(
            yohu_domain::canonicalize_datetime_seconds(mtime).as_deref(),
            Some(mtime),
            "文件 mtime 应已是到秒的墙钟: {mtime}"
        );
        assert!(!mtime.contains('.'), "文件日期不显示毫秒: {mtime}");
    }
    let sample = entries
        .iter()
        .find_map(|e| e.mtime.as_deref())
        .unwrap_or("");
    eprintln!(
        "[真机] /sdcard 条目 {} 个，样例 mtime={sample}",
        entries.len()
    );

    // 2) push 一个测试文件
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let local = std::env::temp_dir().join(format!("yohu-real-push-{stamp}.txt"));
    let content = format!("yohu-v6 real device test {stamp}\n");
    std::fs::write(&local, &content).expect("写本地文件");
    let remote = format!("/sdcard/yohu-real-test-{stamp}.txt");

    let runner = TransferRunner::new(client.clone());
    let (tx, mut rx) = mpsc::channel::<AppEvent>(16);
    let pushed = runner
        .run(
            TransferSpec {
                id: 1,
                serial: serial.clone(),
                direction: Direction::Push,
                local: local.to_string_lossy().into_owned(),
                remote: remote.clone(),
                expected_bytes: None,
            },
            CancellationToken::new(),
            tx.clone(),
        )
        .await
        .expect("push 失败");
    assert_eq!(pushed, content.len() as u64, "push 字节数应等于内容长度");
    let mut last_push = None;
    while let Ok(ev) = rx.try_recv() {
        if let AppEvent::TransferProgress(p) = ev {
            last_push = Some(p);
        }
    }
    let last = last_push.expect("push 应有终态进度");
    assert_eq!(last.state, TransferState::Done);
    assert!(last.fault.is_none());
    assert_eq!(last.bytes, content.len() as u64);
    eprintln!("[真机] push 完成: {remote} ({pushed} bytes)");

    // 3) pull 回来并比对内容
    let pulled_path = std::env::temp_dir().join(format!("yohu-real-pull-{stamp}.txt"));
    runner
        .run(
            TransferSpec {
                id: 2,
                serial: serial.clone(),
                direction: Direction::Pull,
                local: pulled_path.to_string_lossy().into_owned(),
                remote: remote.clone(),
                expected_bytes: Some(content.len() as u64),
            },
            CancellationToken::new(),
            tx.clone(),
        )
        .await
        .expect("pull 失败");
    let pulled = std::fs::read_to_string(&pulled_path).expect("读回文件");
    assert_eq!(pulled, content, "pull 内容应与 push 一致");
    eprintln!("[真机] pull 内容一致");

    // 3.5) 文件预览复用同一浏览世代和 pull 缓存链路。
    let preview_cache = scratch(&format!("preview-{stamp}"));
    let preview = PreviewService::new(browser.clone(), runner.clone(), preview_cache.clone());
    let preview_file = preview
        .inspect(
            &serial,
            &remote,
            attached.generation,
            CancellationToken::new(),
        )
        .await
        .expect("预览 inspect 失败");
    assert_eq!(preview_file.name, format!("yohu-real-test-{stamp}.txt"));
    let preview_path = preview
        .materialize(
            &preview_file,
            3,
            CancellationToken::new(),
            |_bytes, _total| {},
        )
        .await
        .expect("预览缓存失败");
    let (preview_text, truncated) = preview
        .read_text(&preview_path)
        .await
        .expect("预览读取失败");
    assert_eq!(preview_text, content);
    assert!(!truncated);
    preview
        .clear(&preview_path)
        .await
        .expect("清理预览缓存失败");
    let _ = std::fs::remove_dir_all(&preview_cache);
    eprintln!("[真机] 文本预览完成");

    // 4) 新建目录 + 重命名 + 删除（core 侧 SafetyRoot）
    let mutator = FileMutator::new(client.clone());
    let dir = format!("/sdcard/yohu-real-dir-{stamp}");
    let dir_name = dir.trim_start_matches("/sdcard/").to_string();
    mutator
        .mkdir(&serial, &dir, CancellationToken::new())
        .await
        .expect("mkdir 失败");
    let entries_after = browser
        .list(
            &serial,
            "/sdcard",
            attached.generation,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert!(
        entries_after.iter().any(|e| e.name == dir_name),
        "新目录应可见"
    );

    // 5) 重命名：同目录换名；落点已存在即拒，不覆盖
    let renamed_name = format!("yohu-real-renamed-{stamp}.txt");
    let renamed = format!("/sdcard/{renamed_name}");
    mutator
        .rename(&serial, &remote, &renamed_name, CancellationToken::new())
        .await
        .expect("重命名失败");
    let clash = mutator
        .rename(&serial, &renamed, &dir_name, CancellationToken::new())
        .await;
    assert!(
        matches!(clash, Err(FileError::AlreadyExists(_))),
        "落点已存在必须被拒: {clash:?}"
    );
    let entries_renamed = browser
        .list(
            &serial,
            "/sdcard",
            attached.generation,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert!(
        entries_renamed.iter().any(|e| e.name == renamed_name),
        "新名应可见"
    );
    assert!(
        !entries_renamed
            .iter()
            .any(|e| e.name == remote.trim_start_matches("/sdcard/")),
        "旧名应消失"
    );

    mutator
        .delete(&serial, &dir, CancellationToken::new())
        .await
        .expect("删除目录失败");
    mutator
        .delete(&serial, &renamed, CancellationToken::new())
        .await
        .expect("删除测试文件失败");
    eprintln!("[真机] mkdir/rename/delete 完成，清理完毕");

    let _ = std::fs::remove_file(&local);
    let _ = std::fs::remove_file(&pulled_path);
}

#[tokio::test]
async fn real_safety_root_rejects_dangerous_path() {
    let client = Arc::new(AdbClient::new(
        ToolResolver::new(Some(real_adb()), scratch("res-b"), scratch("data-b")),
        4,
    ));
    let Some(serial) = online_device(&client).await else {
        eprintln!("跳过：无在线设备");
        return;
    };
    let mutator = FileMutator::new(client);
    // 即使设备存在该路径，core 侧也必须拒绝（ADR-v6-013：不信任 UI）
    let result = mutator
        .delete(&serial, "/data/local/tmp", CancellationToken::new())
        .await;
    assert!(result.is_err(), "安全根外删除必须被 core 拒绝");
    let result = mutator
        .delete(&serial, "/sdcard/../data/x", CancellationToken::new())
        .await;
    assert!(result.is_err(), "路径穿越必须被 core 拒绝");
    let result = mutator
        .delete(&serial, "/sdcard", CancellationToken::new())
        .await;
    assert!(result.is_err(), "禁止删除安全根本身");
    let result = mutator
        .rename(&serial, "/data/local/tmp/x", "y", CancellationToken::new())
        .await;
    assert!(result.is_err(), "安全根外重命名必须被 core 拒绝");
    let result = mutator
        .rename(
            &serial,
            "/sdcard/a.txt",
            "../data/x",
            CancellationToken::new(),
        )
        .await;
    assert!(result.is_err(), "重命名不得借条目名跨目录逃逸");
    eprintln!("[真机] SafetyRoot 拒绝危险路径验证通过");
}

/// 传输取消端到端：pull 设备上的大文件，中途取消 → Cancelled 状态事件 + 错误返回。
#[tokio::test]
async fn real_transfer_cancel_midflight() {
    let client = Arc::new(AdbClient::new(
        ToolResolver::new(Some(real_adb()), scratch("res-c"), scratch("data-c")),
        4,
    ));
    let Some(serial) = online_device(&client).await else {
        eprintln!("跳过：无在线设备");
        return;
    };
    // 找一个设备上的大文件（≥10MB）作为拉取源；没有则跳过
    let browser = FileBrowser::new(client.clone());
    let attached = browser
        .attach(&serial, CancellationToken::new())
        .await
        .expect("浏览会话");
    let entries = browser
        .list(
            &serial,
            "/storage/emulated/0/",
            attached.generation,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let Some(big) = entries
        .iter()
        .find(|e| e.kind == yohu_protocol::EntryKind::File && e.size >= 10 * 1024 * 1024)
    else {
        eprintln!("跳过：设备无 ≥10MB 文件可拉取");
        return;
    };
    eprintln!("[真机] 取消测试拉取: {} ({} bytes)", big.name, big.size);

    let runner = TransferRunner::new(client);
    let (tx, mut rx) = mpsc::channel::<AppEvent>(16);
    let local = std::env::temp_dir().join(format!(
        "yohu-cancel-{}-{}.bin",
        std::process::id(),
        big.name
    ));
    let cancel = CancellationToken::new();
    let spec = TransferSpec {
        id: 77,
        serial: serial.clone(),
        direction: Direction::Pull,
        local: local.to_string_lossy().into_owned(),
        remote: format!("/storage/emulated/0/{}", big.name),
        expected_bytes: Some(big.size),
    };
    let handle = tokio::spawn({
        let runner = runner.clone();
        let tx = tx.clone();
        let cancel = cancel.clone();
        async move { runner.run(spec, cancel, tx).await }
    });

    // 等 Running 事件后取消
    let mut saw_running = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while !saw_running && tokio::time::Instant::now() < deadline {
        if let Ok(Some(AppEvent::TransferProgress(p))) =
            tokio::time::timeout(Duration::from_millis(500), rx.recv()).await
        {
            saw_running = p.state == yohu_protocol::TransferState::Running;
        }
    }
    assert!(saw_running, "应进入 Running 状态");
    cancel.cancel();

    let result = tokio::time::timeout(Duration::from_secs(15), handle)
        .await
        .expect("传输未按时终止");
    assert!(result.is_ok(), "join 失败");
    let outcome = result.expect("checked");
    assert!(outcome.is_err(), "取消应返回错误");
    let mut last = None;
    while let Ok(ev) = rx.try_recv() {
        if let AppEvent::TransferProgress(p) = ev {
            last = Some(p);
        }
    }
    if let Some(p) = last {
        if p.state == TransferState::Cancelled {
            assert!(p.fault.is_none(), "取消不带 fault");
        }
    }
    eprintln!("[真机] 取消生效: {outcome:?}");
    let _ = std::fs::remove_file(&local);
}
