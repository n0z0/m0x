// Tanpa jendela console (cmd) saat dijalankan di Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

use enigo::{Axis, Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse, Settings};
use rand::Rng;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

/// Flag jeda/lanjut, dikendalikan dari ikon tray.
static PAUSED: AtomicBool = AtomicBool::new(false);

/// Flag auto-click: item menu tray "Auto click" (centang = klik kiri aktif).
static AUTO_CLICK: AtomicBool = AtomicBool::new(false);

/// Peluang klik efektif saat runtime — sinkron dengan flag AUTO_CLICK,
/// dihitung ulang tiap kali item menu di-klik.
static CLICK_CHANCE: AtomicU32 = AtomicU32::new(0);

/// Nilai `--clicks` dari CLI: peluang default saat auto-click diaktifkan
/// lewat menu tray.
static CLI_CLICKS: AtomicU32 = AtomicU32::new(0);

/// Flag auto-key: item menu tray "Auto key" (centang = tekan tombol acak aktif).
static AUTO_KEY: AtomicBool = AtomicBool::new(false);

/// Combo aktif: setiap nama = list tombol yang ditekan berurutan.
static KEY_POOL: OnceLock<Vec<Vec<Key>>> = OnceLock::new();

/// Tombol mouse yang dipakai saat auto-click (mis. Left+Right) —
/// diset dari `--mouse` atau default hanya kiri.
static MOUSE_POOL: OnceLock<Vec<Button>> = OnceLock::new();

/// Titik koordinat absolut (x, y) tujuan — diset dari `--points`;
/// kalau kosong, m0x bergerak relatif seperti sebelumnya.
static POINTS: OnceLock<Vec<(i32, i32)>> = OnceLock::new();

/// Gaya gerakan (bend, density, step_delay) — diset dari CLI saat startup.
static GAYA: OnceLock<(f32, f32, u64)> = OnceLock::new();


/// Konfigurasi runtime — bisa diubah lewat argumen CLI tanpa rebuild.
#[derive(Clone)]
struct Config {
    /// Jarak geser minimum (piksel).
    dist_min: f32,
    /// Jarak geser maksimum (piksel).
    dist_max: f32,
    /// Jeda minimum antar gerakan (ms).
    interval_min: u64,
    /// Jeda maksimum antar gerakan (ms).
    interval_max: u64,
    /// Peluang scroll di tiap iterasi (1 dari N; 0 = tanpa scroll).
    scroll_chance: u32,
    /// Peluang klik kiri (1 dari N; 0 = tanpa klik).
    click_chance: u32,
    /// Berhenti setelah N jam (0 = selamanya).
    duration_hours: u64,
    /// Nama tombol/combo untuk auto-key (kosong = pool default).
    keys: Vec<String>,
    /// Tombol mouse untuk klik (l/r/m; kosong = hanya kiri).
    mouse: Vec<Button>,
    /// Titik koordinat absolut tujuan klik/scroll (kosong = relatif).
    points: Vec<(i32, i32)>,
    /// Kelengkungan kurva gerakan (0 = lurus; default 0.4).
    bend: f32,
    /// Kepadatan langkah: langkah per piksel (default 0.9; besar = lambat detail).
    speed: f32,
    /// Jeda dasar antar langkah dalam ms (default 15; besar = lambat).
    step_delay: u64,
}

/// Kurva Bézier kubik: titik pada kurva untuk t di 0..=1.
fn bezier(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let u = 1.0 - t;
    u.powi(3) * p0
        + 3.0 * u * u * t * p1
        + 3.0 * u * t * t * p2
        + t.powi(3) * p3
}

/// Gerakkan mouse relatif mengikuti kurva Bézier (lambat & mulus),
/// dengan easing ease-in-out — meniru lintasan tangan manusia.
/// `dx, dy` adalah simpul akhir; lintasan dibengkokkan lewat dua titik
/// kontrol acak sehingga tidak bergerak lurus kaku.
fn move_curve(enigo: &mut Enigo, dx: f32, dy: f32) {
    let mut rng = rand::thread_rng();

    // Titik kontrol acak di sekitar garis lurus tujuan → kurva natural.
    let (bend, density, step_delay) = *GAYA.get().unwrap_or(&(0.4, 0.9, 15));
    let c1x = rng.gen_range(-bend..bend) * dx + rng.gen_range(-0.1..0.1) * dx;
    let c1y = rng.gen_range(-bend..bend) * dy + rng.gen_range(-0.1..0.1) * dy;
    let c2x = dx + rng.gen_range(-bend..bend) * dx;
    let c2y = dy + rng.gen_range(-bend..bend) * dy;

    // Makin jauh = makin banyak langkah (kecepatan tetap, waktu lebih lama).
    let dist = (dx * dx + dy * dy).sqrt();
    let steps = ((dist * density) as usize).clamp(4, 300);

    let mut lx = 0i32;
    let mut ly = 0i32;
    for i in 1..=steps {
        // Ease-in-out: lambat di awal & akhir, cepat di tengah.
        let raw = i as f32 / steps as f32;
        let t = if raw < 0.5 {
            4.0 * raw * raw * raw
        } else {
            let r = 1.0 - raw;
            1.0 - 4.0 * r * r * r
        };
        let x = bezier(0.0, c1x, c2x, dx, t).round() as i32;
        let y = bezier(0.0, c1y, c2y, dy, t).round() as i32;
        let _ = enigo.move_mouse(x - lx, y - ly, Coordinate::Rel);
        lx = x;
        ly = y;

        // Jeda antar langkah dengan sedikit jitter (dasar dari --step-delay).
        let base = step_delay + rng.gen_range(0..25);
        thread::sleep(Duration::from_millis(base));
    }
}

