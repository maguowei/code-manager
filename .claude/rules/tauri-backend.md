---
paths:
  - "src-tauri/**/*"
  - "src/types.ts"
  - "src/hooks/useTauriEvent.ts"
  - "src-tauri/capabilities/default.json"
---

# Tauri Backend Rules

## 模块拓扑

| 模块 | 职责 |
| --- | --- |
| `lib.rs` | Tauri Builder 编排：插件初始化、tauri-specta command 收集与 handler、托盘、目录 watcher、usage runtime |
| `main.rs` | 二进制入口，仅调用 `code_manager_lib::run()` |
| `utils.rs` | 公共锁、JSON 读写、原子文件写入、应用数据目录解析 |
| `config.rs` | 配置 / Provider 合并落盘、`resolve_profile_settings()`、模型测试、`config-registry.json` |
| `deep_link.rs` | 深度链接：`code-manager://profiles/import` 解析、内嵌 payload / 远端 HTTPS 拉取（SSRF 防护）、pending 队列（peek/ack，切页不丢）与导入链接生成 |
| `memory.rs` | 用户级 `CLAUDE.md` 与 `rules/*.md` 的托管、导入、启停 |
| `skills.rs` | Skills 启停、`~/.codex/skills/<id>` 软链同步、`SKILL.md` 读写、文件树扫描 |
| `history.rs` | `~/.claude/history.jsonl` 读取、会话详情解析、轮询变更 |
| `stats.rs` | `~/.claude.json` 统计快照读取、项目最近会话提取 |
| `usage.rs` | Token 用量扫描、SQLite 缓存、价目表加载与刷新、增量重扫 |
| `project.rs` | 项目 Git 状态、worktree、分支/worktree 清理 preview/apply、本地数据清理 |
| `claude_directory.rs` | `~/.claude` 文件树、文件预览、创建、重命名、删除与外部打开 |
| `claude_directory_watcher.rs` | `~/.claude` 变更监听并广播 `claude-directory-changed` |
| `claude_cli.rs` | Claude CLI 解析与执行：优先当前 `PATH`，再查官方 native 安装目录与 macOS Homebrew 标准目录；`spawn_interactive()` 以继承 stdio 的方式启动交互式会话 |
| `cli.rs` | `code-manager-cli` 子命令实现：`list` / `current` / `apply`（含 `--dry-run`）/ `run`，名称解析、locale 文案、JSON 输出；与桌面端共用 `config-registry.json` 与 `lock_config()` 写锁 |
| `bin/code-manager-cli.rs` | `code-manager-cli` 独立二进制入口，只把 `cli::run()` 的返回值作为进程退出码 |
| `native_open.rs` | 默认终端 / 编辑器跨平台启动、本机检测受支持工具清单 |
| `terminal_focus.rs` | macOS 上 `pid -> tty -> AppleScript` 聚焦 Terminal.app / iTerm / Ghostty；herdr 会话两跳聚焦编排 |
| `herdr.rs` | herdr 会话聚焦：socket API 客户端（NDJSON）、pane 定位（pid 精确 + cwd 兜底）、附着 client 进程发现 |
| `tray.rs` | 系统托盘：配置切换、会话视图、页面导航 |
| `logging.rs` | tauri-plugin-log 配置、日志脱敏 helper、panic hook |
| `plugins.rs` | 插件市场后端操作：触发 `claude plugin list --available --json`，让 claude 按 24h TTL 默认策略刷新插件安装数缓存（不主动删缓存、不强制刷新） |
| `macos_notifications.rs` | macOS 原生通知（`UNUserNotificationCenter`）：发待处理会话通知，点击聚焦对应会话终端 |
| `led.rs` | USB LED 灯效：把托盘会话红绿状态镜像到外接 ANTICATER 设备；macOS 走 hidapi 独立 worker 线程独占设备，非 macOS 仅保留协议层单测 |
| `widget.rs` | 桌面用量浮窗：按偏好动态创建无边框/透明/置顶的第二个 webview 窗口，加载 `index.html?window=widget`，前端据此只渲染浮窗组件；固定尺寸单行状态条（`widget_size` 按所选指标数量计算宽度，偏好变更时由 `sync_widget` 调整），位置经 move 防抖写入 `AppPreferences.floating_widget_geometry`，恢复时按显示器边界钳制、离屏回落默认位置 |
| `auto_memory.rs` | 项目自动记忆查看：读取 `~/.claude/projects/<编码>/memory/`（`MEMORY.md` 索引 + 主题 markdown），供 Projects 页 `ProjectAutoMemoryExplorer` 展示 |
| `migration.rs` | 一次性数据目录迁移（`ai-manager`→`code-manager`）：只搬不可重建的 `~/.config` 应用数据；`usage.db` 与日志刻意不迁移，由首启重建。`lib.rs` setup 调用一次 |
| `sound.rs` | 会话等待输入提示音效：macOS 经 `afplay` 播放 `/System/Library/Sounds/` 系统音效，白名单枚举杜绝路径注入；非 macOS no-op |
| `sleep.rs` | 防止空闲休眠：Claude Code 会话运行时经 IOKit 电源断言阻止 macOS 空闲休眠（可选保持屏幕常亮），由托盘复算会话状态时驱动；不提权、非 macOS no-op（ADR 0001） |

