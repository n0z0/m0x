# m0x

Alat kontrol **mouse & keyboard** untuk Windows/Linux/macOS, ditulis dengan Rust. Dua sisi:

1. **Tool agent** — kendalikan komputer lewat CLI: gerak kursor, klik, ketik, tekan tombol, scroll, buka aplikasi, dan lihat layar (`shot`). Cocok untuk agent yang perlu menjalankan aksi sinkron lalu membaca hasilnya.
2. **Penjaga sesi (jiggler)** — jalan di latar menjaga mouse/keyboard tetap "hidup" supaya halaman web dan sesi browser (Colab, Kaggle, dsb.) tidak terputus karena idle.

## Cara kerja (mode penjaga sesi)

- Tiap **4–12 detik** (jeda acak), mouse digeser **kecil-kecil 15–90 px** — tetap di area browser.
- Pergerakan mengikuti **kurva Bézier dengan easing ease-in-out** (lambat di awal/akhir, cepat di tengah, banyak langkah kecil) — lintasan halus seperti gerakan tangan.
- Sesekali melakukan gerakan "geser lalu balik" kecil.
- Dengan peluang **1 dari 4**, melakukan **scroll** ke bawah 2–7 wheel dengan jarak & jeda acak, kadang diselingi balik 1–2 wheel ke atas.