/// Petakan satu nama tombol ke enigo::Key. Didukung: huruf (a..z),
/// angka (0..9, NumRow), F1..F24, nama-nama umum (ctrl, alt, shift,
/// tab, enter, esc, space, panah, home, end, pageup/down, delete, dll).
fn parse_key(name: &str) -> Option<Key> {
    // Huruf & angka: Key::A..Z / Key::Num0..9 hanya ada di Windows;
    // di OS lain pakai Key::Unicode yang dipetakan lewat layout keyboard.
    #[cfg(not(windows))]
    {
        let lower = name.to_lowercase();
        match special_key(&lower) {
            Some(k) => Some(k),
            None if lower.len() == 1 => {
                let c = lower.chars().next().unwrap();
                if c.is_ascii_alphanumeric() {
                    Some(Key::Unicode(c))
                } else {
                    None
                }
            }
            None => {
                let mut chars = lower.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) if c.is_ascii_alphanumeric() => Some(Key::Unicode(c)),
                    _ => None,
                }
            }
        }
    }
    #[cfg(windows)]
    {
        parse_key_windows(name)
    }
}

#[cfg(windows)]
fn parse_key_windows(name: &str) -> Option<Key> {
    match name.to_lowercase().as_str() {
        "a" => Some(Key::A), "b" => Some(Key::B), "c" => Some(Key::C),
        "d" => Some(Key::D), "e" => Some(Key::E), "f" => Some(Key::F),
        "g" => Some(Key::G), "h" => Some(Key::H), "i" => Some(Key::I),
        "j" => Some(Key::J), "k" => Some(Key::K), "l" => Some(Key::L),
        "m" => Some(Key::M), "n" => Some(Key::N), "o" => Some(Key::O),
        "p" => Some(Key::P), "q" => Some(Key::Q), "r" => Some(Key::R),
        "s" => Some(Key::S), "t" => Some(Key::T), "u" => Some(Key::U),
        "v" => Some(Key::V), "w" => Some(Key::W), "x" => Some(Key::X),
        "y" => Some(Key::Y), "z" => Some(Key::Z),
        "0" => Some(Key::Num0), "1" => Some(Key::Num1), "2" => Some(Key::Num2),
        "3" => Some(Key::Num3), "4" => Some(Key::Num4), "5" => Some(Key::Num5),
        "6" => Some(Key::Num6), "7" => Some(Key::Num7), "8" => Some(Key::Num8),
        "9" => Some(Key::Num9),
        _ => {
            let lower = name.to_lowercase();
            special_key(&lower).or_else(|| {
                let mut chars = lower.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) if c.is_alphanumeric() => {
                        Some(Key::Unicode(c.to_ascii_lowercase()))
                    }
                    _ => None,
                }
            })
        }
    }
}

/// Tombol non-alfanumerik yang didukung di semua OS (huruf/angka/F dipisah).
#[cfg(not(windows))]
fn special_key(name: &str) -> Option<Key> {
    match name {
        "ctrl" | "control" => Some(Key::Control),
        "alt" => Some(Key::Alt),
        "shift" => Some(Key::Shift),
        "tab" => Some(Key::Tab),
        "enter" | "return" => Some(Key::Return),
        "esc" | "escape" => Some(Key::Escape),
        "space" => Some(Key::Space),
        "backspace" => Some(Key::Backspace),
        "delete" | "del" => Some(Key::Delete),
        #[cfg(not(target_os = "macos"))]
        "insert" | "ins" => Some(Key::Insert),
        "home" => Some(Key::Home),
        "end" => Some(Key::End),
        "pageup" | "pgup" => Some(Key::PageUp),
        "pagedown" | "pgdn" => Some(Key::PageDown),
        "up" | "uparrow" => Some(Key::UpArrow),
        "down" | "downarrow" => Some(Key::DownArrow),
        "left" | "leftarrow" => Some(Key::LeftArrow),
        "right" | "rightarrow" => Some(Key::RightArrow),
        _ => f_key(name),
    }
}

/// Tombol non-alfanumerik untuk Windows (selain F1..F24).
#[cfg(windows)]
fn special_key(name: &str) -> Option<Key> {
    match name {
        "ctrl" | "control" => Some(Key::Control),
        "alt" => Some(Key::Alt),
        "shift" => Some(Key::Shift),
        "tab" => Some(Key::Tab),
        "enter" | "return" => Some(Key::Return),
        "esc" | "escape" => Some(Key::Escape),
        "space" => Some(Key::Space),
        "backspace" => Some(Key::Backspace),
        "delete" | "del" => Some(Key::Delete),
        "insert" | "ins" => Some(Key::Insert),
        "home" => Some(Key::Home),
        "end" => Some(Key::End),
        "pageup" | "pgup" => Some(Key::PageUp),
        "pagedown" | "pgdn" => Some(Key::PageDown),
        "up" | "uparrow" => Some(Key::UpArrow),
        "down" | "downarrow" => Some(Key::DownArrow),
        "left" | "leftarrow" => Some(Key::LeftArrow),
        "right" | "rightarrow" => Some(Key::RightArrow),
        _ => f_key(name),
    }
}

/// F1..F24 di semua OS.
fn f_key(name: &str) -> Option<Key> {
    let n = name.strip_prefix('f').and_then(|n| n.parse::<u8>().ok())?;
    Some(match n {
        1 => Key::F1, 2 => Key::F2, 3 => Key::F3,
        4 => Key::F4, 5 => Key::F5, 6 => Key::F6,
        7 => Key::F7, 8 => Key::F8, 9 => Key::F9,
        10 => Key::F10, 11 => Key::F11,
        12 => Key::F12, 13 => Key::F13,
        14 => Key::F14, 15 => Key::F15,
        16 => Key::F16, 17 => Key::F17,
        18 => Key::F18, 19 => Key::F19,
        20 => Key::F20,
        // F21..F24 hanya ada di Windows & Linux (tidak di macOS).
        #[cfg(not(target_os = "macos"))]
        21 => Key::F21,
        #[cfg(not(target_os = "macos"))]
        22 => Key::F22,
        #[cfg(not(target_os = "macos"))]
        23 => Key::F23,
        #[cfg(not(target_os = "macos"))]
        24 => Key::F24,
        _ => return None,
    })
}

