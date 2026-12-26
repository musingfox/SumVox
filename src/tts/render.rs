// Shared synth-then-play routine for engines that render text to an audio file by
// running a local binary (espeak-ng, piper, macOS say)

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::audio::player;
use crate::error::{Result, VoiceError};

/// Synthesis budget for the WAV engines (espeak-ng, piper).
pub const SYNTH_TIMEOUT: Duration = Duration::from_secs(30);

/// Playback budget when a test injects the player candidates.
const TEST_PLAYBACK_TIMEOUT: Duration = Duration::from_secs(10);

/// Per-call counter, so concurrent invocations never share a temp file.
static CALL_SEQ: AtomicU64 = AtomicU64::new(0);

/// Run `binary` with the argv `args` builds for the output path, feed it `text` on
/// stdin, then play the rendered file (named `.{ext}`) and remove it. Writing the
/// text and the synthesis share one `timeout`. Empty text is a no-op (`false`).
pub async fn render_then_play(
    label: &str,
    binary: &str,
    args: impl FnOnce(&Path) -> Vec<String>,
    text: &str,
    volume: u32,
    ext: &str,
    timeout: Duration,
) -> Result<bool> {
    render_then_play_with(label, binary, args, text, volume, ext, timeout, None).await
}

/// [`render_then_play`] with the player candidates injectable (`None` is the
/// platform default), so tests never reach a real audio player.
#[allow(clippy::too_many_arguments)]
pub(super) async fn render_then_play_with(
    label: &str,
    binary: &str,
    args: impl FnOnce(&Path) -> Vec<String>,
    text: &str,
    volume: u32,
    ext: &str,
    timeout: Duration,
    players: Option<&[&str]>,
) -> Result<bool> {
    if text.trim().is_empty() {
        tracing::warn!("Empty message, skipping voice notification");
        return Ok(false);
    }

    let out_path = std::env::temp_dir().join(format!(
        "sumvox_{}_{}_{}.{}",
        label,
        std::process::id(),
        CALL_SEQ.fetch_add(1, Ordering::Relaxed),
        ext
    ));
    let fail = |detail: String| VoiceError::Voice(format!("{label} synthesis failed: {detail}"));

    let args = args(&out_path);
    tracing::debug!("{} argv: {:?}", label, args);

    let mut child = Command::new(binary)
        .args(&args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        // If we bail out early (timeout), don't leave the child running.
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| fail(format!("could not run: {e}")))?;

    // The text goes to stdin, never onto the command line. A write failure is
    // not fatal on its own: the exit status decides. The write sits inside the
    // timeout too: an engine that never reads stdin would otherwise block it
    // forever once the text outgrows the pipe buffer.
    let stdin = child.stdin.take();
    let run = async {
        if let Some(mut stdin) = stdin {
            if let Err(e) = stdin.write_all(text.as_bytes()).await {
                tracing::debug!("{}: failed writing text to stdin: {}", label, e);
            }
            // Closing stdin signals EOF so the engine stops reading.
            let _ = stdin.shutdown().await;
        }
        child.wait_with_output().await
    };

    let output = match tokio::time::timeout(timeout, run).await {
        Ok(Ok(output)) => output,
        Ok(Err(e)) => {
            let _ = std::fs::remove_file(&out_path);
            return Err(fail(e.to_string()));
        }
        Err(_) => {
            // kill_on_drop reaps the child as the future is dropped here.
            let _ = std::fs::remove_file(&out_path);
            return Err(fail(format!("timed out after {}s", timeout.as_secs_f32())));
        }
    };

    if !output.status.success() {
        // The engine may have left a partial file behind before failing.
        let _ = std::fs::remove_file(&out_path);
        return Err(fail(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }

    // Exit zero with no audio must not reach the player: that would look like
    // success while producing silence.
    if std::fs::metadata(&out_path).map_or(0, |m| m.len()) == 0 {
        let _ = std::fs::remove_file(&out_path);
        return Err(fail("produced no audio".to_string()));
    }

    // Clean up on every path, including the playback-error path.
    let result = match players {
        Some(candidates) => {
            player::play_file_with(candidates, &out_path, volume, TEST_PLAYBACK_TIMEOUT)
        }
        None => player::play_file(&out_path, volume),
    };
    let _ = std::fs::remove_file(&out_path);
    result?;

    tracing::debug!("{} playback completed", label);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Fake engines are shell scripts in a temp dir and the "player" is `true`, so
    // no real engine or audio device is involved.
    #[cfg(unix)]
    fn fake_engine(dir: &Path, body: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("engine");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.to_string_lossy().to_string()
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn test_render_times_out_when_engine_never_reads_stdin() {
        let dir = tempfile::tempdir().unwrap();
        let engine = fake_engine(dir.path(), "exec sleep 30");
        let text = "x".repeat(1024 * 1024);
        let start = std::time::Instant::now();
        let err = render_then_play_with(
            "fake",
            &engine,
            |_| vec![],
            &text,
            50,
            "wav",
            Duration::from_millis(200),
            Some(&["true"]),
        )
        .await
        .expect_err("a stuck stdin write must time out")
        .to_string();
        assert!(err.contains("timed out"), "unexpected: {err}");
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
