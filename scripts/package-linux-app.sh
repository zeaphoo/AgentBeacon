#!/usr/bin/env bash
# 构建 Linux 桌面应用：deb + AppImage。服务二进制以 bundle.resources 内置。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="${DIST_DIR:-$ROOT/dist/linux}"

for command in cargo pnpm node; do
    command -v "$command" >/dev/null 2>&1 || { echo "missing command: $command" >&2; exit 1; }
done
cargo tauri --version >/dev/null 2>&1 || {
    echo "missing tauri-cli; run: cargo install tauri-cli --locked" >&2
    exit 1
}

version="$("$ROOT/scripts/check-versions.sh")"

# Debian 版本号：预发布必须写成 `0.2.0~rc.9`。tarball 里的 `0.2.0-rc.9` 会被 dpkg 解析成
# “上游版本 0.2.0 + Debian 修订 rc.9”，比正式的 `0.2.0` 还大，apt 永远不会升级过去。
deb_version() {
    printf '%s\n' "${1/-/\~}"
}

# 把已打好的 .deb 的 `Version:` 改成 Debian 口径（tauri 的 bundler 原样写入 semver）。
retag_deb() {
    local deb="$1" new_version="$2" work
    command -v dpkg-deb >/dev/null 2>&1 || {
        echo "missing dpkg-deb (needed to fix the debian version)" >&2
        exit 1
    }
    work="$(mktemp -d)"
    dpkg-deb -R "$deb" "$work/pkg"
    sed -i "s/^Version: .*/Version: ${new_version}/" "$work/pkg/DEBIAN/control"
    dpkg-deb --root-owner-group -b "$work/pkg" "$deb" >/dev/null
    rm -rf "$work"
}
if [[ ! -d "$ROOT/web/node_modules" ]]; then
    CI=true pnpm --dir "$ROOT/web" install --frozen-lockfile
fi
pnpm --dir "$ROOT/web" build

cd "$ROOT"
cargo build --release -p agent-beacon
TARGET="$(cargo metadata --no-deps --format-version 1 |
    node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>console.log(JSON.parse(s).target_directory))')"
HELPER="$TARGET/release/agent-beacon"
[[ -f "$HELPER" ]] || { echo "missing $HELPER" >&2; exit 1; }

cp -f "$HELPER" "$ROOT/desktop/src-tauri/agent-beacon"
INJECT="$ROOT/desktop/src-tauri/.bundle-resources.json"
node -e '
const fs = require("fs")
const [src, out] = process.argv.slice(1)
fs.writeFileSync(out, JSON.stringify({ bundle: { resources: { [src]: "agent-beacon" } } }))
' "$ROOT/desktop/src-tauri/agent-beacon" "$INJECT"
cleanup() { rm -f "$ROOT/desktop/src-tauri/agent-beacon" "$INJECT"; }
trap cleanup EXIT

rm -rf "$TARGET/release/bundle/appimage" "$TARGET/release/bundle/appimage_deb" "$DIST_DIR"
mkdir -p "$DIST_DIR"

(cd "$ROOT/desktop/src-tauri" &&
    APPIMAGE_EXTRACT_AND_RUN=1 cargo tauri build --config "$INJECT" --bundles deb,appimage)

shopt -s nullglob
artifacts=("$TARGET"/release/bundle/deb/*.deb "$TARGET"/release/bundle/appimage/*.AppImage)
shopt -u nullglob
[[ ${#artifacts[@]} -gt 0 ]] || { echo "no deb/AppImage artifacts were produced" >&2; exit 1; }

debver="$(deb_version "$version")"
for file in "${artifacts[@]}"; do
    base="$(basename "$file")"
    case "$file" in
        *.deb)
            if [[ "$debver" != "$version" ]]; then
                echo "retagging deb version: $version -> $debver"
                retag_deb "$file" "$debver"
            fi
            cp -f "$file" "$DIST_DIR/AgentBeacon_${debver}_linux.deb"
            ;;
        *.AppImage) cp -f "$file" "$DIST_DIR/AgentBeacon_${version}_linux.AppImage" ;;
        *) cp -f "$file" "$DIST_DIR/$base" ;;
    esac
done

echo "Build complete:"
ls -l "$DIST_DIR"