/// Parse satu entri pool: "ctrl+s" atau "ctrl+shift+s" → list Key.
/// Entri gagal parse dilewati (dengan warning).
fn parse_combo(spec: &str) -> Option<Vec<Key>> {
    let mut keys = Vec::new();
    for part in spec.split('+') {
        keys.push(parse_key(part.trim())?);
    }
    Some(keys)
}

/// Pool default kalau `--keys` tidak dipakai: tombol-tombol aman yang
/// sering muncul di halaman web (Colab/Kaggle) — tidak merusak input.
fn default_key_pool() -> Vec<Vec<Key>> {
    ["a", "b", "e", "f", "j", "k", "space", "pageup", "pagedown", "home", "end"]
        .iter()
        .filter_map(|s| parse_combo(s))
        .collect()
}

/// Setel status auto-key (dipanggil dari tray & startup).
#[cfg(windows)]
fn set_auto_key(on: bool) {
    AUTO_KEY.store(on, Ordering::SeqCst);
}

/// Tekan satu combo tombol acak (press → release, release dibalik).
fn press_random_combo(enigo: &mut Enigo) {
    let pool = KEY_POOL.get().expect("KEY_POOL diset sebelum dipakai");
    let mut rng = rand::thread_rng();
    let combo = &pool[rng.gen_range(0..pool.len())];
    for &k in combo.iter() {
        let _ = enigo.key(k, Direction::Press);
    }
    thread::sleep(Duration::from_millis(rng.gen_range(60..180)));
    for &k in combo.iter().rev() {
        let _ = enigo.key(k, Direction::Release);
    }
}

/// Loop utama: jiggler + scroll + klik acak, bisa dijeda dari tray.
///
/// Polanya meniru manusia (penting untuk Colab/Kaggle yang mendeteksi
/// aktivitas browser): ada "burst" — beberapa gerakan cepat beruntun di
/// area kecil — lalu jeda panjang. Tidak pernah ritme yang sama dua kali,
/// dan interval antar burst diacak lebar agar tidak tertebak.
fn jiggle_with(cfg: Config, limit: Option<Duration>) {
    let mut rng = rand::thread_rng();
    let mut enigo = Enigo::new(&Settings::default()).expect("gagal membuat Enigo");
    let started = Instant::now();

    // Jangkar: posisi kursor saat jiggle mulai. Semua gerakan jiggler
    // relatif, jadi tanpa jangkar kursor akan melayang (mis. sampai ke
    // taskbar) dan klik-klik nyasar jatuh di luar area yang diinginkan.
    let anchor = enigo.location().ok();

    loop {
        // Kalau kursor menyimpang jauh dari jangkar (> 250 px), tarik kembali.
        if let Some((ax, ay)) = anchor {
            let (cx, cy) = enigo.location().unwrap_or((ax, ay));
            if (cx - ax).abs() + (cy - ay).abs() > 250 {
                move_curve(&mut enigo, (ax - cx) as f32, (ay - cy) as f32);
                thread::sleep(Duration::from_millis(rng.gen_range(150..400)));
            }
        }
        if limit.map(|l| started.elapsed() >= l).unwrap_or(false)
            || (cfg.duration_hours > 0
                && started.elapsed() >= Duration::from_secs(cfg.duration_hours * 3600))
        {
            return;
        }
        if PAUSED.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(250));
            continue;
        }

        let long_pause = rng.gen_ratio(1, 6); // 1 dari 6: jeda panjang
        let wait = if long_pause {
            cfg.interval_max + rng.gen_range(5_000..20_000)
        } else {
            rng.gen_range(cfg.interval_min..=cfg.interval_max)
        };
        thread::sleep(Duration::from_millis(wait));

        // Mode titik absolut: bergerak ke titik acak dari --points,
        // lalu klik/scroll di sana.
        if !POINTS.get().map(|v| v.is_empty()).unwrap_or(true) {
            let pts = POINTS.get().unwrap();
            let &(px, py) = &pts[rng.gen_range(0..pts.len())];
            // Jitter kecil di sekitar titik supaya tidak persis diam.
            let jx = rng.gen_range(-(cfg.dist_min * 0.3) as i32..=(cfg.dist_min * 0.3) as i32);
            let jy = rng.gen_range(-(cfg.dist_min * 0.3) as i32..=(cfg.dist_min * 0.3) as i32);

            let (cx, cy) = enigo.location().unwrap_or((0, 0));
            let (dx, dy) = ((px + jx - cx) as f32, (py + jy - cy) as f32);
            if dx.abs() > 1.0 || dy.abs() > 1.0 {
                move_curve(&mut enigo, dx, dy);
            }

            thread::sleep(Duration::from_millis(rng.gen_range(100..400)));
            if CLICK_CHANCE.load(Ordering::SeqCst) > 0
                && rng.gen_ratio(1, CLICK_CHANCE.load(Ordering::SeqCst).max(2))
            {
                click_random(&mut enigo);
                thread::sleep(Duration::from_millis(rng.gen_range(80..200)));
            }
            if AUTO_KEY.load(Ordering::SeqCst) {
                press_random_combo(&mut enigo);
            }
            // Scroll di titik yang sama.
            if cfg.scroll_chance > 0 && rng.gen_ratio(1, cfg.scroll_chance.max(2)) {
                let clicks = rng.gen_range(1..5);
                for _ in 0..clicks {
                    let wheel = rng.gen_range(1..3);
                    let _ = enigo.scroll(wheel, Axis::Vertical);
                    thread::sleep(Duration::from_millis(rng.gen_range(120..350)));
                }
            }
            continue;
        }

        if rng.gen_ratio(1, 4) {
            // Burst: 3–6 gerakan kecil beruntun, cepat, di area kecil —
            // seperti orang menggerakkan mouse sambil "memilih-milih".
            let bursts = rng.gen_range(3..7);
            for _ in 0..bursts {
                let shift_x = rng.gen_range(cfg.dist_min * 0.4..=cfg.dist_max * 0.7)
                    * if rng.gen::<bool>() { 1.0 } else { -1.0 };
                let shift_y = rng.gen_range(cfg.dist_min * 0.4..=cfg.dist_max * 0.7)
                    * if rng.gen::<bool>() { 1.0 } else { -1.0 };
                move_curve(&mut enigo, shift_x, shift_y);
                thread::sleep(Duration::from_millis(rng.gen_range(60..250)));
                if CLICK_CHANCE.load(Ordering::SeqCst) > 0
                    && rng.gen_ratio(1, CLICK_CHANCE.load(Ordering::SeqCst).max(2))
                {
                    click_random(&mut enigo);
                    thread::sleep(Duration::from_millis(rng.gen_range(80..200)));
                }
            }
        } else {
            // Satu gelombang gerakan lambat mengikuti kurva.
            let shift_x =
                rng.gen_range(cfg.dist_min..=cfg.dist_max)
                    * if rng.gen::<bool>() { 1.0 } else { -1.0 };
            let shift_y =
                rng.gen_range(cfg.dist_min..=cfg.dist_max) * if rng.gen::<bool>() { 1.0 } else { -1.0 };
            move_curve(&mut enigo, shift_x, shift_y);

            if CLICK_CHANCE.load(Ordering::SeqCst) > 0
                && rng.gen_ratio(1, CLICK_CHANCE.load(Ordering::SeqCst).max(2))
            {
                thread::sleep(Duration::from_millis(rng.gen_range(100..400)));
                click_random(&mut enigo);
            }

            // Tekan tombol acak kalau auto-key aktif.
            if AUTO_KEY.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(rng.gen_range(100..500)));
                press_random_combo(&mut enigo);
            }

            // Sesekali: balik sedikit ke posisi semula, seperti refleks manusia.
            if rng.gen_ratio(1, 3) {
                thread::sleep(Duration::from_millis(rng.gen_range(100..300)));
                move_curve(&mut enigo, -shift_x * 0.6, -shift_y * 0.6);
            }
        }

        // Scroll ke bawah (kadang balik ke atas) — halaman Colab/Kaggle
        // terus dapat event input.
        if cfg.scroll_chance > 0 && rng.gen_ratio(1, cfg.scroll_chance.max(2)) {
            let clicks = rng.gen_range(1..5);
            for _ in 0..clicks {
                let wheel = rng.gen_range(1..3);
                let _ = enigo.scroll(wheel, Axis::Vertical);
                thread::sleep(Duration::from_millis(rng.gen_range(120..350)));
            }
            if rng.gen_ratio(1, 2) {
                thread::sleep(Duration::from_millis(rng.gen_range(400..1200)));
                let back = rng.gen_range(1..=2);
                for _ in 0..back {
                    let _ = enigo.scroll(-1, Axis::Vertical);
                    thread::sleep(Duration::from_millis(rng.gen_range(100..250)));
                }
            }
        }
    }
}

