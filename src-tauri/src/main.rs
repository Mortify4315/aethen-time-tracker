#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod icon;
mod idle;
#[cfg(target_os = "linux")]
mod layer;
mod popup;
mod sheet;
mod update;

use crate::core::{Away, Entry, Event, Rejected, Res, State, Sync, Timer, MIN};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, Wry};

/// Sheet dibaca ulang tiap 2 menit, supaya timer dari extension ikut kelihatan.
const POLL: Duration = Duration::from_secs(120);

enum Wake {
    Now,
    /// Sedang mengetik: tunggu sebentar supaya tidak mengirim tiap huruf.
    Soon,
}

struct App {
    state: Mutex<State>,
    file: PathBuf,
    wake: mpsc::Sender<Wake>,
    toggle: MenuItem<Wry>,
    stop: MenuItem<Wry>,
    jambu: MenuItem<Wry>,
    themes: Vec<CheckMenuItem<Wry>>,
    /// Notifikasi nggak aktif yang masih tampil: (mulai nggak aktif, bertanya "Mau lanjut?", nomor notifikasi).
    #[cfg(target_os = "linux")]
    asked: Mutex<Vec<(i64, bool, u32)>>,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64
}

/// Yang boleh dilihat jendela: tanpa kode akses.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    connected: bool,
    person: String,
    tasks: Vec<String>,
    running: Option<Timer>,
    paused: Option<Timer>,
    /// Sedang dijeda otomatis.
    away: Option<Away>,
    /// Waktu nggak aktif yang masih bisa dihitung.
    skipped: Vec<Entry>,
    pending: usize,
    rejected: Vec<Rejected>,
    log: Vec<Entry>,
    sync: Sync,
    idle_min: i64,
    jambu: bool,
    theme: String,
    /// Nama saja, kodenya tetap di sini.
    people: Vec<String>,
    autostart: bool,
}

fn view_of(s: &State) -> View {
    let s = s.clone();
    View {
        connected: !s.key.is_empty(), person: s.person, tasks: s.tasks, running: s.running, paused: s.paused, away: s.away, skipped: s.skipped,
        pending: s.queue.len(), rejected: s.rejected, log: s.log, sync: s.sync, idle_min: s.idle_min, jambu: s.jambu, theme: s.theme,
        people: s.people.into_iter().map(|p| p.0).collect(), autostart: s.autostart,
    }
}

/// Satu-satunya jalan mengubah keadaan: coba di salinan, simpan ke disk, baru dipakai dan ditampilkan.
fn change<T>(app: &AppHandle, f: impl FnOnce(&mut State) -> Res<T>) -> Res<T> {
    let a = app.state::<App>();
    let (out, new) = {
        let mut s = a.state.lock().unwrap();
        let mut new = s.clone();
        let out = f(&mut new)?;
        sheet::save(&a.file, &new)?;
        *s = new.clone();
        (out, new)
    };
    paint(app, &new);
    #[cfg(target_os = "linux")]
    close_asked(app, &new);
    let _ = app.emit("state", view_of(&new));
    Ok(out)
}

/// Perubahan dari user: ditandai supaya jawaban sheet yang lebih lama tidak menimpanya, lalu dikirim.
fn act(app: &AppHandle, wake: Wake, f: impl FnOnce(&mut State) -> Res) -> Res {
    change(app, |s| {
        s.rev += 1;
        f(s)
    })?;
    let _ = app.state::<App>().wake.send(wake);
    Ok(())
}

fn elapsed(s: &State) -> Option<i64> {
    s.running.as_ref().map(|r| r.done_ms + now() - r.start).or(s.paused.as_ref().map(|p| p.done_ms))
}

