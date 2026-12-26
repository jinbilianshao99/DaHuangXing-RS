#!/usr/bin/env bash
# DaHuangXing-RS v0.10.0 — Linux x86_64 安装器（可指定安装目录）
# 用法：
#   bash DaHuangXing-RS-v0.10.0-linux-x86_64-installer.sh                 # 交互式询问安装目录
#   bash DaHuangXing-RS-v0.10.0-linux-x86_64-installer.sh --dir /opt/DaHuangXing-RS --yes
#   bash DaHuangXing-RS-v0.10.0-linux-x86_64-installer.sh --dir ~/Games/DHX
# 环境变量：DHX_SKIP_SELFTEST=1 跳过安装后的无头自检
set -euo pipefail

APP_NAME="DaHuangXing-RS"
APP_TITLE="凡人问仙录·大荒行"
APP_VERSION="0.10.0"
DEFAULT_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/DaHuangXing-RS"
INSTALL_DIR=""
ASSUME_YES=0
MARKER="__DHX_PAYLOAD_BELOW__"

usage() {
  cat <<EOF
${APP_TITLE}（${APP_NAME}）v${APP_VERSION} Linux x86_64 安装器

用法: bash $0 [选项]
  --dir <目录>   指定安装目录（默认 ${DEFAULT_DIR}）
  --yes, -y      非交互模式（使用默认或 --dir 指定的目录）
  --help, -h     显示本帮助

安装内容：${APP_NAME}.x86_64、libdhx_godot.so、data/*.toml、README.txt、
THIRD_PARTY_NOTICES.txt、uninstall.sh，以及桌面菜单项与 ~/.local/bin 软链接。
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --dir) INSTALL_DIR="${2:-}"; shift 2 ;;
    --dir=*) INSTALL_DIR="${1#--dir=}"; shift ;;
    --yes|-y) ASSUME_YES=1; shift ;;
    --help|-h) usage; exit 0 ;;
    *) echo "未知参数: $1" >&2; usage >&2; exit 2 ;;
  esac
done

if [ -z "$INSTALL_DIR" ]; then
  if [ "$ASSUME_YES" -eq 1 ] || [ ! -t 0 ]; then
    INSTALL_DIR="$DEFAULT_DIR"
  else
    printf "请输入安装目录 [%s]: " "$DEFAULT_DIR"
    read -r ans || true
    INSTALL_DIR="${ans:-$DEFAULT_DIR}"
  fi
fi
case "$INSTALL_DIR" in
  "~") INSTALL_DIR="$HOME" ;;
  "~/"*) INSTALL_DIR="$HOME/${INSTALL_DIR#\~/}" ;;
esac
# 规范化为绝对路径（目录可能尚不存在）
case "$INSTALL_DIR" in
  /*) ;;
  *) INSTALL_DIR="$(pwd)/$INSTALL_DIR" ;;
esac

SELF="$0"
# 读取自身脚本路径（支持通过 bash 脚本 或 直接执行）
if [ ! -f "$SELF" ]; then echo "无法定位安装器自身路径" >&2; exit 1; fi
LINE="$(grep -a -b -m1 "^${MARKER}\$" "$SELF" | cut -d: -f1)"
if [ -z "$LINE" ]; then echo "安装包损坏：未找到负载标记" >&2; exit 1; fi
# grep -b 给出 0 基字节偏移；tail -c +N 的 N 是 1 基字节序号，故 +2
START=$((LINE + ${#MARKER} + 2))

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
tail -c +"$START" "$SELF" | tar xzf - -C "$TMP" --strip-components=1

echo "==> 安装 ${APP_TITLE} v${APP_VERSION} 到 ${INSTALL_DIR}"
mkdir -p "$INSTALL_DIR/data"
install -m 0755 "$TMP/${APP_NAME}.x86_64" "$INSTALL_DIR/${APP_NAME}.x86_64"
install -m 0755 "$TMP/libdhx_godot.so" "$INSTALL_DIR/libdhx_godot.so"
install -m 0644 "$TMP/README.txt" "$INSTALL_DIR/README.txt"
install -m 0644 "$TMP/THIRD_PARTY_NOTICES.txt" "$INSTALL_DIR/THIRD_PARTY_NOTICES.txt"
install -m 0644 "$TMP"/data/*.toml "$INSTALL_DIR/data/"

# 卸载脚本
cat > "$INSTALL_DIR/uninstall.sh" <<'EOS'
#!/usr/bin/env bash
set -euo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
APPS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
rm -f "$APPS_DIR/dahuangxing-rs.desktop"
rm -f "$HOME/.local/bin/dahuangxing-rs"
cd /
rm -rf "$DIR"
echo "已卸载 DaHuangXing-RS（${DIR}）"
EOS
chmod 0755 "$INSTALL_DIR/uninstall.sh"

# 桌面菜单项与命令行入口
APPS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$APPS_DIR"
cat > "$APPS_DIR/dahuangxing-rs.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=${APP_TITLE}
Comment=DaHuangXing-RS v0.10.0 宗门往来
Exec="${INSTALL_DIR}/${APP_NAME}.x86_64"
Path=${INSTALL_DIR}
Terminal=false
Categories=Game;
EOF
mkdir -p "$HOME/.local/bin"
ln -sf "${INSTALL_DIR}/${APP_NAME}.x86_64" "$HOME/.local/bin/dahuangxing-rs"

echo "==> 已安装：${INSTALL_DIR}/${APP_NAME}.x86_64"
echo "    运行：${INSTALL_DIR}/${APP_NAME}.x86_64  （或命令行 dahuangxing-rs，需 ~/.local/bin 在 PATH）"
echo "    卸载：${INSTALL_DIR}/uninstall.sh"

if [ "${DHX_SKIP_SELFTEST:-0}" != "1" ]; then
  echo "==> 无头自检（内容加载/建局/存读档）..."
  if "${INSTALL_DIR}/${APP_NAME}.x86_64" --headless -- --selftest 2>/dev/null | grep -q DHX_SELFTEST_OK; then
    echo "    自检通过 (DHX_SELFTEST_OK)"
  else
    echo "    自检未通过：可能缺少图形/音频运行库（libGL/libX11/libasound 等）。可安装后再运行上方命令查看输出。"
  fi
fi
exit 0
__DHX_PAYLOAD_BELOW__
