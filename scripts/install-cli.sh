#!/bin/sh
# code-manager-cli 安装脚本
#
# 从 GitHub Release 下载当前平台的预编译二进制，校验 sha256 后安装。
# 只依赖 curl 与 tar，macOS / Linux 自带。
#
# 用法：
#   curl -fsSL https://raw.githubusercontent.com/maguowei/code-manager/main/scripts/install-cli.sh | sh
#
# 可选环境变量：
#   CODE_MANAGER_CLI_VERSION       指定版本（如 1.11.0），缺省为 latest
#   CODE_MANAGER_CLI_INSTALL_DIR   安装目录，缺省 /usr/local/bin，不可写时回退 ~/.local/bin
#
# Windows 不在本脚本覆盖范围内：从 Releases 下载
# code-manager-cli-x86_64-pc-windows-msvc.tar.gz 后自行解包（Win10+ 可用 tar -xzf）。

set -eu

REPO="maguowei/code-manager"
VERSION="${CODE_MANAGER_CLI_VERSION:-latest}"

fail() {
  printf '错误: %s\n' "$*" >&2
  exit 1
}

command -v curl >/dev/null 2>&1 || fail "缺少 curl"
command -v tar >/dev/null 2>&1 || fail "缺少 tar"

os="$(uname -s)"
arch="$(uname -m)"

# target 命名必须与 .github/workflows/release.yml 的 build-cli 矩阵保持一致
case "$os/$arch" in
  Darwin/arm64) target="aarch64-apple-darwin" ;;
  Darwin/x86_64) target="x86_64-apple-darwin" ;;
  Linux/x86_64) target="x86_64-unknown-linux-gnu" ;;
  *)
    fail "不支持的平台 $os/$arch；请到 https://github.com/$REPO/releases 手动下载"
    ;;
esac

asset="code-manager-cli-$target.tar.gz"
if [ "$VERSION" = "latest" ]; then
  base="https://github.com/$REPO/releases/latest/download"
else
  base="https://github.com/$REPO/releases/download/v${VERSION#v}"
fi

workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT INT TERM

printf '下载 %s/%s\n' "$base" "$asset"
curl -fsSL --retry 3 --retry-delay 2 -o "$workdir/$asset" "$base/$asset"
curl -fsSL --retry 3 --retry-delay 2 -o "$workdir/$asset.sha256" "$base/$asset.sha256"

# 校验和文件名形如「<hash>  <asset>」，在压缩包同目录执行才能按文件名匹配
verify_checksum() {
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$workdir" && sha256sum -c "$asset.sha256") >/dev/null
  else
    # macOS 没有 sha256sum，用 shasum 代替
    (cd "$workdir" && shasum -a 256 -c "$asset.sha256") >/dev/null
  fi
}
verify_checksum || fail "校验和与官方发布不一致，已放弃安装"

tar -xzf "$workdir/$asset" -C "$workdir"
[ -f "$workdir/code-manager-cli" ] || fail "压缩包结构与预期不符"
chmod +x "$workdir/code-manager-cli"

install_dir="${CODE_MANAGER_CLI_INSTALL_DIR:-/usr/local/bin}"
if [ ! -d "$install_dir" ] || [ ! -w "$install_dir" ]; then
  if [ -n "${CODE_MANAGER_CLI_INSTALL_DIR:-}" ]; then
    mkdir -p "$install_dir" || fail "无法创建安装目录 $install_dir"
  else
    install_dir="$HOME/.local/bin"
    printf '提示: /usr/local/bin 不可写，改装到 %s\n' "$install_dir"
    mkdir -p "$install_dir" || fail "无法创建安装目录 $install_dir"
  fi
fi

mv "$workdir/code-manager-cli" "$install_dir/code-manager-cli"
printf '已安装: %s/code-manager-cli\n' "$install_dir"
"$install_dir/code-manager-cli" --version 2>/dev/null || true

case ":$PATH:" in
  *":$install_dir:"*) ;;
  *) printf '提示: %s 不在 PATH 中，加入 shell 配置后重开终端即可\n' "$install_dir" ;;
esac