fn paint(app: &AppHandle, s: &State) {
    let a = app.state::<App>();
    let min = elapsed(s).map(|ms| (ms / MIN).max(0) as u64);
    let t = s.running.as_ref().or(s.paused.as_ref());
    let tip = match (t, min) {
        _ if s.key.is_empty() => "Belum tersambung".to_string(),
        (Some(t), Some(m)) => format!("{}: {}:{:02}{}", if t.other.is_empty() { &t.task_type } else { &t.other }, m / 60, m % 60, if s.running.is_some() { "" } else if s.away.is_some() { " (dijeda, nggak ada gerakan)" } else { " (dijeda)" }),
        _ => "Timer belum jalan".to_string(),
    };
    let ready = t.is_some();
    let _ = a.toggle.set_text(if s.running.is_some() { "Jeda" } else { "Lanjut" });
    let _ = a.toggle.set_enabled(ready);
    let _ = a.stop.set_enabled(ready);
    let _ = a.jambu.set_text(if s.jambu { "Balik normal" } else { "Jangan diklik" });
    for (m, t) in a.themes.iter().zip(core::THEMES) {
        let _ = m.set_checked(!s.jambu && s.theme == t.0);
    }
    if let Some(tray) = app.tray_by_id("timer") {
        let _ = tray.set_icon(Some(icon::draw(min, s.running.is_some(), s.jambu)));
        let _ = tray.set_tooltip(Some(&tip));
        // Mac mewarnai sendiri ikon satu warna supaya cocok dengan menu bar.
        #[cfg(target_os = "macos")]
        let _ = tray.set_icon_as_template(!s.jambu);
    }
}

/// Kirim antrean dan ambil keadaan terbaru. true = berhasil.
fn sync_once(app: &AppHandle) -> bool {
    let s0 = app.state::<App>().state.lock().unwrap().clone();
    if s0.key.is_empty() {
        return false;
    }
    let r = sheet::call(&s0.url, &s0.key, &s0.queue[..s0.queue.len().min(50)], now());
    change(app, |s| {
        if s.key != s0.key {
            return Ok(false); // ganti orang di tengah jalan
        }
        match r {
            Ok(r) => s.synced(r, s0.rev, now()),
            Err(e) => {
                s.sync.error = e;
                return Ok(false);
            }
        }
        Ok(true)
    })
    .unwrap_or_else(|e| {
        eprintln!("{e}");
        false
    })
}

fn sync_loop(app: AppHandle, rx: mpsc::Receiver<Wake>) {
    let mut due: Option<Instant> = None;
    loop {
        match rx.recv_timeout(due.map_or(POLL, |d| d.saturating_duration_since(Instant::now()))) {
            Ok(Wake::Soon) => {
                due = Some(Instant::now() + Duration::from_millis(1500));
                continue;
            }
            Ok(Wake::Now) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        due = None;
        while sync_once(&app) && !app.state::<App>().state.lock().unwrap().queue.is_empty() {}
    }
}

/// `back` = user baru kembali setelah nggak aktif sejak jam itu.
fn check_activity(app: &AppHandle, back: Option<i64>) {
    {
        let a = app.state::<App>();
        let mut s = a.state.lock().unwrap();
        if s.running.is_none() && s.away.is_none() {
            s.last_seen = now();
            s.idle_since = None;
            return;
        }
    }
    let idle = back.or_else(idle::from);
    match change(app, |s| Ok(s.check(idle, back.is_some(), now()))) {
        Ok(Some(e)) => {
            tell(app, e);
            let _ = app.state::<App>().wake.send(Wake::Now);
        }
        Ok(None) => {}
        Err(e) => eprintln!("{e}"),
    }
}

/// Tema diganti dari menu: langsung perlihatkan hasilnya, setelah menunya selesai menutup.
fn restyle(app: &AppHandle, f: impl FnOnce(&mut State) -> Res) -> Res {
    change(app, f)?;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(350));
        if app.get_webview_window("popup").is_none() {
            popup::toggle(&app, None);
        }
    });
    Ok(())
}