/// Satu aksi dalam skrip `--run` (dipanggil agent / tool).
#[derive(Debug)]
enum Action {
    /// Gerak relatif ke koordinat absolut.
    Move(i32, i32),
    /// Klik tombol (l/r/m; default kiri).
    Click(Button),
    /// Ketik teks.
    Type(String),
    /// Tekan combo tombol, mis. "ctrl+s".
    Key(String),
    /// Scroll vertikal若干 langkah (positif = turun).
    Scroll(i32),
    /// Jeda N ms.
    Sleep(u64),
    /// Buka aplikasi/URL lewat shell.
    Open(String),
    /// Potret layar ke WebP (agar agent bisa "melihat" desktop),
    /// opsional diperkecil ke `max_width` piksel agar hemat token.
    Shot(Option<String>, Option<u32>),
    /// Cetak posisi kursor saat ini ke stdout.
    Pos,
    /// Cetak bantuan singkat.
    Help,
    /// Jalankan penjaga sesi (jiggler) — opsional berhenti setelah N detik.
    Jiggle(Option<u64>),
}

/// Parse satu baris aksi: "move 960,540", "click r", "type hello",
/// "key ctrl+s", "scroll 3", "sleep 500", "open colab.research.google.com".
fn parse_action(line: &str) -> Option<Action> {
    let mut it = line.splitn(2, char::is_whitespace);
    let cmd: &str = it.next()?.trim();
    let rest: &str = it.next().unwrap_or("").trim();
    match cmd.to_lowercase().as_str() {
        "move" | "goto" => {
            let mut xy = rest.split(',');
            let x: i32 = xy.next()?.trim().parse().ok()?;
            let y: i32 = xy.next()?.trim().parse().ok()?;
            Some(Action::Move(x, y))
        }
        "click" => {
            let btn = match rest.to_lowercase().as_str() {
                "" | "l" | "left" => Button::Left,
                "r" | "right" => Button::Right,
                "m" | "middle" => Button::Middle,
                _ => return None,
            };
            Some(Action::Click(btn))
        }
        "type" if !rest.is_empty() => Some(Action::Type(rest.to_string())),
        "key" if !rest.is_empty() => Some(Action::Key(rest.to_string())),
        "scroll" => Some(Action::Scroll(rest.parse().ok()?)),
        "sleep" | "wait" => Some(Action::Sleep(rest.parse().ok()?)),
        "open" if !rest.is_empty() => Some(Action::Open(rest.to_string())),
        "shot" | "screenshot" => {
            let mut tok = rest.split_whitespace();
            let path = tok.next().filter(|s| !s.is_empty()).map(str::to_string);
            let max_width = tok.next().and_then(|s| s.parse().ok());
            Some(Action::Shot(path, max_width))
        }
        "pos" | "where" => Some(Action::Pos),
        "help" | "?" => Some(Action::Help),
        "jiggle" => Some(Action::Jiggle(
            rest.parse::<u64>().ok(),
        )),
        _ => None,
    }
}

