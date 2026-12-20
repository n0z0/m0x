---
name: cli-release
description: >
  Ship a cross-platform command-line tool safely: local test gate before push, cross-target lint/compile for Windows and
  macOS from Linux, mutation-checking new tests, CI release that tags last, checksums, one-line installers that set PATH,
  and post-release install tests from the real download URL. Use when preparing a release, writing or fixing a release
  workflow or install script, or debugging "works locally, broken for users". Kata kunci: rilis, CI, GitHub Actions,
  installer, PATH, Windows, macOS.
license: GPL-3.0
---

# Rilis CLI lintas platform

Pelajaran dari rilis rutin agent `llmy` (Rust, Linux/macOS/Windows, installer satu baris). Sebagian besar berlaku untuk bahasa lain.

## 1. Sebelum push

- **Satu gerbang uji lokal**: lint, unit, build rilis, lalu uji ujung-ke-ujung yang menjalankan binary sungguhan (pty untuk TUI, server
  tiruan untuk API). Push ke cabang rilis hanya bila semuanya lulus.
- **Lint lintas target dari Linux**, karena kode khusus OS tidak dikompilasi di mesin sendiri. Rust:
  `cargo clippy --all-targets --target x86_64-pc-windows-gnu` dan `--target aarch64-apple-darwin` (tanpa fitur yang butuh compiler C
  untuk target itu, mis. TLS berbasis ring).
- **Uji baru harus terbukti bisa gagal (mutasi)**: rusak kodenya sebentar, pastikan ujinya gagal, kembalikan. Uji yang tidak pernah gagal
  sering tidak menguji apa-apa. Mutasi juga menemukan bug: menghapus satu panggilan bisa menunjukkan jalur lain yang ikut rusak.
- **Uji yang kadang gagal berarti balapan**: jalankan sendirian, paralel, dan satu thread sampai penyebabnya ketemu.
- **Perubahan UI**: beberapa putaran, dan baca tangkapan layarnya; uji bisa lulus padahal tampilan salah.
- **Path di uji**: Windows memakai `\` dan awalan drive; normalkan sebelum membandingkan.

## 2. Workflow rilis

- **Versi dari pesan commit** (mis. `feat:` minor, `fix:` patch, penanda khusus untuk major) agar tidak ada langkah manual.
- **Build matriks** semua target, lalu satu langkah rilis yang mengunggah aset dan `SHA256SUMS`. **Tag dibuat paling akhir**, jadi build
  gagal tidak meninggalkan tag yatim.
- **Commit pemicu rilis jangan sekaligus mengubah berkas workflow**: dengan `GITHUB_TOKEN` bawaan, GitHub menolak membuat tag/ref pada
  commit yang mengubah `.github/workflows/` (HTTP 403 "Resource not accessible by integration"). Commit workflow terpisah.
- **Langkah gagal karena jaringan**: ulang job yang gagal (maks. beberapa kali) sebelum menyelidiki kode.
- **Linux**: binary glibc lama (mis. glibc 2.17 lewat `cargo-zigbuild`) untuk kebanyakan distro, plus musl statis untuk Alpine. Binary
  musl statis tidak bisa `dlopen` pustaka (PDFium, plugin): fitur itu harus memberi pesan jelas di build musl, dan diuji dengan binary
  rilis, bukan build lokal glibc.

## 3. Installer satu baris

- **Unduh dari rilis, cek checksum, ganti dengan rename atomik** (salin ke `.baru`, `chmod`, `mv -f`): aman walau versi lama sedang jalan.
- **Pilih aset menurut OS, arsitektur, dan libc** (`getconf GNU_LIBC_VERSION` / `ldd --version`), dengan cadangan musl untuk rilis lama.
- **PATH**: `curl ... | sh` tidak bisa mengubah PATH shell pemanggil. Tulis baris PATH sekali ke berkas profil shell (`~/.zshrc` untuk zsh;
  `~/.bashrc` di Linux, `~/.bash_profile` di macOS untuk bash; `~/.config/fish/conf.d/<alat>.fish`; selain itu `~/.profile`), sediakan
  saklar untuk tidak menyentuhnya, dan cetak `export PATH=...` untuk terminal yang sedang dipakai. macOS tidak punya `~/.local/bin` di PATH;
  Ubuntu/Mint menambahkannya lewat `~/.profile` hanya bila folder itu sudah ada saat login.
- **`set -eu`**: variabel yang mungkin tidak ada (`SHELL` di CI dan container) ditulis `${SHELL:-}`. Perintah yang boleh gagal ditaruh di
  daftar `||` agar tidak menghentikan skrip.
- **Pertanyaan interaktif** dibaca dari `/dev/tty` (stdin berisi skrip); tanpa terminal, pakai bawaan aman dan jangan bertanya. Di `dash`,
  redirect yang gagal pada builtin khusus (`:`) menghentikan seluruh skrip: periksa `/dev/tty` di subshell.
- **Windows (PowerShell)**: `[Environment]::SetEnvironmentVariable('Path', ..., 'User')` untuk terminal baru, plus `$env:Path += ...`
  untuk sesi yang sedang jalan. Kunci berkas Windows bersifat wajib: berkas yang terkunci tidak terbaca, dan binary yang sedang jalan
  tidak bisa ditimpa (ganti nama dulu, lalu tulis yang baru).
- **Uji installer** dengan alat tiruan di PATH terbatas (sudo, apt-get, curl palsu), tanpa jaringan dan tanpa root.

## 4. Sesudah rilis

- **Uji pemasangan dari URL unduhan sungguhan** di Linux (x86_64 dan arm64), macOS, dan Windows (PowerShell 5 dan 7), lalu jalankan
  `--version` dan satu fitur yang memuat pustaka dinamis.
- **Shell baru tanpa PATH yang diwariskan** (`env -i HOME=$HOME PATH=/usr/bin:/bin zsh -i -c 'command -v alat'`) membuktikan installer
  benar-benar mengatur PATH.
- **Pembaruan dari dalam alat**: tawarkan, jangan pasang diam-diam; cek checksum, jalankan binary baru `--version` sebelum mengganti,
  simpan versi lama untuk rollback.
- **Laporan pengguna** ("command not found", tempel terkirim per baris di Windows, galat 400 dari server tertentu) diubah jadi uji yang
  mereproduksinya dulu, baru diperbaiki.
