// Exercise the packaged binary's stdio mode on every build platform, without
// a desktop session, OS permissions, microphone access, or real user data.
use std::io::Write;
use std::process::{Command, Stdio};

fn frame(out: &mut impl Write, data: &[u8]) {
    out.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
    out.write_all(data).unwrap();
}

#[test]
fn isolated_recognizer_reuses_model_and_stops_on_eof() {
    let models = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("models");
    let mut child = Command::new(env!("CARGO_BIN_EXE_sona"))
        .arg("--asr-worker")
        .arg(&models)
        .arg(&models)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    for rate in [48000, 16000] {
        frame(
            &mut pipe,
            format!(r#"[{rate},{{"language":"en"}}]"#).as_bytes(),
        );
        frame(&mut pipe, &vec![0; 4 * (rate / 3 + 1)]);
        frame(&mut pipe, &[]);
    }
    drop(pipe);
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    let replies: Vec<serde_json::Value> = String::from_utf8(result.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(replies.len(), 7);
    assert_eq!(replies[0], "Loaded");
    for session in replies[1..].chunks_exact(3) {
        assert_eq!(session[0], "Ready");
        assert_eq!(session[1]["Partial"][1], false);
        assert_eq!(session[2]["Done"]["transcript"]["text"], "");
    }
}