/// Jalankan skrip `--run` (dipisah `;`) lalu keluar. Dipakai agent
/// sebagai tool: gerak klik ketik buka aplikasi, sinkron sampai selesai.
fn run_script(cfg: &Config, script: &str) {
    setup_gaya(cfg);
    let mut enigo = Enigo::new(&Settings::default()).expect("gagal membuat Enigo");
    let mut rng = rand::thread_rng();
    for line in script.split(';') {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let action = match parse_action(line) {
            Some(a) => a,
            None => {
                eprintln!("m0x: aksi tidak dikenal: '{line}'");
                continue;
            }
        };
        match action {
            Action::Move(x, y) => {
                let (cx, cy) = enigo.location().unwrap_or((0, 0));
                move_curve(&mut enigo, (x - cx) as f32, (y - cy) as f32);
                thread::sleep(Duration::from_millis(rng.gen_range(100..300)));
            }
            Action::Click(btn) => {
                let _ = enigo.button(btn, Direction::Click);
                thread::sleep(Duration::from_millis(rng.gen_range(80..200)));
            }
            Action::Type(text) => {
                let _ = enigo.text(&text);
            }
            Action::Key(combo) => match parse_combo(&combo) {
                Some(keys) => {
                    for &k in keys.iter() {
                        let _ = enigo.key(k, Direction::Press);
                    }
                    thread::sleep(Duration::from_millis(rng.gen_range(60..150)));
                    for &k in keys.iter().rev() {
                        let _ = enigo.key(k, Direction::Release);
                    }
                }
                None => eprintln!("m0x: combo tidak dikenal: '{combo}'"),
            },
            Action::Scroll(n) => {
                let _ = enigo.scroll(n, Axis::Vertical);
                thread::sleep(Duration::from_millis(rng.gen_range(120..300)));
            }
            Action::Sleep(ms) => thread::sleep(Duration::from_millis(ms)),
            Action::Pos => {
                if let Ok((x, y)) = enigo.location() {
                    println!("cursor: {x},{y}");
                }
            }
            Action::Help => println!("{}", help_text()),
            Action::Jiggle(seconds) => {
                // Jiggler dikendalikan agent: jalankan sesuai parameter CLI
                // (--interval-*, --dist-*, --clicks, --scroll-chance, dst.),
                // berhenti setelah N detik kalau diminta.
                let limit = seconds.map(Duration::from_secs);
                println!("jiggle: mulai{}", match seconds {
                    Some(s) => format!(" selama {s}s"),
                    None => " (selamanya, Ctrl+C untuk berhenti)".to_string(),
                });
                let mut sub = cfg.clone();
                // Di dalam --run tidak ada tray; pakai pengaturan CLI langsung.
                sub.click_chance = cfg.click_chance;
                sub.scroll_chance = cfg.scroll_chance;
                set_auto_click(sub.click_chance > 0);
                jiggle_with(sub, limit);
                println!("jiggle: selesai");
            }
            Action::Shot(path, max_width) => {
                // Windows menulis WebP via crate webp; fallback OS cuma bisa PNG.
                #[cfg(windows)]
                let ext = "webp";
                #[cfg(not(windows))]
                let ext = "png";
                let default = format!("m0x-shot-{}.{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(0),
                    ext);
                let path = path.unwrap_or(default);
                match shot(&path, max_width) {
                    Ok(()) => println!("shot: {path}"),
                    Err(e) => eprintln!("m0x: shot gagal: {e}"),
                }
            }
            Action::Open(target) => {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    let _ = std::process::Command::new("cmd")
                        .args(["/C", "start", "", &target])
                        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
                        .status();
                }
                #[cfg(target_os = "macos")]
                {
                    let _ = std::process::Command::new("open").arg(&target).status();
                }
                #[cfg(all(unix, not(target_os = "macos")))]
                {
                    let _ = std::process::Command::new("xdg-open").arg(&target).status();
                }
                thread::sleep(Duration::from_millis(rng.gen_range(400..900)));
            }
        }
    }
}


