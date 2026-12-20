#!/usr/bin/env bash
# One-line installer m0x (Linux / macOS)
#   curl -fsSL https://raw.githubusercontent.com/n0z0/m0x/main/install.sh | bash
#
# Mengunduh binary terbaru dari GitHub Release ke ~/.local/bin
# dan menambahkannya ke PATH bila belum ada.
set -euo pipefail

repo=n0z0/m0x

# Tag terbaru dari redirect releases/latest (tanpa api.github.com / rate limit).
loc=$(curl -sI "https://github.com/$repo/releases/latest" \
  | tr -d '\r' | sed -n 's/^[Ll]ocation: //p' | head -1)
ver=${loc##*/}
if [ -z "$ver" ]; then
  # Fallback ke API.
  ver=$(curl -fsSL "https://api.github.com/repos/$repo/releases/latest" \
    | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p')
fi
[ -n "$ver" ] || { echo 'Gagal menentukan tag release terbaru.' >&2; exit 1; }
ver=${ver#v}
arch=$(uname -m)
case $(uname -s) in
  Linux*)  os=linux ;;
  Darwin*) os=darwin ;;
  MINGW*|MSYS*|CYGWIN*) os=windows ;;
  *) os=$(uname -s | tr '[:upper:]' '[:lower:]') ;;
esac

case "$os:$arch" in
  linux:x86_64)   target=linux-x86_64;   ext=tar.gz ;;
  darwin:arm64)   target=macos-aarch64;  ext=tar.gz ;;
  windows:x86_64) target=windows-x86_64; ext=zip ;;
  *) echo "OS/arch tidak didukung: $os $arch" >&2; exit 1 ;;
esac

url="https://github.com/$repo/releases/download/v$ver/m0x-$ver-$target.$ext"
tmp=$(mktemp -d)

case "$ext" in
  tar.gz) curl -fsSL "$url" | tar xz -C "$tmp" ;;
  zip)    curl -fsSL "$url" -o "$tmp/m0x.zip"; unzip -q "$tmp/m0x.zip" -d "$tmp" ;;
esac

bindir="$HOME/.local/bin"
mkdir -p "$bindir"

# Hentikan m0x lama + hapus binary lama (di Linux menimpa binary yang
# sedang jalan bisa gagal: "Text file busy").
pkill -x m0x 2>/dev/null || true
rm -f "$bindir/m0x"

find "$tmp" -name 'm0x*' -type f -perm -u+x -exec cp {} "$bindir/m0x" \; 2>/dev/null   || find "$tmp" -name 'm0x*' -type f -exec cp {} "$bindir/m0x" \;
chmod +x "$bindir/m0x"
rm -rf "$tmp"

case ":$PATH:" in
  *":$bindir:"*) ;;
  *) echo "export PATH=\"$bindir:\$PATH\"" >> "$HOME/.bashrc" ;;
esac

echo "m0x $ver terpasang di $bindir/m0x"

# Jalankan sekarang (Ctrl+C untuk berhenti).
exec "$bindir/m0x"