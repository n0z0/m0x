// Tanpa jendela console (cmd) saat dijalankan di Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

use enigo::{Axis, Coordinate, Enigo, Mouse, Settings};
use rand::Rng;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// Flag jeda/lanjut, dikendalikan dari ikon tray.
static PAUSED: AtomicBool = AtomicBool::new(false);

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
    let bend = 0.4; // seberapa besar bengkokan, relatif jarak
    let c1x = rng.gen_range(-bend..bend) * dx + rng.gen_range(-0.1..0.1) * dx;
    let c1y = rng.gen_range(-bend..bend) * dy + rng.gen_range(-0.1..0.1) * dy;
    let c2x = dx + rng.gen_range(-bend..bend) * dx;
    let c2y = dy + rng.gen_range(-bend..bend) * dy;

    // Makin jauh = makin banyak langkah (kecepatan tetap, waktu lebih lama).
    let dist = (dx * dx + dy * dy).sqrt();
    let steps = ((dist * 0.9) as usize).clamp(18, 90);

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

        // Jeda antar langkah: lambat (15–40 ms) dengan sedikit jitter.
        let base = 15 + rng.gen_range(0..25);
        thread::sleep(Duration::from_millis(base as u64));
    }
}

/// Loop utama: jiggler + scroll acak, bisa dijeda dari tray.
fn jiggle() {
    let mut rng = rand::thread_rng();
    let mut enigo = Enigo::new(&Settings::default()).expect("gagal membuat Enigo");

    // Interval antar "pergerakan" dalam milidetik (acak, biar tidak kaku).
    let min_wait: u64 = 4_000;
    let max_wait: u64 = 12_000;
    // Jarak geser kecil (tetap di area browser) dalam piksel.
    let min_shift: f32 = 15.0;
    let max_shift: f32 = 90.0;
    // Peluang melakukan scroll di tiap iterasi (1 dari N).
    let scroll_chance: u32 = 5;

    loop {
        if PAUSED.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(250));
            continue;
        }

        let wait = rng.gen_range(min_wait..=max_wait);
        thread::sleep(Duration::from_millis(wait));

        // Geser kecil ke arah acak, mengikuti kurva.
        let shift_x =
            rng.gen_range(min_shift..=max_shift) * if rng.gen::<bool>() { 1.0 } else { -1.0 };
        let shift_y =
            rng.gen_range(min_shift..=max_shift) * if rng.gen::<bool>() { 1.0 } else { -1.0 };
        move_curve(&mut enigo, shift_x, shift_y);

        // Sesekali: balik sedikit ke posisi semula, seperti refleks manusia.
        if rng.gen_ratio(1, 3) {
            thread::sleep(Duration::from_millis(rng.gen_range(100..300)));
            move_curve(&mut enigo, -shift_x * 0.6, -shift_y * 0.6);
        }

        // Sesekali: scroll ke bawah, lalu sesekali balik ke atas,
        // seperti orang yang membaca halaman.
        if rng.gen_ratio(1, scroll_chance) {
            let clicks = rng.gen_range(1..5);
            for _ in 0..clicks {
                let wheel = rng.gen_range(1..3);
                let _ = enigo.scroll(wheel, Axis::Vertical);
                thread::sleep(Duration::from_millis(rng.gen_range(120..350)));
            }
            // Sering kali balik sedikit ke atas, lalu jalan lagi ke bawah.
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

/// Ikon tray Windows: klik kiri/kanan membuka menu "Jeda/Lanjutkan" dan "Keluar".
#[cfg(windows)]
mod tray {
    use super::PAUSED;
    use std::sync::atomic::Ordering;
    use windows_sys::core::{w, PCWSTR};
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    static mut TRAY_HWND: HWND = std::ptr::null_mut();
    const WM_TRAY: u32 = WM_USER + 1;
    const ID_TOGGLE: usize = 1;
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

#[cfg(windows)]
fn main() {
    thread::spawn(jiggle);
    tray::run();
}

#[cfg(not(windows))]
fn main() {
    jiggle();
}