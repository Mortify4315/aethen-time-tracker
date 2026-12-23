//! Jendela kecil di dekat ikon. Dibuat saat dibuka dan dihancurkan saat ditutup, supaya memori webview lepas.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

// Lebar kartu 240 + ruang bayangan 16 di tiap sisi (sama dengan body di app.css).
const W: f64 = 272.0;
/// Panel di bawah: ruang bayangan yang lebar pindah ke atas.
const BOTTOM: &str = "document.body.dataset.sisi = 'bawah'";
// Ruang bayangan sudah jadi jarak ke panel.
const GAP: i32 = 0;

/// Jejak jendela di stderr, cuma kalau AETHEN_LOG diisi. Dipakai tes Mac dan Windows di Actions.
fn log(m: impl FnOnce() -> String) {
    if std::env::var_os("AETHEN_LOG").is_some() {
        eprintln!("jendela: {}", m());
    }
}

#[derive(Default)]
pub struct Popup {
    at: Mutex<Option<PhysicalPosition<f64>>>,
    closed: Mutex<Option<Instant>>,
    /// Sudah tampil, dan sejak itu sudah pernah dapat fokus. Baru setelah itu kehilangan fokus berarti
    /// user mengklik tempat lain. Sebelumnya, di Windows WebView2 bisa melepas fokus selagi jendela
    /// masih tersembunyi, dan jendelanya tertutup sebelum sempat tampil.
    shown: AtomicBool,
    armed: AtomicBool,
}

pub fn toggle(app: &AppHandle, at: Option<PhysicalPosition<f64>>) {
    log(|| format!("buka/tutup, posisi ikon {at:?}"));
    if app.get_webview_window("popup").is_some() {
        return close(app);
    }
    let p = app.state::<Popup>();
    // Klik ikon saat jendela terbuka: fokusnya hilang dulu, jadi jendela sudah tertutup sebelum klik ini sampai.
    if p.closed.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_millis(300)) {
        return;
    }
    if at.is_some() {
        *p.at.lock().unwrap() = at;
    }
    p.shown.store(false, Ordering::SeqCst);
    p.armed.store(false, Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        let b = WebviewWindowBuilder::new(&app, "popup", WebviewUrl::default())
            .title("Aethen Time Tracker")
            .inner_size(W, 150.0)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .visible(false);
        // Jangan ambil fokus selagi tersembunyi; fokus diberikan saat tampil (`place`).
        #[cfg(windows)]
        let b = b.focused(false);
        match b.build() {
            Ok(w) => {
                log(|| "dibuat".into());
                let app = app.clone();
                w.on_window_event(move |e| {
                    if let WindowEvent::Focused(f) = e {
                        log(|| format!("fokus {f}"));
                        let p = app.state::<Popup>();
                        if *f && p.shown.load(Ordering::SeqCst) {
                            p.armed.store(true, Ordering::SeqCst);
                        } else if !f && p.armed.load(Ordering::SeqCst) {
                            close(&app);
                        }
                    }
                });
            }
            Err(e) => eprintln!("jendela gagal dibuat: {e}"),
        }
    });
}

pub fn close(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("popup") {
        log(|| "ditutup".into());
        *app.state::<Popup>().closed.lock().unwrap() = Some(Instant::now());
        let _ = w.destroy();
    }
}

pub fn show(app: &AppHandle, height: f64) {
    let Some(w) = app.get_webview_window("popup") else { return };
    let at = *app.state::<Popup>().at.lock().unwrap();
    let h = app.clone();
    let _ = w.clone().run_on_main_thread(move || {
        h.state::<Popup>().shown.store(true, Ordering::SeqCst);
        log(|| format!("siap, tinggi {height}"));
        if let Err(e) = place(&w, at, height) {
            eprintln!("posisi jendela gagal: {e}");
        }
    });
}

#[cfg(target_os = "linux")]
fn place(w: &WebviewWindow, at: Option<PhysicalPosition<f64>>, height: f64) -> tauri::Result<()> {
    use gtk::prelude::*;
    use crate::layer::{self, Edge};

    let g = w.gtk_window()?;
    if g.is_visible() {
        g.set_size_request(W as i32, height as i32);
        g.resize(W as i32, height as i32);
        return Ok(());
    }
    // Wayland melarang app menentukan posisi jendelanya sendiri, kecuali lewat layer-shell.
    if layer::supported() {
        if g.is_realized() {
            g.unrealize();
        }
        layer::init(&g);
        let display = gtk::gdk::Display::default();
        // Beberapa versi desktop mengirim 0,0 kalau posisi ikon tidak diketahui.
        let at = at.map(|p| (p.x as i32, p.y as i32)).filter(|p| *p != (0, 0));
        let mon = display.as_ref().and_then(|d| at.map_or_else(|| d.primary_monitor().or_else(|| d.monitor(0)), |(x, y)| d.monitor_at_point(x, y)));
        if let Some(m) = mon {
            let r = m.geometry();
            let (x, y) = at.unwrap_or((r.x() + r.width(), r.y() + r.height()));
            let edge = if y - r.y() > r.height() / 2 { Edge::Bottom } else { Edge::Top };
            if matches!(edge, Edge::Bottom) {
                let _ = w.eval(BOTTOM);
            }
            layer::place(&g, &m, edge, GAP);
            layer::place(&g, &m, Edge::Left, (x - r.x() - W as i32 / 2).clamp(GAP, r.width() - W as i32 - GAP));
        }
    }
    // GTK mengabaikan resize() pada jendela yang tidak resizable. Jendela layer-shell tetap tidak bisa ditarik user.
    g.set_resizable(true);
    g.set_size_request(W as i32, height as i32);
    g.resize(W as i32, height as i32);
    g.show_all();
    g.present();
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn place(w: &WebviewWindow, at: Option<PhysicalPosition<f64>>, height: f64) -> tauri::Result<()> {
    w.set_size(tauri::LogicalSize::new(W, height))?;
    let mon = match at {
        Some(p) => w.monitor_from_point(p.x, p.y)?,
        None => w.primary_monitor()?,
    };
    if let Some(m) = mon {
        let (area, k) = (m.work_area(), m.scale_factor());
        let (left, top) = (area.position.x as f64, area.position.y as f64);
        let (right, bottom) = (left + area.size.width as f64, top + area.size.height as f64);
        let (ww, hh, gap) = (W * k, height * k, GAP as f64 * k);
        let p = at.unwrap_or(PhysicalPosition::new(right, bottom));
        let x = (p.x - ww / 2.0).clamp(left + gap, right - ww - gap);
        let below = p.y > (top + bottom) / 2.0;
        if below {
            let _ = w.eval(BOTTOM);
        }
        let y = if below { bottom - hh - gap } else { top + gap };
        w.set_position(PhysicalPosition::new(x, y))?;
        log(|| format!("tampil di {x:.0},{y:.0}, ukuran {ww:.0}x{hh:.0}, layar {left:.0},{top:.0} sampai {right:.0},{bottom:.0}"));
    }
    w.show()?;
    w.set_focus()?;
    log(|| format!("terlihat {:?}, fokus {:?}", w.is_visible(), w.is_focused()));
    Ok(())
}
