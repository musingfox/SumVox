// macOS say command TTS provider

use std::time::Duration;

use async_trait::async_trait;

use super::render::render_then_play;
#[cfg(test)]
use super::render::render_then_play_with;
use super::TtsProvider;
use crate::error::Result;

const BINARY: &str = "say";

// A ~4,000 character message took 62.7s to synthesize, so the 30s the WAV
// engines get is not enough.
const SAY_TIMEOUT: Duration = Duration::from_secs(120);

/// Build `say`'s argv. The text is not here: it goes to stdin (`-f -`), so a
/// message starting with `-` can never be read as an option.
fn say_args(voice: Option<&str>, rate: u32, out_path: &std::path::Path) -> Vec<String> {
    let mut args = vec!["-o".to_string(), out_path.to_string_lossy().to_string()];
    if let Some(voice) = voice {
        if !voice.trim().is_empty() {
            args.push("-v".to_string());
            args.push(voice.to_string());
        }
    }
    args.extend(["-r".to_string(), rate.to_string()]);
    args.extend(["-f".to_string(), "-".to_string()]);
    args
}

/// macOS TTS provider using the built-in `say` command
pub struct MacOsTtsProvider {
    voice_name: Option<String>,
    rate: u32,
    // `say` itself has no volume flag, so we render to a file and let the
    // platform player apply the volume on playback. This also routes macOS TTS
    // through the same playback choke point as every other provider (honors the
    // volume knob on output devices with no software system volume, drives the
    // avatar).
    volume: u32,
}

impl MacOsTtsProvider {
    pub fn new(voice_name: Option<String>, rate: u32, volume: u32) -> Self {
        Self {
            voice_name,
            rate,
            volume,
        }
    }
}

#[async_trait]
impl TtsProvider for MacOsTtsProvider {
    fn name(&self) -> &str {
        "macos"
    }

    fn is_available(&self) -> bool {
        // macOS say is always available on macOS
        cfg!(target_os = "macos")
    }

    async fn speak(&self, text: &str) -> Result<bool> {
        tracing::info!(
            "Speaking with macOS say: voice={:?}, rate={}, volume={}",
            self.voice_name,
            self.rate,
            self.volume
        );

        // `say` cannot write WAV, so the file is AIFF.
        render_then_play(
            "macos",
            BINARY,
            |out| say_args(self.voice_name.as_deref(), self.rate, out),
            text,
            self.volume,
            "aiff",
            SAY_TIMEOUT,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_speak_empty_message() {
        let provider = MacOsTtsProvider::new(Some("Tingting".to_string()), 200, 100);
        let result = provider.speak("").await.unwrap();
        assert!(!result);
        assert!(!provider.speak("   ").await.unwrap());
    }

    // Exercises the full render-to-file + playback path at a low volume; fails
    // if `say -o` or the playback handoff breaks. Volume 1 stays near-silent.
    #[cfg(target_os = "macos")]
    #[tokio::test]
    #[ignore = "e2e-audio"]
    async fn test_speak_renders_and_plays() {
        let provider = MacOsTtsProvider::new(None, 300, 1);
        let result = provider.speak("test").await.unwrap();
        assert!(result);
    }

    // Fake `say` and a `true` "player" in a temp dir: no real say, no audio.
    #[cfg(unix)]
    fn fake_say(dir: &std::path::Path, body: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("say");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.to_string_lossy().to_string()
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn test_macos_say_text_only_on_stdin() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().display();
        let say = fake_say(
            dir.path(),
            &format!(
                "echo \"$@\" > {d}/args\ncat > {d}/stdin\n\
                 while [ $# -gt 0 ]; do [ \"$1\" = -o ] && echo aiff > \"$2\"; shift; done"
            ),
        );
        let text = "-secret words";
        let out = render_then_play_with(
            "macos",
            &say,
            |out| say_args(Some("Tingting"), 200, out),
            text,
            50,
            "aiff",
            Duration::from_secs(10),
            Some(&["true"]),
        )
        .await;
        let args = std::fs::read_to_string(dir.path().join("args")).unwrap();
        assert!(!args.contains("secret"), "text leaked into argv: {args}");
        assert!(args.contains("-v Tingting -r 200 -f -"), "argv: {args}");
        assert!(args.contains(".aiff"), "argv: {args}");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("stdin")).unwrap(),
            text
        );
        assert!(out.unwrap());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn test_macos_say_timeout_errors_and_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let say = fake_say(dir.path(), "exec sleep 30");
        // Leave a partial file at the output path up front, as a say that was
        // killed mid-synthesis would, so the cleanup is checked deterministically.
        let out_path = std::sync::Mutex::new(None);
        let start = std::time::Instant::now();
        let err = render_then_play_with(
            "macos",
            &say,
            |out| {
                std::fs::write(out, "partial").unwrap();
                *out_path.lock().unwrap() = Some(out.to_path_buf());
                say_args(None, 200, out)
            },
            "hello",
            50,
            "aiff",
            Duration::from_millis(200),
            Some(&["true"]),
        )
        .await
        .expect_err("a hung say must time out")
        .to_string();
        assert!(err.contains("timed out"), "unexpected: {err}");
        assert!(start.elapsed() < Duration::from_secs(5));
        let out = out_path.lock().unwrap().take().unwrap();
        assert!(!out.exists(), "temp file left: {}", out.display());
    }

    #[test]
    fn test_macos_say_args_skip_blank_voice() {
        let p = std::path::Path::new("/tmp/o.aiff");
        assert_eq!(
            say_args(Some("  "), 150, p),
            ["-o", "/tmp/o.aiff", "-r", "150", "-f", "-"]
        );
    }
}
