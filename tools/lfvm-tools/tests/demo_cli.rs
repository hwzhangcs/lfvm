use std::fs;
use std::path::Path;
use std::process::Command;

fn command() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lfvm-tools"))
}

#[test]
fn demo_runs_real_scenario_and_writes_a_report() {
    let dir = tempfile::tempdir().unwrap();
    let report_path = dir.path().join("report with spaces.md");
    let result = command().arg("demo").arg("--out").arg(&report_path).output().unwrap();
    let console = String::from_utf8_lossy(&result.stdout);
    assert!(result.status.success(), "{console}\n{}", String::from_utf8_lossy(&result.stderr));
    let report = fs::read_to_string(report_path).unwrap();
    assert!(report.contains("11 项通过、0 项失败"), "{report}");
    assert!(report.contains("演示目录已自动清理"));
    let demo_dir = console.lines().find_map(|s| s.strip_prefix("演示目录：")).unwrap();
    assert!(!Path::new(demo_dir).exists(), "测试目录未自动清理：{demo_dir}");
}

#[test]
fn demo_never_overwrites_an_existing_report() {
    let dir = tempfile::tempdir().unwrap();
    let report_path = dir.path().join("existing.md");
    fs::write(&report_path, "原有报告").unwrap();
    let result = command().arg("demo").arg("--out").arg(&report_path).output().unwrap();
    assert!(!result.status.success());
    assert_eq!(fs::read_to_string(report_path).unwrap(), "原有报告");
}