/// Notifikasi hasil deteksi nggak aktif. Jawabannya juga bisa lewat jendela.
fn tell(app: &AppHandle, e: Event) {
    use chrono::{Local, TimeZone};
    let hm = |t| Local.timestamp_millis_opt(t).unwrap().format("%H:%M").to_string();
    let (title, body, from) = match e {
        Event::Paused => return, // orangnya nggak ada
        Event::Resumed { from, to } => ("Timer lanjut lagi", format!("{} sampai {} nggak dihitung, karena nggak ada gerakan.", hm(from), hm(to)), from),
        Event::Ask { from } => ("Mau lanjut?", format!("Timer dijeda sejak {}, waktu lo mulai nggak aktif.", hm(from)), from),
    };
    let ask = matches!(e, Event::Ask { .. });
    eprintln!("nggak aktif: {title}");
    let mut n = notify_rust::Notification::new();
    n.appname("Aethen Time Tracker").summary(title).body(&body);
    let app = app.clone();
    std::thread::spawn(move || {
        #[cfg(target_os = "linux")]
        {
            n.icon("appointment-soon").action("default", "Buka");
            if ask {
                n.action("lanjut", "Lanjut").timeout(notify_rust::Timeout::Never);
            }
            n.action("hitung", "Hitung semua");
            match n.show() {
                Ok(h) => {
                    app.state::<App>().asked.lock().unwrap().push((from, ask, h.id()));
                    h.wait_for_action(|x| {
                        let r = match x {
                            "default" => Ok(popup::toggle(&app, None)),
                            "lanjut" => act(&app, Wake::Now, |s| if s.away.is_some_and(|a| a.from == from) { s.toggle(now()) } else { Ok(()) }),
                            "hitung" => act(&app, Wake::Now, |s| s.skip(from, true, now())),
                            _ => Ok(()),
                        };
                        if let Err(e) = r {
                            eprintln!("{e}");
                        }
                    })
                }
                Err(e) => eprintln!("notifikasi gagal: {e}"),
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (n.show(), &app, from, ask);
        }
    });
}

/// Sudah dijawab: tutup notifikasinya.
#[cfg(target_os = "linux")]
fn close_asked(app: &AppHandle, s: &State) {
    let open = |from: i64, ask: bool| s.away.is_some_and(|a| a.from == from) || (!ask && s.skipped.iter().any(|e| e.start == from));
    let mut ids = vec![];
    app.state::<App>().asked.lock().unwrap().retain(|&(from, ask, id)| open(from, ask) || { ids.push(id); false });
    if ids.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let Ok(bus) = zbus::blocking::Connection::session() else { return };
        for id in ids {
            let _ = bus.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", Some("org.freedesktop.Notifications"), "CloseNotification", &(id,));
        }
    });
}

#[tauri::command]
fn view(app: AppHandle) -> View {
    view_of(&app.state::<App>().state.lock().unwrap())
}
#[tauri::command]
fn opened(app: AppHandle) {
    check_activity(&app, None);
    let _ = app.state::<App>().wake.send(Wake::Now);
}
#[tauri::command]
fn start(app: AppHandle, task: String, other: String) -> Res {
    act(&app, Wake::Now, |s| s.start(task, other, now()))
}
#[tauri::command]
fn toggle(app: AppHandle) -> Res {
    act(&app, Wake::Now, |s| s.toggle(now()))
}
#[tauri::command]
fn stop(app: AppHandle, at: Option<i64>) -> Res {
    act(&app, Wake::Now, |s| s.stop(at, now()))
}
#[tauri::command]
fn note(app: AppHandle, id: String, text: String) -> Res {
    act(&app, Wake::Soon, |s| s.note(&id, &text))
}
#[tauri::command]
fn manual(app: AppHandle, entry: Entry) -> Res {
    act(&app, Wake::Now, |s| s.manual(entry, now()))
}
#[tauri::command]
fn skip(app: AppHandle, from: i64, count: bool) -> Res {
    act(&app, Wake::Now, |s| s.skip(from, count, now()))
}
#[tauri::command]
fn drop_rejected(app: AppHandle) -> Res {
    change(&app, |s| {
        s.rejected.clear();
        Ok(())
    })
}
#[tauri::command]
fn idle_min(app: AppHandle, min: i64) -> Res {
    change(&app, |s| {
        s.idle_min = min.clamp(5, 120);
        Ok(())
    })
}
#[tauri::command]
fn theme(app: AppHandle, name: String) -> Res {
    change(&app, |s| s.set_theme(&name))
}
#[tauri::command(async)]
fn connect(app: AppHandle, key: String) -> Res {
    let key = key.trim().to_lowercase();
    if key.len() != 32 || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Kodenya 32 karakter, huruf a sampai f dan angka".into());
    }
    let url = app.state::<App>().state.lock().unwrap().url.clone();
    let r = sheet::call(&url, &key, &[], now())?;
    change(&app, |s| s.connect(key, r, now()))
}
/// Layar pilih nama: kodenya diambil dari config.json.
#[tauri::command(async)]
fn choose(app: AppHandle, name: String) -> Res {
    let key = app.state::<App>().state.lock().unwrap().people.iter().find(|p| p.0 == name).map(|p| p.1.clone());
    connect(app, key.ok_or("Nama ini belum ada di file config")?)
}
#[tauri::command]
fn autostart(app: AppHandle, on: bool) -> Res {
    change(&app, |s| {
        s.autostart = on;
        Ok(())
    })?;
    apply_autostart(&app, on);
    Ok(())
}
fn apply_autostart(app: &AppHandle, on: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let a = app.autolaunch();
    // Selalu tulis ulang saat nyala, supaya path-nya ikut kalau app dipindah atau diperbarui.
    let r = if on { a.enable() } else if a.is_enabled().unwrap_or(false) { a.disable() } else { Ok(()) };
    if let Err(e) = r {
        eprintln!("autostart gagal: {e}");
    }
}

