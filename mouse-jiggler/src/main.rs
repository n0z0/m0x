use rand::Rng;
use std::thread;
use std::time::Duration;
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_MOVE, MOUSEEVENTF_WHEEL,
    MOUSEINPUT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics};

/// Gerakkan mouse ke koordinat layar (dalam piksel fisik).
fn move_mouse_to(x: i32, y: i32) {
    // Koordinat normalisasi 0..65535 yang dipakai SendInput dengan MOUSEEVENTF_ABSOLUTE
    let vx = unsafe { GetSystemMetrics(0) }; // SM_CXSCREEN
    let vy = unsafe { GetSystemMetrics(1) }; // SM_CYSCREEN
    if vx == 0 || vy == 0 {
        return;
    }
    let nx = (x * 65535) / (vx - 1).max(1);
    let ny = (y * 65535) / (vy - 1).max(1);
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: unsafe { std::mem::transmute(MOUSEINPUT {
            dx: nx as i32,
            dy: ny as i32,
            mouseData: 0,
            dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE,
            time: 0,
            dwExtraInfo: 0,
        }) },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

/// Gerakkan mouse dari (x0,y0) ke (x1,y1) dalam beberapa langkah kecil,
/// supaya pergerakannya terlihat "manusiawi" (bukan teleport).
fn move_smooth(x0: i32, y0: i32, x1: i32, y1: i32, steps: usize) {
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let x = (x0 as f32 + (x1 - x0) as f32 * t).round() as i32;
        let y = (y0 as f32 + (y1 - y0) as f32 * t).round() as i32;
        move_mouse_to(x, y);
        // jeda kecil antar langkah, sedikit acak
        thread::sleep(Duration::from_millis(8 + rand::thread_rng().gen_range(0..20)));
    }
}

fn screen_size() -> (i32, i32) {
    let w = unsafe { GetSystemMetrics(0) };
    let h = unsafe { GetSystemMetrics(1) };
    (w, h)
}

/// Scroll satu "wheel" di posisi mouse saat ini.
/// wheel > 0 = ke bawah, wheel < 0 = ke atas (dalam kelipatan WHEEL_DELTA=120).
fn scroll_wheel(wheel: i32) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: unsafe { std::mem::transmute(MOUSEINPUT {
            dx: 0,
            dy: 0,
            mouseData: wheel.abs() as u32,
            dwFlags: MOUSEEVENTF_WHEEL | if wheel < 0 { 0x8000 } else { 0 }, // WHEEL_NEGATIVE
            time: 0,
            dwExtraInfo: 0,
        }) },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

fn main() {
    let mut rng = rand::thread_rng();

    // Interval antar "pergerakan" dalam milidetik (acak, biar tidak kaku).
    let min_wait: u64 = 3_000;
    let max_wait: u64 = 10_000;
    // Jarak geser acak dari posisi saat ini (piksel).
    let min_shift: i32 = 40;
    let max_shift: i32 = 300;
    // Peluang melakukan scroll di tiap iterasi.
    let scroll_chance: u32 = 4; // 1 dari 4

    eprintln!("m0x berjalan. Tekan Ctrl+C untuk berhenti.");

    loop {
        let wait = rng.gen_range(min_wait..=max_wait);
        thread::sleep(Duration::from_millis(wait));

        // Posisi mouse saat ini (physical pixels).
        let mut p = POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut p);
        }

        let (sw, sh) = screen_size();
        let shift_x = rng.gen_range(min_shift..=max_shift) * if rng.gen::<bool>() { 1 } else { -1 };
        let shift_y = rng.gen_range(min_shift..=max_shift) * if rng.gen::<bool>() { 1 } else { -1 };

        // Target acak di dalam layar; kalau keluar layar, di-clamp.
        let tx = (p.x + shift_x).clamp(0, sw - 1);
        let ty = (p.y + shift_y).clamp(0, sh - 1);

        let steps = rng.gen_range(4..12);
        move_smooth(p.x, p.y, tx, ty, steps);

        // Sesekali: scroll ke bawah, lalu sesekali balik ke atas,
        // seperti orang yang membaca halaman.
        if rng.gen_ratio(1, scroll_chance) {
            let clicks = rng.gen_range(2..8);
            for _ in 0..clicks {
                scroll_wheel(rng.gen_range(60..180)); // 1 wheel ~ 120, dibuat acak
                thread::sleep(Duration::from_millis(rng.gen_range(80..250)));
            }
            // Sering kali balik sedikit ke atas, lalu jalan lagi ke bawah.
            if rng.gen_ratio(1, 2) {
                thread::sleep(Duration::from_millis(rng.gen_range(300..900)));
                let back = rng.gen_range(1..=2);
                for _ in 0..back {
                    scroll_wheel(-120);
                    thread::sleep(Duration::from_millis(rng.gen_range(80..200)));
                }
            }
        }

        // Sesekali: gerakan "ke sana balik lagi" kecil, seperti manusia
        // menggeser mouse sedikit lalu kembali.
        if rng.gen_ratio(1, 4) {
            let back_x = tx.clamp(0, sw - 1);
            let back_y = ty.clamp(0, sh - 1);
            move_smooth(tx, ty, back_x.saturating_sub(2), back_y.saturating_sub(2), 3);
        }

    }
}