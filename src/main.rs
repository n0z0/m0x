use enigo::{Axis, Coordinate, Enigo, Mouse, Settings};
use rand::Rng;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// Flag jeda/lanjut, dikendalikan dari ikon tray.
static PAUSED: AtomicBool = AtomicBool::new(false);

/// Gerakkan mouse relatif dengan beberapa langkah kecil,
/// supaya pergerakannya terlihat "manusiawi" (bukan teleport).
fn move_smooth(enigo: &mut Enigo, dx: i32, dy: i32, steps: usize) {
    for i in 1..=steps {
        let x = (dx as f32 * i as f32 / steps as f32).round() as i32;
        let y = (dy as f32 * i as f32 / steps as f32).round() as i32;
        let _ = enigo.move_mouse(x, y, Coordinate::Rel);
        // jeda kecil antar langkah, sedikit acak
        thread::sleep(Duration::from_millis(8 + rand::thread_rng().gen_range(0..20)));
    }
}

/// Loop utama: jiggler + scroll acak, bisa dijeda dari tray.
fn jiggle() {
    let mut rng = rand::thread_rng();
    let mut enigo = Enigo::new(&Settings::default()).expect("gagal membuat Enigo");

    // Interval antar "pergerakan" dalam milidetik (acak, biar tidak kaku).
    let min_wait: u64 = 3_000;
    let max_wait: u64 = 10_000;
    // Jarak geser acak dari posisi saat ini (piksel).
    let min_shift: i32 = 40;
    let max_shift: i32 = 300;
    // Peluang melakukan scroll di tiap iterasi (1 dari N).
    let scroll_chance: u32 = 4;

    eprintln!("m0x berjalan. Keluar lewat ikon tray di taskbar.");

    loop {
        if PAUSED.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(250));
            continue;
        }

        let wait = rng.gen_range(min_wait..=max_wait);
        thread::sleep(Duration::from_millis(wait));

        // Geser relatif: arah dan jarak acak, lalu digerakkan bertahap.
        let shift_x =
            rng.gen_range(min_shift..=max_shift) * if rng.gen::<bool>() { 1 } else { -1 };
        let shift_y =
            rng.gen_range(min_shift..=max_shift) * if rng.gen::<bool>() { 1 } else { -1 };
        let steps = rng.gen_range(4..12);
        move_smooth(&mut enigo, shift_x, shift_y, steps);

        // Sesekali: geser sedikit lalu balik, seperti refleks manusia.
        if rng.gen_ratio(1, 4) {
            thread::sleep(Duration::from_millis(rng.gen_range(50..150)));
            move_smooth(&mut enigo, -shift_x / 2, -shift_y / 2, 3);
        }

        // Sesekali: scroll ke bawah, lalu sesekali balik ke atas,
        // seperti orang yang membaca halaman.
        if rng.gen_ratio(1, scroll_chance) {
            let clicks = rng.gen_range(2..8);
            for _ in 0..clicks {
                let wheel = rng.gen_range(1..3);
                let _ = enigo.scroll(wheel, Axis::Vertical);
                thread::sleep(Duration::from_millis(rng.gen_range(80..250)));
            }
            // Sering kali balik sedikit ke atas, lalu jalan lagi ke bawah.
            if rng.gen_ratio(1, 2) {
                thread::sleep(Duration::from_millis(rng.gen_range(300..900)));
                let back = rng.gen_range(1..=2);
                for _ in 0..back {
                    let _ = enigo.scroll(-1, Axis::Vertical);
                    thread::sleep(Duration::from_millis(rng.gen_range(80..200)));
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