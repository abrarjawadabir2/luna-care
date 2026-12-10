use serde::Deserialize;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

pub const MAX_UPLOAD_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct FileMagicOutcome {
    pub valid: bool,
    pub detected_mime: String,
    pub worker_unavailable: bool,
}

#[derive(Debug, Deserialize)]
struct WorkerReport {
    valid: bool,
    detected_mime: String,
    safe: bool,
}

/// Invokes the separate `backend-rust` `file-inspector` binary with a 3s timeout.
/// Fails closed (`valid: false`) if the separate inspector binary is missing, crashes,
/// or times out — never falling back to a weaker in-process check.
pub async fn inspect_bytes(inspector_binary_path: &str, bytes: &[u8]) -> FileMagicOutcome {
    if bytes.len() < 4 || bytes.len() > MAX_UPLOAD_BYTES {
        return FileMagicOutcome {
            valid: false,
            detected_mime: "unknown".to_string(),
            worker_unavailable: false,
        };
    }

    let path = Path::new(inspector_binary_path);
    if !path.is_file() {
        return FileMagicOutcome {
            valid: false,
            detected_mime: "unknown".to_string(),
            worker_unavailable: true,
        };
    }

    match invoke_worker_process(path, bytes).await {
        Some(outcome) => outcome,
        None => FileMagicOutcome {
            valid: false,
            detected_mime: "unknown".to_string(),
            worker_unavailable: true,
        },
    }
}

async fn invoke_worker_process(binary: &Path, bytes: &[u8]) -> Option<FileMagicOutcome> {
    let mut child = Command::new(binary)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .ok()?;

    if let Some(mut stdin) = child.stdin.take() {
        if stdin.write_all(bytes).await.is_err() {
            return None;
        }
        let _ = stdin.shutdown().await;
    }

    let output = tokio::time::timeout(Duration::from_secs(3), child.wait_with_output())
        .await
        .ok()?
        .ok()?;

    let report: WorkerReport = serde_json::from_slice(&output.stdout).ok()?;
    Some(FileMagicOutcome {
        valid: report.valid && report.safe,
        detected_mime: if report.detected_mime.is_empty() {
            "unknown".to_string()
        } else {
            report.detected_mime
        },
        worker_unavailable: false,
    })
}
