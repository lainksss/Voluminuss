use std::process::Command;

#[test]
#[ignore = "requires an active Windows render endpoint"]
fn reads_default_endpoint_and_sessions_without_writing() {
    let output = Command::new(env!("CARGO_BIN_EXE_voluminuss"))
        .arg("--probe")
        .output()
        .expect("launch the read-only probe");
    assert!(output.status.success(), "{:?}", output.stderr);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.lines()
            .any(|line| line.starts_with("[0] ") && line.contains("% | muted="))
    );
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
