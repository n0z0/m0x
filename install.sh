#!/usr/bin/env bash
# One-line installer m0x (Linux / macOS)
#   curl -fsSL https://raw.githubusercontent.com/n0z0/m0x/main/install.sh | bash
#
# Mengunduh binary terbaru dari GitHub Release ke ~/.local/bin
# dan menambahkannya ke PATH bila belum ada.
set -euo pipefail

repo=n0z0/m0x
api=$(curl -fsSL "https://api.github.com/repos/$repo/releases/latest")
ver=$(printf '%s' "$api" | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p')
os=$(uname -s | tr '[:upper:]' '[:lower:]')
arch=$(uname -m)

case "$os:$arch" in
  linux:x86_64)  target=linux-x86_64 ;;
  darwin:arm64)  target=macos-aarch64 ;;
  *) echo "OS/arch tidak didukung: $os $arch" >&2; exit 1 ;;
esac

url="https://github.com/$repo/releases/download/$ver/m0x-${ver#v}-$target.tar.gz"
tmp=$(mktemp -d)
curl -fsSL "$url" | tar xz -C "$tmp"

bindir="$HOME/.local/bin"
mkdir -p "$bindir"
find "$tmp" -name m0x -type f -exec cp {} "$bindir/m0x" \;
chmod +x "$bindir/m0x"
rm -rf "$tmp"

case ":$PATH:" in
  *":$bindir:"*) ;;
  *) echo "export PATH=\"$bindir:\$PATH\"" >> "$HOME/.bashrc" ;;
esac

echo "m0x $ver terpasang di $bindir/m0x"
echo "Jalankan: m0x   (Ctrl+C untuk berhenti)"