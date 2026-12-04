//! 集成测试：`code-manager-cli run` 用指定配置启动 claude。
//!
//! 用 PATH 中的假 `claude` 脚本验证：launch settings 已生成、参数原样透传、
//! 退出码透传，且全局 settings.json 与绑定保持不变。仅 Unix 环境可执行。

#![cfg(unix)]

mod common;

use common::IntegrationEnv;
use serde_json::{json, Value};
use serial_test::serial;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn run_cli(env: &IntegrationEnv, args: &[&str], path: Option<&Path>, lang: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_code-manager-cli"));
    command
        .args(args)
        .env("CODE_MANAGER_HOME_OVERRIDE", &env.root)
        .env("CODE_MANAGER_APP_DATA_DIR_OVERRIDE", env.app_data_dir())
        .env("LANG", lang)
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES");
    if let Some(bin_dir) = path {
        let combined = match std::env::var_os("PATH") {
            Some(existing) => {
                let mut paths = vec![bin_dir.to_path_buf()];
                paths.extend(std::env::split_paths(&existing));
                std::env::join_paths(paths).expect("应能拼接 PATH")
            }
            None => bin_dir.as_os_str().to_owned(),
        };
        command.env("PATH", combined);
    }
    command.output().expect("运行 code-manager-cli 失败")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn seed_registry(env: &IntegrationEnv, binding: Option<&str>) {
    let bindings = match binding {
        Some(id) => json!({
            "userProfileId": id,
            "userLastAppliedAt": "2026-01-01T00:00:00Z"
        }),
        None => json!({}),
    };
    let registry = json!({
        "$schema": "https://json.schemastore.org/code-manager-config-registry.json",
        "version": 2,
        "app": {},
        "profiles": [{
            "id": "p-demo",
            "name": "Demo",
            "description": "",
            "settings": {"model": "claude-opus-4-7"},
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        }],
        "bindings": bindings
    });
    env.write_app_data_file(
        "config-registry.json",
        &serde_json::to_string_pretty(&registry).unwrap(),
    );
}

/// 写一个假的 claude：打印收到的参数后以 7 退出。
fn fake_claude(env: &IntegrationEnv) -> PathBuf {
    let bin_dir = env.root.join("fake-bin");
    fs::create_dir_all(&bin_dir).expect("应可创建 fake bin 目录");
    let path = bin_dir.join("claude");
    fs::write(&path, "#!/bin/sh\necho \"ARGS:$@\"\nexit 7\n").expect("应可写入 fake claude");
    let mut permissions = fs::metadata(&path).expect("应能读取元数据").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("应能设置可执行权限");
    path
}

#[test]
#[serial]
fn run_uses_profile_without_touching_global_state() {
    let env = IntegrationEnv::new("cli-run-basic");
    seed_registry(&env, None);
    fake_claude(&env);

    let output = run_cli(
        &env,
        &["run", "Demo", "--", "--foo", "bar"],
        Some(&env.root.join("fake-bin")),
        "en_US.UTF-8",
    );
    assert_eq!(output.status.code(), Some(7), "stderr: {}", stderr(&output));

    let text = stdout(&output);
    assert!(
        !text.contains("Launching claude"),
        "stdout 应完整留给 claude 本身，启动信息走 stderr：{text}"
    );
    assert!(text.contains("ARGS:--settings"), "stdout: {text}");
    assert!(text.contains("--foo bar"), "stdout: {text}");
    assert!(
        stderr(&output).contains("Launching claude with profile Demo"),
        "stderr: {}",
        stderr(&output)
    );

    // launch settings 文件包含解析后的配置
    let launch_path = env
        .app_data_dir()
        .join("launch")
        .join("p-demo.settings.json");
    let launch: Value = serde_json::from_str(
        &fs::read_to_string(&launch_path).expect("应生成 launch settings 文件"),
    )
    .expect("launch settings 应是合法 JSON");
    assert_eq!(launch["model"], "claude-opus-4-7");

    // 全局 settings.json 与绑定保持不变
    assert!(
        !env.claude_dir().join("settings.json").exists(),
        "run 不应写入全局 settings.json"
    );
    let registry: Value = serde_json::from_str(
        &fs::read_to_string(env.app_data_dir().join("config-registry.json")).unwrap(),
    )
    .unwrap();
    assert!(registry["bindings"].get("userProfileId").is_none());
}

#[test]
#[serial]
fn run_json_header_goes_to_stderr() {
    let env = IntegrationEnv::new("cli-run-json");
    seed_registry(&env, None);
    fake_claude(&env);

    let output = run_cli(
        &env,
        &["--json", "run", "Demo"],
        Some(&env.root.join("fake-bin")),
        "en_US.UTF-8",
    );
    assert_eq!(output.status.code(), Some(7), "stderr: {}", stderr(&output));

    let text = stdout(&output);
    assert!(text.contains("ARGS:"), "stdout 应保留 claude 输出: {text}");
    assert!(
        !text.contains("\"profileId\""),
        "stdout 不应混入 CLI 头部: {text}"
    );

    let header: Value =
        serde_json::from_str(stderr(&output).trim()).expect("stderr 应是一行 JSON 头部");
    assert_eq!(header["profileId"], "p-demo");
    assert_eq!(header["name"], "Demo");
    assert!(header["settingsPath"].as_str().is_some());
}

#[test]
#[serial]
fn run_reports_unknown_profile() {
    let env = IntegrationEnv::new("cli-run-missing");
    seed_registry(&env, None);

    let output = run_cli(&env, &["run", "ghost"], None, "en_US.UTF-8");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("Profile not found 'ghost'"),
        "stderr: {}",
        stderr(&output)
    );
}
