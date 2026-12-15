use enigo::{Axis, Coordinate, Enigo, Mouse, Settings};
use rand::Rng;
use std::thread;
use std::time::Duration;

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

fn main() {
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

    eprintln!("m0x berjalan. Tekan Ctrl+C untuk berhenti.");

    loop {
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