/// Potret layar utama → file WebP (ringan, gampang dibaca model AI).
#[cfg(windows)]
fn shot(path: &str, max_width: Option<u32>) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetSystemMetrics;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SM_CXSCREEN, SM_CYSCREEN};
    use windows_sys::Win32::Graphics::Gdi::*;

    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);

        let screen = GetDC(std::ptr::null_mut());
        let memdc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(memdc, bmp);
        BitBlt(memdc, 0, 0, w, h, screen, 0, 0, SRCCOPY);

        // BITMAPINFO: 32-bit top-down, lalu ambil pikselnya.
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // negatif = top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            },
            ..std::mem::zeroed()
        };
        let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
        GetDIBits(
            memdc,
            bmp,
            0,
            h as u32,
            pixels.as_mut_ptr() as *mut _,
            &mut bmi,
            DIB_RGB_COLORS,
        );
        SelectObject(memdc, old);
        DeleteObject(bmp);
        DeleteDC(memdc);
        ReleaseDC(std::ptr::null_mut(), screen);

        // BGRA (GDI) → RGBA (webp).
        let mut rgba = Vec::with_capacity(pixels.len());
        for px in pixels.chunks_exact(4) {
            rgba.push(px[2]); // R
            rgba.push(px[1]); // G
            rgba.push(px[0]); // B
            rgba.push(255);   // A
        }
        let enc = webp::Encoder::from_rgba(&rgba, w as u32, h as u32);
        let mut lossy = enc.encode(80.0); // kualitas cukup untuk dibaca model
        // Downscale bila diminta: decode WebP, resize dengan `image`, tulis lagi.
        if let Some(max_w) = max_width.filter(|mw| *mw > 0 && (*mw as i32) < w) {
            let img = image::load_from_memory(&lossy[..])
                .map_err(|e| e.to_string())?;
            let ratio = max_w as f32 / w as f32;
            let new_h = ((h as f32) * ratio).round().max(1.0) as u32;
            let small = img.resize(max_w, new_h, image::imageops::FilterType::Lanczos3);
            let small_rgb = small.to_rgb8();
            let (sw, sh) = small_rgb.dimensions();
            let mut small_rgba: Vec<u8> = Vec::with_capacity(small_rgb.len() as usize * 4);
            for px in small_rgb.pixels() {
                small_rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            let enc2 = webp::Encoder::from_rgba(&small_rgba, sw, sh);
            lossy = enc2.encode(80.0);
        }
        std::fs::write(path, &lossy[..]).map_err(|e| e.to_string())
    }
}

/// Fallback non-Windows: salin layar via perintah OS kalau ada.
#[cfg(not(windows))]
fn shot(path: &str, _max_width: Option<u32>) -> Result<(), String> {
    // macOS: screencapture; Linux: coba grim/slurp/fallback.
    #[cfg(target_os = "macos")]
    let ok = std::process::Command::new("screencapture")
        .arg("-x").arg(path).status().map(|s| s.success()).unwrap_or(false);
    #[cfg(all(unix, not(target_os = "macos")))]
    let ok = std::process::Command::new("import")
        .arg("-window").arg("root").arg(path)
        .status().map(|s| s.success()).unwrap_or(false);
    if ok { Ok(()) } else { Err("perintah snapshot tidak tersedia".into()) }
}

/// Argumen CLI: semua nilai bisa disetel tanpa rebuild.
/// Teks bantuan — dipakai `--help` dan aksi `help` di dalam `--run`.
fn help_text() -> String {
    let mut t = String::new();
    t.push_str("m0x — alat mouse & keyboard + penjaga sesi (Windows/Linux/macOS)\n\n");
    t.push_str("PEMAKAIAN\n");
    t.push_str("  m0x                    mulai penjaga sesi (tray di Windows, Ctrl+C di Linux/macOS)\n");
    t.push_str("  m0x --run \"aksi;aksi\" jalankan skrip aksi lalu keluar (mode agent)\n\n");
    t.push_str("AKSI (dipisah `;` dalam --run):\n");
    t.push_str("  move x,y / goto x,y    gerak kursor ke koordinat (kurva Bézier)\n");
    t.push_str("  click [l|r|m]          klik kiri (default) / kanan / tengah\n");
    t.push_str("  type teks              ketik teks\n");
    t.push_str("  key ctrl+s             tekan tombol/combo (pisah dengan +)\n");
    t.push_str("  scroll N               scroll N langkah (negatif = naik)\n");
    t.push_str("  sleep ms               jeda N milidetik\n");
    t.push_str("  open url|aplikasi      buka lewat browser/shell\n");
    t.push_str("  shot [file] [max_w]    potret layar WebP; max_w = lebar maks (downscale)\n");
    t.push_str("  pos                    cetak posisi kursor `cursor: x,y`\n");
    t.push_str("  jiggle [detik]         penjaga sesi; tanpa detik = sampai dihentikan\n");
    t.push_str("  help                   cetak bantuan ini\n\n");
    t.push_str("TOMBOL: a-z, 0-9, F1-F24, ctrl, alt, shift, tab, enter, esc,\n");
    t.push_str("  space, backspace, delete, insert, home, end, pageup, pagedown,\n");
    t.push_str("  panah; combo `ctrl+s` = tekan bersama lalu lepas.\n\n");
    t.push_str("OPSI CLI (untuk jiggle / skrip, tanpa rebuild):\n");
    t.push_str("  --interval-min N       jeda min antar gerakan (ms; default 4000)\n");
    t.push_str("  --interval-max N       jeda max antar gerakan (ms; default 12000)\n");
    t.push_str("  --dist-min N           geser min px (default 15)\n");
    t.push_str("  --dist-max N           geser max px (default 90)\n");
    t.push_str("  --scroll-chance N      peluang scroll 1 dari N (0 = mati; default 5)\n");
    t.push_str("  --clicks N             peluang klik 1 dari N (0 = mati; default 0)\n");
    t.push_str("  --keys \"a,ctrl+s\"     pool tombol untuk auto-key/jiggle\n");
    t.push_str("  --mouse \"l,r\"         tombol mouse untuk klik (l/r/m)\n");
    t.push_str("  --points \"x,y;x,y\"    koordinat absolut tujuan\n");
    t.push_str("  --bend N               kelengkungan kurva (0 = lurus; default 0.4)\n");
    t.push_str("  --speed N              kepadatan langkah (default 0.9)\n");
    t.push_str("  --step-delay N         jeda antar langkah ms (default 15)\n");
    t.push_str("  --duration N           berhenti setelah N jam (0 = selamanya)\n\n");
    t.push_str("CONTOH:\n");
    t.push_str("  m0x --run \"shot lihat.webp 1024\"        lihat desktop, hemat token\n");
    t.push_str("  m0x --run \"move 960,540; click\"        gerak lalu klik\n");
    t.push_str("  m0x --run \"open colab.research.google.com; jiggle 600\"\n");
    t
}