/// Laptop sudah dipakai 10 menit, tapi belum ada timer. Sekali per sesi (login, bangun, atau kembali dari nggak aktif).
fn remind(app: &AppHandle) {
    eprintln!("pengingat: timer belum jalan");
    let mut n = notify_rust::Notification::new();
    n.appname("Aethen Time Tracker").summary("Timer belum jalan").body("Laptop sudah dipakai 10 menit. Mau mulai sekarang?");
    let app = app.clone();
    std::thread::spawn(move || {
        #[cfg(target_os = "linux")]
        match n.icon("appointment-soon").action("default", "Mulai").show() {
            Ok(h) => h.wait_for_action(|x| {
                if x == "default" && app.get_webview_window("popup").is_none() {
                    popup::toggle(&app, None);
                }
            }),
            Err(e) => eprintln!("notifikasi gagal: {e}"),
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (n.show(), &app);
        }
    });
}
const REMIND_AFTER: i64 = 10 * MIN;
#[tauri::command]
fn hide(app: AppHandle) {
    popup::close(&app);
}
/// Halaman sudah siap dan tahu tingginya: baru jendelanya ditampilkan.
#[tauri::command]
fn ready(app: AppHandle, height: f64) {
    popup::show(&app, height);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == update::PRINT_VERSION) {
        println!("{}", update::VERSION);
        return;
    }
    if args.iter().any(|a| a == update::AFTER_UPDATE) {
        std::thread::sleep(Duration::from_secs(3)); // app lama masih menutup diri
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| popup::toggle(app, None)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![view, opened, start, toggle, stop, note, manual, skip, drop_rejected, idle_min, theme, connect, choose, autostart, hide, ready])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let open = MenuItem::with_id(app, "open", "Buka timer", true, None::<&str>)?;
            let toggle = MenuItem::with_id(app, "toggle", "Lanjut", false, None::<&str>)?;
            let stop = MenuItem::with_id(app, "stop", "Stop", false, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Keluar", true, None::<&str>)?;
            let version = MenuItem::with_id(app, "versi", format!("Versi {}", update::VERSION), false, None::<&str>)?;
            let jambu = MenuItem::with_id(app, "jambu", "Jangan diklik", true, None::<&str>)?;
            let themes = core::THEMES.iter().map(|t| CheckMenuItem::with_id(app, format!("tema-{}", t.0), t.1, true, false, None::<&str>)).collect::<Result<Vec<_>, _>>()?;
            let theme = Submenu::with_items(app, "Tema", true, &[&themes[0], &themes[1], &themes[2]])?;
            let (line, line2) = (PredefinedMenuItem::separator(app)?, PredefinedMenuItem::separator(app)?);
            let menu = Menu::with_items(app, &[&open, &toggle, &stop, &line, &theme, &jambu, &line2, &version, &quit])?;

            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let file = dir.join("state.json");
            let mut state = sheet::load(&file);
            if let Some(c) = sheet::config(&dir.join("config.json")) {
                state.url = c.url;
                state.people = c.people.into_iter().collect();
            }
            let (wake, rx) = mpsc::channel();
            app.manage(App { state: Mutex::new(state.clone()), file, wake: wake.clone(), toggle, stop, jambu, themes, #[cfg(target_os = "linux")] asked: Mutex::default() });
            app.manage(popup::Popup::default());

            TrayIconBuilder::with_id("timer")
                .icon(icon::draw(None, false, state.jambu))
                // Di Mac judul tampil sebagai teks di sebelah ikon.
                .title(if cfg!(target_os = "macos") { "" } else { "Aethen Time Tracker" })
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| {
                    let r = match e.id().as_ref() {
                        "toggle" => act(app, Wake::Now, |s| s.toggle(now())),
                        "stop" => act(app, Wake::Now, |s| s.stop(None, now())),
                        "jambu" => restyle(app, |s| {
                            s.jambu = !s.jambu;
                            Ok(())
                        }),
                        id if id.starts_with("tema-") => restyle(app, |s| s.set_theme(&id[5..])),
                        "open" => Ok(popup::toggle(app, None)),
                        "quit" => Ok(app.exit(0)),
                        _ => Ok(()),
                    };
                    if let Err(e) = r {
                        eprintln!("{e}");
                    }
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, position, .. } = e {
                        popup::toggle(tray.app_handle(), Some(position));
                    }
                })
                .build(app)?;
            paint(app.handle(), &state);
            apply_autostart(app.handle(), state.autostart);

            let h = app.handle().clone();
            std::thread::spawn(move || sync_loop(h, rx));
            let _ = wake.send(Wake::Now);

            let h = app.handle().clone();
            idle::watch(move |from| check_activity(&h, Some(from)));
            update::watch(app.handle().clone());

            // Angka di ikon ikut berganti tiap menit; aktivitas dicek tiap menit dan begitu laptop bangun.
            let h = app.handle().clone();
            std::thread::spawn(move || {
                let (mut last_min, mut last_wall, mut n) = (None, now(), 0);
                // Pengingat: sesi mulai saat app dibuka, laptop bangun, atau user kembali dari nggak aktif.
                let (mut since, mut reminded, mut was_idle) = (now(), false, false);
                loop {
                    let slept = now() - last_wall > 30_000;
                    last_wall = now();
                    let idle_now = idle::from().is_some();
                    if slept || (was_idle && !idle_now) {
                        (since, reminded) = (now(), false);
                    }
                    was_idle = idle_now;
                    // Selama dijeda otomatis dicek lebih sering, supaya timer cepat lanjut begitu user balik.
                    let away = h.state::<App>().state.lock().unwrap().away.is_some_and(|a| !a.asked);
                    if n % 60 == 0 || slept || (away && !idle_now && n % 5 == 0) {
                        check_activity(&h, None);
                    }
                    if slept {
                        let _ = h.state::<App>().wake.send(Wake::Now);
                    }
                    n += 1;
                    let s = h.state::<App>().state.lock().unwrap().clone();
                    if s.running.is_some() || s.paused.is_some() {
                        reminded = true; // sesi ini sudah tercatat
                    } else if !reminded && !idle_now && !s.key.is_empty() && now() - since >= REMIND_AFTER {
                        reminded = true;
                        remind(&h);
                    }
                    let min = elapsed(&s).map(|ms| ms / MIN);
                    if min != last_min {
                        last_min = min;
                        paint(&h, &s);
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("app gagal dibuat")
        .run(|_, e| {
            // Jendela ditutup bukan berarti app berhenti; keluar cuma lewat menu.
            if let RunEvent::ExitRequested { code: None, api, .. } = e {
                api.prevent_exit();
            }
        });
}