## 先读文件

- Tauri 命令注册：`src-tauri/src/lib.rs`
- Rust 公共工具：`src-tauri/src/utils.rs`
- Tauri capability：`src-tauri/capabilities/default.json`
- 日志与诊断：`src-tauri/src/logging.rs`

## Command 同步流程

新增或修改 Tauri command 时：

1. 在对应 Rust 模块中定义 `#[tauri::command]` + `#[specta::specta]`，返回类型要能被 Specta 导出。
2. 在 `src-tauri/src/lib.rs::build_specta_builder()` 的 `tauri_specta::collect_commands![]` 中注册。
3. 运行 `make bindings` 重新生成 `src/bindings.ts`，再运行 `make bindings-check` 防止 Rust IPC 契约和提交产物漂移。
4. 前端业务代码通过 `src/ipc.ts` 导出的 `ipc` 调用；如生成类型与现有业务类型不完全兼容，在 `src/ipc.ts` 增加窄包装，不在组件中直接 `invoke()`。
5. 同步更新 `src/types.ts`、i18n 文案和相关测试。
6. 如果涉及 Tauri 插件 API，同步检查 `src-tauri/capabilities/default.json`。
7. 浮窗窗口有独立 capability 文件 `src-tauri/capabilities/widget.json`（按 `widget` 窗口 label 授权）；给浮窗相关命令授权时写这里，不要混进 `default.json`。

前端调用示例：

```ts
import { ipc } from "../ipc";

const workspace = await ipc.getConfigWorkspace();
```

`src/bindings.ts` 是自动生成文件，只有它允许直接导入 `@tauri-apps/api/core` 的 `invoke`。`src/ipc-usage-contract.test.ts` 会守护这个边界。

## Rust 公共工具

新增 Rust 存储逻辑时优先复用：

- `lock_config()`
- `lock_memory()`
- `lock_skills()`
- `read_json_file()`
- `read_json_file_strict()`
- `save_json_file()`
- `ensure_dir_and_write()`
- `ensure_dir_and_write_atomic()`

如果要改这些 helper 的语义，先审视所有调用方；它们属于全局基础设施。

## 后端边界

- 后端继续负责配置合并、路径校验、目录遍历安全、真实落盘和日志脱敏。
- 路径相关 command 必须防止绝对路径和 `..` 路径逃逸。
- **只读跟随软链（ADR 0002）**：`claude_directory` 与项目级 `.claude` 的**扫描 / 预览**允许跟随符号链接，目标可在受控 root 外；相对路径仍禁止 `..` / 绝对段。用户级与项目级（含项目 `.claude` 根目录本身是软链）共用该只读契约。
- **写操作与外部编辑器仍拒绝软链路径**：新建 / 重命名 / 删除，以及 `open_claude_file_in_editor` / `open_project_claude_file_in_editor`，路径一旦经过软链组件必须拒绝；项目侧创建设置文件时若 `.claude` 根是软链也拒绝。
- 日志脱敏字段清单与日志格式规范见 `.claude/rules/projects-tray-diagnostics.md` 的「日志与诊断」一节，不要在两处维护副本。

## 用量 runtime 与 SQLite

- 用量扫描、价格刷新、watcher 增量重扫由 `usage::start_usage_runtime(app)` 在 `lib.rs::setup` 中启动；启动顺序：托盘 -> claude 目录 watcher -> usage runtime。
- SQLite 数据库文件名常量 `usage::USAGE_DB_FILENAME = "usage.db"`，由 `usage::start_usage_runtime(app)` 通过 `sqlx` 直接打开；实际文件位于 Tauri `app_config_dir()` 下的 `usage.db`。
- 新增用量字段必须同步：`USAGE_DB_SCHEMA`、初始化/迁移逻辑、`UsageRecord` struct、相关聚合 command、前端 `useUsage.ts` 和 `src/types.ts`。不要只改其中一端。
- 事件链：`claude-directory-changed` -> usage runtime 增量扫描 -> `usage-records-changed`；价格刷新成功后发出 `usage-pricing-updated`。
- WAL 模式可能在 SQLite 应用配置目录生成 `usage.db-wal` 与 `usage.db-shm`，不要把它们当应用数据目录文件备份。

## 集成测试基础设施

- 集成测试放在 `src-tauri/tests/`；共享夹具见 `tests/common/mod.rs` 中的 `IntegrationEnv`。
- `IntegrationEnv` 通过 `CODE_MANAGER_HOME_OVERRIDE` / `CODE_MANAGER_APP_DATA_DIR_OVERRIDE` 隔离 `~/.claude` 与应用数据目录，drop 时自动清理临时目录并还原 env。
- 需要从集成测试访问内部函数时，通过 `lib.rs` 的 `pub mod test_api` 重导出；该模块必须标记 `#[cfg(debug_assertions)]`，不得在 release 产物中暴露。
- 新增集成测试复用 `IntegrationEnv`，不要手动管理 tempdir 或直接写用户目录。

## 验证

通用命令见 `CLAUDE.md` 的「测试与验证」。前后端契约、Tauri command、capability 或 usage migration 变更至少需要 `make bindings-check`、`make build-frontend` 与 `make test-rust`；Rust 行为变更再补 `make check` 和 `make lint-rust`。
