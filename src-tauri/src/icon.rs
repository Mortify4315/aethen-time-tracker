//! Ikon tray digambar sendiri, karena di Windows dan Linux tidak ada teks di samping ikon.
//! Bahannya dibuat oleh icons/buat.py.
use tauri::image::Image;
use tauri::include_image;

const N: usize = 44; // 2x ukuran tray 22 px

/// `min` None = tidak ada timer (ubin redup). Angka = sedang jalan.
pub fn draw(min: Option<u64>, running: bool, jambu: bool) -> Image<'static> {
    if jambu {
        return draw_jambu(min, running);
    }
    let im = plain(min, running);
    if cfg!(target_os = "macos") { cut_out(im) } else { im }
}

/// Mac cuma memakai transparansinya, jadi bagian gelap harus berlubang.
fn cut_out(im: Image) -> Image<'static> {
    let mut px = im.rgba().to_vec();
    for p in px.chunks_exact_mut(4) {
        p[3] = (p[3] as u32 * (p[0] as u32).saturating_sub(24) / 231) as u8;
    }
    Image::new_owned(px, N as u32, N as u32)
}

fn plain(min: Option<u64>, running: bool) -> Image<'static> {
    let Some(min) = min else { return include_image!("icons/mati.png") };
    if !running {
        return include_image!("icons/jeda.png");
    }
    let mut px = include_image!("icons/jalan.png").rgba().to_vec();
    match min {
        0..60 => text(&mut px, &min.to_string(), &include_image!("icons/besar.png"), 17, 0),
        60..600 => text(&mut px, &format!("{}:{:02}", min / 60, min % 60), &include_image!("icons/kecil.png"), 11, 0),
        _ => text(&mut px, &format!("{}j", (min / 60).min(99)), &include_image!("icons/besar.png"), 14, 0),
    }
    Image::new_owned(px, N as u32, N as u32)
}

/// Tema jambu biji. Ruangnya sempit, jadi setelah 1 jam cuma jamnya; menitnya ada di jendela.
fn draw_jambu(min: Option<u64>, running: bool) -> Image<'static> {
    let Some(min) = min else { return include_image!("icons/jambu-mati.png") };
    if !running {
        return include_image!("icons/jambu-jeda.png");
    }
    let mut px = include_image!("icons/jambu-jalan.png").rgba().to_vec();
    let s = if min < 60 { min.to_string() } else { format!("{}j", (min / 60).min(99)) };
    text(&mut px, &s, &include_image!("icons/kecil.png"), if s.len() > 2 { 10 } else { 13 }, 2);
    Image::new_owned(px, N as u32, N as u32)
}

/// Ada waktu nggak aktif yang perlu dijawab.
pub fn ask() -> Image<'static> {
    include_image!("icons/tanya.png")
}

/// Tempel huruf dari atlas (sel sama lebar), rata tengah, turun `dy`. `step` = jarak antar huruf.
fn text(px: &mut [u8], s: &str, atlas: &Image, step: usize, dy: usize) {
    let cell = atlas.width() as usize / 12;
    let adv = |c: u8| if c == b':' { step / 2 } else { step };
    let mut x0 = (N as i32 - s.bytes().map(adv).sum::<usize>() as i32) / 2;
    for c in s.bytes() {
        let i = match c {
            b':' => 10,
            b'j' => 11,
            _ => (c - b'0') as usize,
        };
        let left = x0 + (adv(c) as i32 - cell as i32) / 2;
        for y in 0..N - dy {
            for x in 0..cell {
                let src = &atlas.rgba()[(y * atlas.width() as usize + i * cell + x) * 4..][..4];
                let to = left + x as i32;
                if src[3] == 0 || !(0..N as i32).contains(&to) {
                    continue;
                }
                let p = ((y + dy) * N + to as usize) * 4;
                for k in 0..3 {
                    px[p + k] = ((src[k] as u32 * src[3] as u32 + px[p + k] as u32 * (255 - src[3] as u32)) / 255) as u8;
                }
            }
        }
        x0 += adv(c) as i32;
    }
}

#[cfg(test)]
mod tests {
    /// Simpan contoh ikon untuk dilihat: IKON_DIR=/tmp/x cargo test
    #[test]
    fn contoh() {
        for (min, run) in [(None, false), (Some(5), true), (Some(24), true), (Some(84), true), (Some(599), true), (Some(725), true), (Some(24), false)] {
            for jambu in [false, true] {
                let im = super::draw(min, run, jambu);
                assert_eq!(im.rgba().len(), super::N * super::N * 4);
                if let Ok(d) = std::env::var("IKON_DIR") {
                    std::fs::write(format!("{d}/{jambu}-{}-{run}.rgba", min.map_or("mati".into(), |m| m.to_string())), im.rgba()).unwrap();
                }
            }
        }
    }
}