fn parse_args(args: &[String]) -> Config {
    fn get(args: &[String], flag: &str) -> Option<String> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    }
    let f = |args: &[String], flag: &str, default: f32| -> f32 {
        get(args, flag)
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let i = |args: &[String], flag: &str, default: u64| -> u64 {
        get(args, flag)
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    // Gaya gerakan: --bend (kelengkungan), --speed (kerapatan langkah),
    // --step-delay (jeda antar langkah, ms).
    let bend = f(args, "--bend", 0.4);
    let speed = f(args, "--speed", 0.9);
    let step_delay = i(args, "--step-delay", 15);
    // --points: titik "x,y;x,y;..." — m0x bergerak ke titik acak
    // lalu klik/scroll di sana.
    let points = get(args, "--points")
        .map(|v| {
            v.split(';')
                .filter_map(|pt| {
                    let mut it = pt.split(',');
                    Some((it.next()?.trim().parse().ok()?, it.next()?.trim().parse().ok()?))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    // --mouse: daftar tombol dipisah koma, mis. --mouse "l,r".
    let mouse = get(args, "--mouse")
        .map(|v| parse_mouse(&v))
        .unwrap_or_default();
    // --keys: daftar dipisah koma, mis. --keys "a,ctrl+s,f5"
    let keys = get(args, "--keys")
        .map(|v| {
            v.split(',')
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Config {
        dist_min: f(args, "--dist-min", 15.0).max(1.0),
        dist_max: f(args, "--dist-max", 90.0).max(1.0),
        interval_min: i(args, "--interval-min", 4_000).max(100),
        interval_max: i(args, "--interval-max", 12_000).max(100),
        scroll_chance: i(args, "--scroll-chance", 5) as u32,
        click_chance: i(args, "--clicks", 0) as u32,
        duration_hours: i(args, "--duration", 0),
        keys,
        mouse,
        points,
        bend,
        speed,
        step_delay,
    }
}

/// Parse daftar tombol mouse: "l", "r", "m" (atau left/right/middle),
/// dipisah koma. Hasil dijamin tidak kosong kalau input tidak kosong.
fn parse_mouse(spec: &str) -> Vec<Button> {
    let mut buttons = Vec::new();
    for part in spec.split(',') {
        match part.trim().to_lowercase().as_str() {
            "l" | "left" => buttons.push(Button::Left),
            "r" | "right" => buttons.push(Button::Right),
            "m" | "middle" => buttons.push(Button::Middle),
            other => {
                if !other.is_empty() {
                    eprintln!("m0x: tombol mouse '{other}' tidak dikenal, dilewati");
                }
            }
        }
    }
    buttons
}

/// Klik dengan tombol acak dari MOUSE_POOL (default: kiri).
fn click_random(enigo: &mut Enigo) {
    let pool = MOUSE_POOL.get().map(|v| v.as_slice()).unwrap_or([Button::Left].as_slice());
    let btn = pool[rand::thread_rng().gen_range(0..pool.len())];
    let _ = enigo.button(btn, Direction::Click);
}

/// Setel status auto-click: `--clicks` di CLI jadi nilai awal; kalau 0,
/// item menu tray bisa mengaktifkannya (peluang default 1 dari 4).
fn set_auto_click(on: bool) {
    AUTO_CLICK.store(on, Ordering::SeqCst);
    CLICK_CHANCE.store(
        if on {
            CLI_CLICKS.load(Ordering::SeqCst).max(4)
        } else {
            0
        },
        Ordering::SeqCst,
    );
}

/// Ikon tray Windows: klik kiri/kanan membuka menu "Jeda/Lanjutkan" dan "Keluar".
#[cfg(windows)]
mod tray {
    use super::{set_auto_click, set_auto_key, AUTO_CLICK, AUTO_KEY, PAUSED};
    use std::sync::atomic::Ordering;
    use windows_sys::core::{w, PCWSTR};
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    static mut TRAY_HWND: HWND = std::ptr::null_mut();
    const WM_TRAY: u32 = WM_USER + 1;
    const ID_TOGGLE: usize = 1;
    const ID_CLICK: usize = 3;
    const ID_KEY: usize = 4;
    const ID_EXIT: usize = 2;

    fn tip_text() -> String {
        if PAUSED.load(Ordering::SeqCst) {
            "m0x - jeda (klik untuk menu)".to_string()
        } else {
            "m0x - jalan (klik untuk menu)".to_string()
        }
    }

    unsafe fn nid() -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = std::mem::zeroed();
        d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = TRAY_HWND;
        d.uID = 1;
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        d.uCallbackMessage = WM_TRAY;
        // MAKEINTRESOURCE(1): ikon pertama dari resource exe (di-embed build.rs via windres).
        d.hIcon = LoadIconW(
            GetModuleHandleW(std::ptr::null()),
            1usize as windows_sys::core::PCWSTR,
        );
        let tip = tip_text();
        for (i, c) in tip.encode_utf16().take(127).enumerate() {
            d.szTip[i] = c;
        }
        d
    }

    unsafe fn refresh_tip() {
        let mut d = nid();
        d.uFlags = NIF_TIP;
        Shell_NotifyIconW(NIM_MODIFY, &d);
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_TRAY => {
                if lp as u32 == WM_RBUTTONUP || lp as u32 == WM_LBUTTONUP {
                    let menu = CreatePopupMenu();
                    let label = if PAUSED.load(Ordering::SeqCst) {
                        w!("Lanjutkan")
                    } else {
                        w!("Jeda")
                    };
                    AppendMenuW(menu, MF_STRING, ID_TOGGLE, label);
                    let click_flags = if AUTO_CLICK.load(Ordering::SeqCst) {
                        MF_STRING | MF_CHECKED
                    } else {
                        MF_STRING
                    };
                    AppendMenuW(menu, click_flags, ID_CLICK, w!("Auto click"));
                    let key_flags = if AUTO_KEY.load(Ordering::SeqCst) {
                        MF_STRING | MF_CHECKED
                    } else {
                        MF_STRING
                    };
                    AppendMenuW(menu, key_flags, ID_KEY, w!("Auto key"));
                    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                    AppendMenuW(menu, MF_STRING, ID_EXIT, w!("Keluar"));

                    let mut pt: POINT = std::mem::zeroed();
                    GetCursorPos(&mut pt);
                    SetForegroundWindow(hwnd);
                    let cmd = TrackPopupMenu(
                        menu,
                        TPM_RIGHTBUTTON | TPM_RETURNCMD,
                        pt.x,
                        pt.y,
                        0,
                        hwnd,
                        std::ptr::null_mut(),
                    ) as usize;
                    DestroyMenu(menu);

                    match cmd {
                        ID_TOGGLE => {
                            PAUSED.fetch_xor(true, Ordering::SeqCst);
                            refresh_tip();
                        }
                        ID_CLICK => {
                            set_auto_click(!AUTO_CLICK.load(Ordering::SeqCst));
                        }
                        ID_KEY => {
                            set_auto_key(!AUTO_KEY.load(Ordering::SeqCst));
                        }
                        ID_EXIT => {
                            Shell_NotifyIconW(NIM_DELETE, &nid());
                            PostQuitMessage(0);
                        }
                        _ => {}
                    }
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    /// Jalankan message loop tray (memblokir sampai "Keluar").
    pub fn run() {
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(std::ptr::null());
            let class_name: PCWSTR = w!("m0x-tray-class");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: instance,
                lpszClassName: class_name,
                ..std::mem::zeroed()
            };
            RegisterClassExW(&wc);
            TRAY_HWND = CreateWindowExW(
                0,
                class_name,
                w!("m0x"),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE, // message-only window
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );
            Shell_NotifyIconW(NIM_ADD, &nid());

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

/// Siapkan pool tombol dari `--keys` (atau pool default kalau kosong).
fn setup_keys(cfg: &Config) {
    let names: Vec<String> = if cfg.keys.is_empty() {
        ["a", "b", "e", "f", "j", "k", "space", "pageup", "pagedown", "home", "end"]
            .iter().map(|s| s.to_string()).collect()
    } else {
        cfg.keys.clone()
    };
    let mut pool = Vec::new();
    for spec in &names {
        if let Some(combo) = parse_combo(spec) {
            pool.push(combo);
        } else {
            eprintln!("m0x: tombol '{spec}' tidak dikenal, dilewati");
        }
    }
    if pool.is_empty() {
        let _ = KEY_POOL.set(default_key_pool());
    } else {
        let _ = KEY_POOL.set(pool);
    }
}

/// Siapkan gaya gerakan dari `--bend`, `--speed`, `--step-delay`.
fn setup_gaya(cfg: &Config) {
    // Static biasa: tulis sekali di setup, dibaca move_curve.
    // (Diisi lewat fungsi agar mudah diuji; pakai interior mutability.)
    let _ = GAYA.set((cfg.bend, cfg.speed, cfg.step_delay));
}

/// Siapkan pool titik dari `--points` (default: kosong = mode relatif).
fn setup_points(cfg: &Config) {
    let _ = POINTS.set(cfg.points.clone());
}

/// Siapkan pool tombol mouse dari `--mouse` (default: hanya kiri).
fn setup_mouse(cfg: &Config) {
    let buttons = if cfg.mouse.is_empty() {
        vec![Button::Left]
    } else {
        cfg.mouse.clone()
    };
    let _ = MOUSE_POOL.set(buttons);
}

/// Skrip `--run "..."` (None = mode biasa).
fn run_script_arg(args: &[String]) -> Option<String> {
    args.iter()
        .position(|a| a == "--run")
        .and_then(|i| args.get(i + 1).cloned())
}

#[cfg(windows)]
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    if args.iter().skip(1).any(|a| a == "--help" || a == "-h" || a == "help")
        && run_script_arg(&args).is_none()
    {
        println!("{}", help_text());
        return;
    }
    if let Some(script) = run_script_arg(&args) {
        let cfg = parse_args(&args);
        run_script(&cfg, &script);
        return;
    }
    let cfg = parse_args(&args);
    CLI_CLICKS.store(cfg.click_chance, Ordering::SeqCst);
    set_auto_click(cfg.click_chance > 0);
    setup_keys(&cfg);
    setup_mouse(&cfg);
    setup_points(&cfg);
    setup_gaya(&cfg);
    #[cfg(windows)]
    set_auto_key(false);
    thread::spawn(move || jiggle_with(cfg, None));
    tray::run();
}

#[cfg(not(windows))]
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    if args.iter().skip(1).any(|a| a == "--help" || a == "-h" || a == "help")
        && run_script_arg(&args).is_none()
    {
        println!("{}", help_text());
        return;
    }
    if let Some(script) = run_script_arg(&args) {
        let cfg = parse_args(&args);
        run_script(&cfg, &script);
        return;
    }
    let cfg = parse_args(&args);
    CLI_CLICKS.store(cfg.click_chance, Ordering::SeqCst);
    set_auto_click(cfg.click_chance > 0);
    setup_keys(&cfg);
    setup_mouse(&cfg);
    setup_points(&cfg);
    setup_gaya(&cfg);
    jiggle_with(cfg, None);
}