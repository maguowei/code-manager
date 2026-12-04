//! `code-manager-cli` 的命令行实现。
//!
//! CLI 与桌面应用共用同一份配置注册表和写锁；这里只负责参数解析、名称解析
//! 与终端输出，配置合并与落盘仍由 `config` 模块负责。
//!
//! 自有文案跟随系统 `LANG`（`LC_ALL` > `LC_MESSAGES` > `LANG`），
//! 后端返回的错误原文按原样透传，避免吞掉排障信息。

use std::env;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use serde::Serialize;

use crate::config::{self, ConfigProfile, ConfigRegistry};

/// CLI 自有文案使用的 locale；不影响 JSON 输出的字段与值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Locale {
    Zh,
    En,
}

struct Messages {
    about: &'static str,
    json_help: &'static str,
    list_about: &'static str,
    current_about: &'static str,
    apply_about: &'static str,
    run_about: &'static str,
    profile_arg_help: &'static str,
    dry_run_help: &'static str,
    run_args_help: &'static str,
    profile_not_found: &'static str,
    ambiguous_prefix: &'static str,
    applied: &'static str,
    would_apply: &'static str,
    launching: &'static str,
    claude_not_found: &'static str,
    wait_claude_failed: &'static str,
    target_label: &'static str,
    settings_label: &'static str,
    error_prefix: &'static str,
    list_header: &'static str,
    no_profiles: &'static str,
    provider_label: &'static str,
    provider_none: &'static str,
    last_applied_label: &'static str,
    never_applied: &'static str,
    mismatch_warning: &'static str,
    overwrites_warning: &'static str,
    not_bound: &'static str,
    dangling_binding: &'static str,
}

const ZH: Messages = Messages {
    about: "Code Manager 配置命令行工具",
    json_help: "输出稳定 JSON（不受语言环境影响）",
    list_about: "列出全部配置及当前绑定状态",
    current_about: "输出当前绑定的配置",
    apply_about: "按名称或 ID 应用配置，写入 ~/.claude/settings.json",
    run_about: "用指定配置启动 claude，不改变全局绑定",
    profile_arg_help: "配置名称或 ID",
    dry_run_help: "只展示将写入的内容，不修改文件",
    run_args_help: "透传给 claude 的参数（`--` 之后原样传递）",
    profile_not_found: "未找到配置",
    ambiguous_prefix: "配置名称不唯一，请改用 ID 或更精确的名称：",
    applied: "已应用配置",
    would_apply: "将应用配置",
    launching: "使用配置启动 claude",
    claude_not_found: "未找到 claude CLI，请确认 Claude Code 已安装并可在 PATH 中访问",
    wait_claude_failed: "等待 claude 退出失败",
    target_label: "目标文件",
    settings_label: "最终设置",
    error_prefix: "错误",
    list_header: "配置列表：",
    no_profiles: "暂无配置，请先在 Code Manager 中创建。",
    provider_label: "供应商",
    provider_none: "无",
    last_applied_label: "最近应用",
    never_applied: "从未",
    mismatch_warning:
        "警告：当前绑定配置与 ~/.claude/settings.json 不一致，可在 Code Manager 中重新应用或接管。",
    overwrites_warning: "警告：目标配置与当前 ~/.claude/settings.json 不一致，应用会覆盖现有内容。",
    not_bound: "当前没有绑定任何配置",
    dangling_binding: "当前绑定的配置不存在",
};

const EN: Messages = Messages {
    about: "Code Manager configuration CLI",
    json_help: "Print stable JSON (independent of locale)",
    list_about: "List all profiles and the active binding",
    current_about: "Print the active profile",
    apply_about: "Apply a profile by name or ID, writing ~/.claude/settings.json",
    run_about: "Launch claude with a profile without changing the global binding",
    profile_arg_help: "Profile name or ID",
    dry_run_help: "Show what would be written without changing files",
    run_args_help: "Arguments passed through to claude (everything after `--`)",
    profile_not_found: "Profile not found",
    ambiguous_prefix: "Profile name is ambiguous; use an ID or a more precise name:",
    applied: "Applied profile",
    would_apply: "Would apply profile",
    launching: "Launching claude with profile",
    claude_not_found: "claude CLI not found; make sure Claude Code is installed and on PATH",
    wait_claude_failed: "Failed to wait for claude to exit",
    target_label: "Target",
    settings_label: "Resolved settings",
    error_prefix: "error",
    list_header: "Profiles:",
    no_profiles: "No profiles yet. Create one in Code Manager first.",
    provider_label: "provider",
    provider_none: "none",
    last_applied_label: "Last applied",
    never_applied: "never",
    mismatch_warning:
        "Warning: the active profile differs from ~/.claude/settings.json; re-apply or import it in Code Manager.",
    overwrites_warning:
        "Warning: the target profile differs from the current ~/.claude/settings.json; applying will overwrite it.",
    not_bound: "No profile is currently bound",
    dangling_binding: "The bound profile no longer exists",
};

