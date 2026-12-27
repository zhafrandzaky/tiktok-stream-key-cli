use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_tiktok-stream-key-cli")
}

#[test]
fn help_flag_prints_usage_and_exits_zero() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Usage:"));
    assert!(stdout.contains("--version"));
    assert!(stdout.contains("Session"));
}

#[test]
fn version_flag_prints_package_version() {
    let output = Command::new(binary()).arg("--version").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn unknown_flag_exits_with_code_2() {
    let output = Command::new(binary()).arg("--bogus").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr).to_lowercase();
    assert!(stderr.contains("unknown"));
}