Semua nilai interval, jarak, dan peluang dibuat **acak** agar pola tidak pernah persis sama. Mode ini murni untuk menjaga sesi tetap hidup — kontrol penuh lewat CLI ada di [Mode Agent](#mode-agent-tool) di bawah.

Jiggler juga memakai **jangkar**: posisi kursor saat mulai direkam, dan kalau
kursor menyimpang jauh (> 250 px) ia ditarik kembali — jadi klik-klik acak
tetap jatuh di area kerja (mis. browser Colab), bukan melayang ke taskbar.

## Cara install

### One-line installer (disarankan)

**Windows** (PowerShell) — mengunduh binary terbaru dari GitHub Release,
memasangnya ke `%LOCALAPPDATA%\Programs\m0x` dan menambahkannya ke PATH user,
lalu `m0x` bisa langsung dipanggil dari Win+R atau PowerShell:

```powershell
irm https://raw.githubusercontent.com/n0z0/m0x/main/install.ps1 | iex
```

Installer langsung memasang dan **menjalankan** `m0x` (keluar lewat ikon tray). Install ulang = m0x lama dihentikan dulu lalu binernya diganti bersih. Setelahnya, `m0x` juga bisa dipanggil kapan saja dari Win+R.

> Buka ulang PowerShell/Win+R setelah install agar PATH user terbaca.

**Linux / macOS** — dipasang ke `~/.local/bin`:

```bash
curl -fsSL https://raw.githubusercontent.com/n0z0/m0x/main/install.sh | bash
```

Installer langsung memasang dan **menjalankan** `m0x` (berhenti dengan `Ctrl+C`). Install ulang = m0x lama dihentikan (`pkill`) lalu binernya diganti bersih. Setelahnya, `m0x` bisa dipanggil kapan saja.

> Linux/macOS: pastikan `~/.local/bin` ada di PATH (installer menambahkannya ke `~/.bashrc`).

### Download manual

Unduh artifact dari [halaman Release](https://github.com/n0z0/m0x/releases/latest):

| OS               | Artifact                        | Checksum |
| ---------------- | ------------------------------- | -------- |
| Windows x86_64   | `m0x-<ver>-windows-x86_64.zip`  | `.zip.sha256` |
| Linux x86_64     | `m0x-<ver>-linux-x86_64.tar.gz` | `.tar.gz.sha256` |
| macOS ARM64      | `m0x-<ver>-macos-aarch64.tar.gz`| `.tar.gz.sha256` |

Setiap artifact disertai file `.sha256` di release yang sama (berisi
`<hash>  <nama-file>`), jadi agent bisa memverifikasi unduhan sendiri.

Ekstrak lalu jalankan `m0x.exe` (Windows) atau `./m0x` (Linux/macOS).

### Dari source

```bash
# Build (release)
cargo build --release

# Jalankan
./target/release/m0x   # Linux/macOS
target\release\m0x.exe   # Windows
```

### Cara mematikan

- **Windows**: klik kiri/kanan **ikon tray** di taskbar → menu *Jeda / Lanjutkan*, *Auto click* (centang = klik kiri aktif), *Auto key* (centang = tekan tombol acak), atau *Keluar*.
- **Linux/macOS**: `Ctrl+C` di terminal.

## Kustomisasi

Semua parameter bisa disetel lewat argumen CLI (tanpa rebuild), misal dari shortcut tray/Win+R:

| Argumen            | Default | Arti                                        |
| ------------------ | ------- | ------------------------------------------- |
| `--interval-min`   | 4000 ms | Jeda minimum antar gerakan                  |
| `--interval-max`   | 12000 ms| Jeda maksimum antar gerakan                 |
| `--dist-min`       | 15 px   | Jarak geser minimum                         |
| `--dist-max`       | 90 px   | Jarak geser maksimum                        |
| `--scroll-chance`  | 5       | Peluang scroll (1 dari N iterasi; 0 = mati) |
| `--clicks`         | 0       | Peluang klik kiri (1 dari N; 0 = mati)      |
| `--duration`       | 0       | Berhenti setelah N jam (0 = selamanya)      |
| `--keys`           | (default pool) | Tombol/combo untuk *Auto key*, pisah koma — mis. `a,ctrl+s,f5` |
| `--mouse`          | `l`       | Tombol mouse untuk klik: `l`, `r`, `m` dipisah koma — mis. `--mouse "l,r"` |
| `--points`         | (relatif) | Koordinat absolut tujuan: `"x,y;x,y"` — m0x bergerak ke titik acak lalu klik/scroll di sana |
| `--bend`           | 0.4       | Kelengkungan kurva gerakan (0 = lurus, makin besar makin bengkok) |
| `--speed`          | 0.9       | Kepadatan langkah: langkah per piksel (besar = lebih banyak langkah / lebih detail & lambat) |
| `--step-delay`     | 15 ms     | Jeda dasar antar langkah mouse (besar = gerakan lebih lambat) |

Contoh:

```sh
m0x --interval-min 8000 --interval-max 25000 --clicks 8
m0x --keys "ctrl+s,a,space,f5"   # tombol yang dipakai Auto key (combo dengan +)
m0x --mouse "l,r"                # klik acak kiri/kanan (tambah m untuk tengah)
m0x --points "960,540;400,300"   # gerak & klik/scroll di titik-titik itu
m0x --bend 0.8 --speed 1.5 --step-delay 30   # gaya gerakan: bengkok, detail, lambat
```

Tombol yang didukung: huruf a–z, angka 0–9, F1–F24, `ctrl`, `alt`, `shift`, `tab`, `enter`, `esc`, `space`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, panah, dan karakter Unicode. Combo seperti `ctrl+s` = tekan bersama lalu lepas.

Contoh untuk Google Colab/Kaggle: biarkan `--clicks` kecil (mis. 8) supaya sesekali ada klik —
kedua layanan menghitung event input.

## Mode Agent (tool)

Mode utama m0x untuk agent: jalankan aksi lewat `--run` (aksi dipisah `;`),
m0x menjalankannya lalu keluar — sinkron, hasilnya bisa dibaca dari stdout.
Bantuan singkat tersedia lewat `m0x --help` atau aksi `help` di dalam `--run`.

| Aksi | Arti |
| --- | --- |
| `move x,y` / `goto x,y` | Gerak mouse (kurva) ke koordinat absolut |
| `click` / `click l\|r\|m` | Klik kiri (default) / kanan / tengah |
| `type teks` | Ketik teks |
| `key ctrl+s` | Tekan tombol/combo |
| `scroll N` | Scroll N langkah (negatif = naik) |
| `sleep ms` | Jeda N milidetik |
| `open url/aplikasi` | Buka lewat browser/shell |
| `shot [file.webp] [max_width]` | Potret layar WebP (ringan, default nama ber-timestamp) — `max_width` opsional untuk downscale agar hemat token |
| `pos` | Cetak posisi kursor `cursor: x,y` |
| `jiggle [detik]` | Jalankan penjaga sesi (jiggler) — pola acak pakai parameter CLI (`--interval-*`, `--clicks`, dst.); tanpa argumen jalan terus sampai dihentikan |
| `help` | Cetak bantuan singkat (sama dengan `m0x --help`) |

Contoh — buka Google Colab dan jaga sesinya tetap hidup:

```sh
m0x --run "open https://colab.research.google.com; sleep 3000; scroll 2; click"
```

Setelah itu biarkan penjaga sesi jalan supaya sesi browser Colab/Kaggle tidak
putus. Jiggler bisa diminta langsung dari skrip agent (tanpa tray/mode kedua):

```sh
m0x --run "open https://colab.research.google.com; jiggle 600"  # 10 menit
m0x --clicks 4 --run "jiggle"   # pola penuh dari parameter CLI, sampai dihentikan
```

Loop "melihat lalu klik": agent memanggil `m0x --run "shot lihat.webp"`,
membaca gambar hasil potret, menentukan koordinat, lalu mengkliknya:

```sh
m0x --run "shot lihat.webp"          # agent membaca lihat.webp, pilih koordinat
m0x --run "move 683,400; click"     # klik di koordinat itu
m0x --run "pos"                     # cek posisi kursor saat ini
```

Mau gambar lebih hemat token (resolusi lebih kecil)? Tambahkan lebar maksimal:

```sh
m0x --run "shot lihat.webp 1024"     # di-downscale ke lebar 1024 px
```

## Dependencies

- [`enigo`](https://crates.io/crates/enigo) — kontrol mouse & keyboard lintas platform (Windows, Linux/X11, macOS)
- [`rand`](https://crates.io/crates/rand) — angka acak
- [`webp`](https://crates.io/crates/webp) + [`image`](https://crates.io/crates/image) — potret layar format WebP + downscale

## Build & Release

Setiap push ke `main` dengan versi baru di `Cargo.toml` otomatis:
1. membuat tag `v<versi>` (mis. `v0.1.3`), dan
2. membangun + release binary untuk **Windows (zip)**, **Linux (tar.gz)**, dan **macOS ARM64 (tar.gz)** via GitHub Actions (`.github/workflows/release.yml`).

Bisa juga memicu manual dengan push tag: `git tag v0.3.0 && git push origin v0.3.0`.

## Lisensi

GPL-3.0 — lihat [LICENSE](LICENSE).