fn messages(locale: Locale) -> &'static Messages {
    match locale {
        Locale::Zh => &ZH,
        Locale::En => &EN,
    }
}

/// 按 POSIX 优先级解析 locale：`LC_ALL` > `LC_MESSAGES` > `LANG`。
/// 中文环境（`zh`、`zh_CN.UTF-8` 等）输出中文，其余与缺失一律回退英文。
fn resolve_locale() -> Locale {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        let Ok(value) = env::var(key) else {
            continue;
        };
        if value.trim().is_empty() {
            continue;
        }
        return locale_from_value(&value);
    }
    Locale::En
}

fn locale_from_value(value: &str) -> Locale {
    if value.trim().to_ascii_lowercase().starts_with("zh") {
        Locale::Zh
    } else {
        Locale::En
    }
}

#[derive(Parser)]
#[command(name = "code-manager-cli", version, disable_help_subcommand = true)]
struct Cli {
    /// 输出稳定 JSON，便于脚本消费
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 列出全部配置及当前绑定状态
    List,
    /// 输出当前绑定的配置
    Current,
    /// 按名称或 ID 应用配置
    #[command(alias = "switch", alias = "use")]
    Apply {
        /// 配置名称或 ID
        query: String,
        /// 只展示将写入的内容，不修改文件
        #[arg(long)]
        dry_run: bool,
    },
    /// 用指定配置启动 claude，不改变全局绑定
    Run {
        /// 配置名称或 ID
        query: String,
        /// 透传给 claude 的参数（`--` 之后的参数原样传递）
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

fn localized_command(locale: Locale) -> clap::Command {
    let messages = messages(locale);
    Cli::command()
        .about(messages.about)
        .mut_arg("json", |arg| arg.help(messages.json_help))
        .mut_subcommand("list", |command| command.about(messages.list_about))
        .mut_subcommand("current", |command| command.about(messages.current_about))
        .mut_subcommand("apply", |command| {
            command
                .about(messages.apply_about)
                .mut_arg("query", |arg| arg.help(messages.profile_arg_help))
                .mut_arg("dry_run", |arg| arg.help(messages.dry_run_help))
        })
        .mut_subcommand("run", |command| {
            command
                .about(messages.run_about)
                .mut_arg("query", |arg| arg.help(messages.profile_arg_help))
                .mut_arg("args", |arg| arg.help(messages.run_args_help))
        })
}

/// 进程入口；返回进程退出码。参数错误由 clap 直接打印并以非 0 退出。
pub fn run() -> i32 {
    let locale = resolve_locale();
    let messages = messages(locale);
    let matches = localized_command(locale).get_matches();
    let cli = match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(error) => {
            let _ = error.print();
            return 2;
        }
    };

    let result = match cli.command {
        Commands::List => list(messages, locale, cli.json).map(|()| 0),
        Commands::Current => current(messages, locale, cli.json).map(|()| 0),
        Commands::Apply { query, dry_run } => {
            apply(messages, cli.json, &query, dry_run).map(|()| 0)
        }
        Commands::Run { query, args } => run_profile(messages, cli.json, &query, &args),
    };

    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{}: {}", messages.error_prefix, error);
            1
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfileSummary {
    id: String,
    name: String,
    description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider_name: Option<String>,
    active: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListOutput {
    #[serde(skip_serializing_if = "Option::is_none")]
    active_profile_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_applied_at: Option<String>,
    settings_mismatch: bool,
    profiles: Vec<ProfileSummary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CurrentOutput {
    id: String,
    name: String,
    description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_applied_at: Option<String>,
    settings_mismatch: bool,
}

fn list(messages: &Messages, locale: Locale, json: bool) -> Result<(), String> {
    let registry = config::load_registry()?;
    let settings_mismatch = config::detect_active_user_settings_mismatch(&registry).is_some();
    let active_profile_id = registry.bindings.user_profile_id.clone();
    let last_applied_at = registry.bindings.user_last_applied_at.clone();
    let profiles = profile_summaries(&registry, locale, active_profile_id.as_deref());

    if json {
        let output = ListOutput {
            active_profile_id,
            last_applied_at,
            settings_mismatch,
            profiles,
        };
        return print_json(&output);
    }

    println!("{}", messages.list_header);
    if profiles.is_empty() {
        println!("  {}", messages.no_profiles);
    }
    for profile in &profiles {
        let marker = if profile.active { "*" } else { " " };
        let provider = profile
            .provider_name
            .as_deref()
            .unwrap_or(messages.provider_none);
        println!(
            "{} {}  (id: {}, {}: {})",
            marker, profile.name, profile.id, messages.provider_label, provider
        );
    }
    let last_applied = last_applied_at.as_deref().unwrap_or(messages.never_applied);
    println!("{}: {}", messages.last_applied_label, last_applied);
    if settings_mismatch {
        println!("{}", messages.mismatch_warning);
    }
    Ok(())
}

fn current(messages: &Messages, locale: Locale, json: bool) -> Result<(), String> {
    let registry = config::load_registry()?;
    let active_profile_id = registry
        .bindings
        .user_profile_id
        .clone()
        .ok_or_else(|| messages.not_bound.to_string())?;
    let profile = registry
        .profiles
        .iter()
        .find(|profile| profile.id == active_profile_id)
        .ok_or_else(|| format!("{} '{}'", messages.dangling_binding, active_profile_id))?;
    let settings_mismatch = config::detect_active_user_settings_mismatch(&registry).is_some();
    let provider_name = provider_display_name(profile.provider_id.as_deref(), locale);

    if json {
        let output = CurrentOutput {
            id: profile.id.clone(),
            name: profile.name.clone(),
            description: profile.description.clone(),
            provider_id: profile.provider_id.clone(),
            provider_name,
            last_applied_at: registry.bindings.user_last_applied_at.clone(),
            settings_mismatch,
        };
        return print_json(&output);
    }

    println!("{}  (id: {})", profile.name, profile.id);
    println!(
        "{}: {}",
        messages.provider_label,
        provider_name.as_deref().unwrap_or(messages.provider_none)
    );
    println!(
        "{}: {}",
        messages.last_applied_label,
        registry
            .bindings
            .user_last_applied_at
            .as_deref()
            .unwrap_or(messages.never_applied)
    );
    if settings_mismatch {
        println!("{}", messages.mismatch_warning);
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ApplyOutput {
    applied: bool,
    profile_id: String,
    name: String,
    settings_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    settings: Option<serde_json::Value>,
    /// 目标配置的解析结果与磁盘上的 settings.json 是否不同。
    /// `--dry-run` 时表示「应用会覆盖现有内容」，正式应用时表示「本次写入改变了文件」。
    settings_changed: bool,
}

enum ResolveFailure {
    NotFound,
    Ambiguous(Vec<String>),
}

/// 名称解析顺序：ID 精确匹配 -> 名称精确匹配 -> 名称忽略大小写匹配。
/// 忽略大小写后仍命中多个时视为歧义，由调用方列出候选并退出。
fn resolve_profile<'a>(
    registry: &'a ConfigRegistry,
    query: &str,
) -> Result<&'a ConfigProfile, ResolveFailure> {
    if let Some(profile) = registry.profiles.iter().find(|profile| profile.id == query) {
        return Ok(profile);
    }
    if let Some(profile) = registry
        .profiles
        .iter()
        .find(|profile| profile.name == query)
    {
        return Ok(profile);
    }
    let normalized = query.trim().to_lowercase();
    let matches: Vec<&ConfigProfile> = registry
        .profiles
        .iter()
        .filter(|profile| profile.name.trim().to_lowercase() == normalized)
        .collect();
    match matches.as_slice() {
        [] => Err(ResolveFailure::NotFound),
        [profile] => Ok(profile),
        _ => Err(ResolveFailure::Ambiguous(
            matches
                .iter()
                .map(|profile| format!("{} (id: {})", profile.name, profile.id))
                .collect(),
        )),
    }
}

fn apply(messages: &Messages, json: bool, query: &str, dry_run: bool) -> Result<(), String> {
    let registry = config::load_registry()?;
    let profile = match resolve_profile(&registry, query) {
        Ok(profile) => profile,
        Err(failure) => return Err(resolve_failure_message(messages, query, failure)),
    };
    let profile_id = profile.id.clone();
    let profile_name = profile.name.clone();
    let settings_path = config::profile_settings_path()?
        .to_string_lossy()
        .to_string();
    let resolved = config::resolve_profile_settings(profile)?;
    // 与磁盘现状比较的是「目标配置」，而不是当前绑定配置：
    // 提示的是这次应用会不会覆盖现有内容。
    let settings_changed = !config::resolved_settings_match_user_settings(&resolved);

    if dry_run {
        if json {
            return print_json(&ApplyOutput {
                applied: false,
                profile_id,
                name: profile_name,
                settings_path,
                settings: Some(resolved),
                settings_changed,
            });
        }
        println!(
            "{} {}  (id: {})",
            messages.would_apply, profile_name, profile_id
        );
        println!("{}: {}", messages.target_label, settings_path);
        println!("{}:", messages.settings_label);
        println!(
            "{}",
            serde_json::to_string_pretty(&resolved).map_err(|error| error.to_string())?
        );
        if settings_changed {
            println!("{}", messages.overwrites_warning);
        }
        return Ok(());
    }

    config::apply_profile_inner(profile_id.clone())?;
    if json {
        return print_json(&ApplyOutput {
            applied: true,
            profile_id,
            name: profile_name,
            settings_path,
            settings: None,
            settings_changed,
        });
    }
    println!(
        "{} {}  (id: {})",
        messages.applied, profile_name, profile_id
    );
    println!("{}: {}", messages.target_label, settings_path);
    Ok(())
}

fn resolve_failure_message(messages: &Messages, query: &str, failure: ResolveFailure) -> String {
    match failure {
        ResolveFailure::NotFound => format!("{} '{}'", messages.profile_not_found, query),
        ResolveFailure::Ambiguous(candidates) => {
            let mut message = messages.ambiguous_prefix.to_string();
            for candidate in candidates {
                message.push_str(&format!("\n  - {candidate}"));
            }
            message
        }
    }
}

/// 用指定配置启动 claude：只写 launch settings 文件并透传参数，
/// 不修改全局 `~/.claude/settings.json` 与注册表绑定。
fn run_profile(
    messages: &Messages,
    json: bool,
    query: &str,
    claude_args: &[String],
) -> Result<i32, String> {
    let (profile_name, profile_id, settings_path) = {
        // 准备 launch 文件需要在锁内读取一致的注册表；启动 claude 前就释放锁，
        // 避免交互式会话期间长期占用配置写锁。
        let _lock = crate::utils::lock_config()?;
        let registry = config::load_registry()?;
        let profile = match resolve_profile(&registry, query) {
            Ok(profile) => profile,
            Err(failure) => return Err(resolve_failure_message(messages, query, failure)),
        };
        let profile_id = profile.id.clone();
        let profile_name = profile.name.clone();
        let payload = config::prepare_profile_launch_in_registry(&registry, &profile_id)?;
        (profile_name, profile_id, payload.settings_path)
    };

    // 头部信息一律走 stderr：claude 以交互方式继承 stdout/stderr，
    // stdout 必须完整留给 claude 自己的输出，否则 `--json` 会被交互内容污染。
    if json {
        let header = serde_json::json!({
            "profileId": profile_id,
            "name": profile_name,
            "settingsPath": settings_path,
        });
        eprintln!(
            "{}",
            serde_json::to_string(&header).map_err(|error| error.to_string())?
        );
    } else {
        eprintln!(
            "{} {}  (id: {})",
            messages.launching, profile_name, profile_id
        );
    }

    let mut args = Vec::with_capacity(claude_args.len() + 2);
    args.push("--settings".to_string());
    args.push(settings_path);
    args.extend(claude_args.iter().cloned());

    let mut child = crate::claude_cli::spawn_interactive(&args).map_err(|error| match error {
        crate::claude_cli::ClaudeCliError::NotFound => messages.claude_not_found.to_string(),
        other => other.to_string(),
    })?;
    let status = child
        .wait()
        .map_err(|error| format!("{}: {}", messages.wait_claude_failed, error))?;
    Ok(status.code().unwrap_or(1))
}

fn profile_summaries(
    registry: &ConfigRegistry,
    locale: Locale,
    active_profile_id: Option<&str>,
) -> Vec<ProfileSummary> {
    registry
        .profiles
        .iter()
        .map(|profile| ProfileSummary {
            id: profile.id.clone(),
            name: profile.name.clone(),
            description: profile.description.clone(),
            provider_id: profile.provider_id.clone(),
            provider_name: provider_display_name(profile.provider_id.as_deref(), locale),
            active: active_profile_id == Some(profile.id.as_str()),
        })
        .collect()
}

fn provider_display_name(provider_id: Option<&str>, locale: Locale) -> Option<String> {
    let provider_id = provider_id?;
    let provider = config::builtin_providers()
        .iter()
        .find(|provider| provider.id == provider_id)?;
    let localized = match locale {
        Locale::Zh => provider.localized_name.as_ref().map(|name| name.zh.clone()),
        Locale::En => provider.localized_name.as_ref().map(|name| name.en.clone()),
    };
    Some(
        localized
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| provider.name.clone()),
    )
}

fn print_json<T: Serialize>(value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    println!("{text}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_detection_treats_zh_variants_as_chinese() {
        assert_eq!(locale_from_value("zh"), Locale::Zh);
        assert_eq!(locale_from_value("zh_CN.UTF-8"), Locale::Zh);
        assert_eq!(locale_from_value("zh-Hant"), Locale::Zh);
    }

    #[test]
    fn locale_detection_falls_back_to_english() {
        assert_eq!(locale_from_value("en_US.UTF-8"), Locale::En);
        assert_eq!(locale_from_value("C"), Locale::En);
        assert_eq!(locale_from_value("POSIX"), Locale::En);
        assert_eq!(locale_from_value("fr_FR.UTF-8"), Locale::En);
    }
}
