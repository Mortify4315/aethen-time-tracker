//! Sejak kapan tidak ada input. Linux: protokol Wayland ext-idle-notify (KDE, Hyprland, Sway).
//! Mac dan Windows: tanya sistem tiap 5 detik sudah berapa lama tanpa keyboard dan mouse.
//! Video atau meeting yang menahan layar tetap nyala dianggap ada aktivitas. Di Linux itu sudah diurus Wayland.
use std::sync::atomic::{AtomicI64, Ordering};

static FROM: AtomicI64 = AtomicI64::new(0);

pub fn from() -> Option<i64> {
    Some(FROM.load(Ordering::Relaxed)).filter(|t| *t > 0)
}

#[cfg(target_os = "linux")]
pub use linux::watch;
#[cfg(not(target_os = "linux"))]
pub use poll::watch;

/// Ambang nggak aktif. Lebih pendek dari ini dianggap masih di depan laptop.
const AFTER: i64 = 60_000;

/// Aturan Mac dan Windows, dipisah supaya bisa dites di Linux.
#[cfg(any(not(target_os = "linux"), test))]
#[derive(Default)]
struct Poll {
    from: Option<i64>,
    busy_at: i64,
}
#[cfg(any(not(target_os = "linux"), test))]
impl Poll {
    /// `quiet` = lama tanpa input, `busy` = layar ditahan nyala, `dark` = layar mati. Hasilnya: nggak aktif sejak kapan.
    fn step(&mut self, now: i64, quiet: i64, busy: bool, dark: bool) -> Option<i64> {
        // Video yang mulai sendiri waktu orangnya sudah pergi bukan tanda dia balik.
        if busy && self.from.is_none() {
            self.busy_at = now;
        }
        let last = (now - quiet).max(self.busy_at);
        if dark && self.from.is_some() {
            return self.from; // Mac bangun sebentar sendiri waktu tidur
        }
        self.from = (now - last >= AFTER).then(|| self.from.unwrap_or(last));
        self.from
    }
}

#[cfg(not(target_os = "linux"))]
mod poll {
    use super::{os, Ordering, Poll, FROM};
    use std::time::Duration;

    /// `back(sejak)` dipanggil saat user kembali.
    pub fn watch(back: impl Fn(i64) + Send + 'static) {
        std::thread::spawn(move || {
            let mut p = Poll::default();
            loop {
                // Gagal membaca: jangan mengubah apa pun, daripada menjeda orang yang sedang kerja.
                if let Some(quiet) = os::quiet_ms() {
                    let from = p.step(crate::now(), quiet, os::busy(), os::dark()).unwrap_or(0);
                    let old = FROM.swap(from, Ordering::Relaxed);
                    if old > 0 && from == 0 {
                        back(old);
                    }
                }
                std::thread::sleep(Duration::from_secs(5));
            }
        });
    }
}

#[cfg(target_os = "macos")]
mod os {
    use std::ffi::{c_char, c_void};
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, event: u32) -> f64;
        fn CGMainDisplayID() -> u32;
        fn CGDisplayIsAsleep(display: u32) -> u32;
    }
    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IOPMCopyAssertionsStatus(out: *mut *const c_void) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFStringCreateWithCString(alloc: *const c_void, s: *const c_char, encoding: u32) -> *const c_void;
        fn CFDictionaryGetValue(dict: *const c_void, key: *const c_void) -> *const c_void;
        fn CFNumberGetValue(n: *const c_void, kind: isize, out: *mut c_void) -> u8;
        fn CFRelease(x: *const c_void);
    }

    pub fn quiet_ms() -> Option<i64> {
        // HIDSystemState (1): input dari perangkat sungguhan, bukan yang dibuat app. ~0 = jenis input apa pun.
        let s = unsafe { CGEventSourceSecondsSinceLastEventType(1, !0) };
        (s.is_finite() && s >= 0.0).then_some((s * 1000.0) as i64)
    }
    pub fn dark() -> bool {
        unsafe { CGDisplayIsAsleep(CGMainDisplayID()) != 0 }
    }
    /// Ada app yang menahan layar nyala: video, meeting, presentasi.
    pub fn busy() -> bool {
        const UTF8: u32 = 0x0800_0100;
        const SINT32: isize = 3;
        unsafe {
            let mut dict = std::ptr::null();
            if IOPMCopyAssertionsStatus(&mut dict) != 0 || dict.is_null() {
                return false;
            }
            let mut level = 0i32;
            let key = CFStringCreateWithCString(std::ptr::null(), c"PreventUserIdleDisplaySleep".as_ptr(), UTF8);
            if !key.is_null() {
                let n = CFDictionaryGetValue(dict, key);
                if !n.is_null() {
                    CFNumberGetValue(n, SINT32, (&raw mut level).cast());
                }
                CFRelease(key);
            }
            CFRelease(dict);
            level > 0
        }
    }
}

#[cfg(windows)]
mod os {
    #[repr(C)]
    struct LastInput {
        size: u32,
        time: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetLastInputInfo(info: *mut LastInput) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTickCount() -> u32;
    }
    #[link(name = "powrprof")]
    extern "system" {
        fn CallNtPowerInformation(level: i32, input: *const u8, in_len: u32, out: *mut u32, out_len: u32) -> i32;
    }

    pub fn quiet_ms() -> Option<i64> {
        let mut i = LastInput { size: size_of::<LastInput>() as u32, time: 0 };
        if unsafe { GetLastInputInfo(&mut i) } == 0 {
            return None;
        }
        // Keduanya berputar ke nol tiap 49,7 hari. Input bisa tercatat sedikit di depan jam: itu 0, bukan 49 hari.
        Some((unsafe { GetTickCount() }.wrapping_sub(i.time) as i32).max(0) as i64)
    }
    pub fn dark() -> bool {
        false
    }
    /// Ada app yang menahan layar nyala: video, meeting, presentasi.
    pub fn busy() -> bool {
        const SYSTEM_EXECUTION_STATE: i32 = 16;
        const DISPLAY_REQUIRED: u32 = 2;
        let mut state = 0u32;
        unsafe { CallNtPowerInformation(SYSTEM_EXECUTION_STATE, std::ptr::null(), 0, &mut state, 4) == 0 && state & DISPLAY_REQUIRED != 0 }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{Ordering, AFTER, FROM};
    use crate::now;
    use wayland_client::protocol::{wl_registry, wl_seat};
    use wayland_client::{globals::registry_queue_init, globals::GlobalListContents, delegate_noop, Connection, Dispatch, QueueHandle};
    use wayland_protocols::ext::idle_notify::v1::client::{ext_idle_notification_v1 as note, ext_idle_notifier_v1::ExtIdleNotifierV1};

    struct Watch<F>(F);

    /// `back(sejak)` dipanggil saat user kembali.
    pub fn watch(back: impl Fn(i64) + Send + 'static) {
        std::thread::spawn(move || {
            if let Err(e) = run(back) {
                eprintln!("deteksi nggak aktif mati: {e}");
            }
        });
    }

    fn run<F: Fn(i64) + 'static>(back: F) -> Result<(), Box<dyn std::error::Error>> {
        let conn = Connection::connect_to_env()?;
        let (globals, mut queue) = registry_queue_init::<Watch<F>>(&conn)?;
        let qh = queue.handle();
        let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=1, ())?;
        let idle: ExtIdleNotifierV1 = globals.bind(&qh, 1..=1, ())?;
        idle.get_idle_notification(AFTER as u32, &seat, &qh, ());
        let mut w = Watch(back);
        loop {
            queue.blocking_dispatch(&mut w)?;
        }
    }

    impl<F: Fn(i64) + 'static> Dispatch<note::ExtIdleNotificationV1, ()> for Watch<F> {
        fn event(w: &mut Self, _: &note::ExtIdleNotificationV1, e: note::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
            match e {
                note::Event::Idled => FROM.store(now() - AFTER, Ordering::Relaxed),
                note::Event::Resumed => {
                    let from = FROM.swap(0, Ordering::Relaxed);
                    if from > 0 {
                        (w.0)(from);
                    }
                }
                _ => {}
            }
        }
    }
    impl<F: 'static> Dispatch<wl_registry::WlRegistry, GlobalListContents> for Watch<F> {
        fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
    }
    delegate_noop!(@<F: 'static> Watch<F>: ignore wl_seat::WlSeat);
    delegate_noop!(@<F: 'static> Watch<F>: ExtIdleNotifierV1);
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: i64 = 1000;

    #[test]
    fn diam_lalu_balik() {
        let mut p = Poll::default();
        assert_eq!(p.step(1000 * S, 59 * S, false, false), None);
        assert_eq!(p.step(1005 * S, 64 * S, false, false), Some(941 * S));
        assert_eq!(p.step(2000 * S, 1059 * S, false, false), Some(941 * S));
        assert_eq!(p.step(2005 * S, S, false, false), None);
    }

    #[test]
    fn meeting_dihitung_aktif_dan_diam_mulai_setelahnya() {
        let mut p = Poll::default();
        for t in (0..3600).step_by(5) {
            assert_eq!(p.step((10_000 + t) * S, t * S, true, false), None);
        }
        // Meeting selesai: diam dihitung dari situ, bukan dari gerakan terakhir sejam lalu.
        assert_eq!(p.step(13_600 * S, 3600 * S, false, false), None);
        assert_eq!(p.step(13_660 * S, 3660 * S, false, false), Some(13_595 * S));
        assert_eq!(p.step(13_700 * S, 3700 * S, true, false), Some(13_595 * S)); // video jalan sendiri
    }

    #[test]
    fn bangun_sebentar_layar_mati() {
        let mut p = Poll::default();
        p.step(1000 * S, 100 * S, false, false);
        assert_eq!(p.step(5000 * S, 2 * S, false, true), Some(900 * S));
        assert_eq!(p.step(5005 * S, 2 * S, false, false), None);
    }

    /// Di Mac dan Windows (Actions): sistemnya benar-benar menjawab, dan app yang menahan layar nyala kelihatan.
    #[cfg(not(target_os = "linux"))]
    #[test]
    fn membaca_sistem_asli() {
        let wait = || std::thread::sleep(std::time::Duration::from_secs(2));
        let a = os::quiet_ms().expect("lama tanpa input tidak terbaca");
        wait();
        let b = os::quiet_ms().unwrap();
        println!("tanpa input {a} lalu {b} ms, layar mati {}, layar ditahan {}", os::dark(), os::busy());
        assert!(a >= 0 && (b < a || (1500..10_000).contains(&(b - a))));
        #[cfg(target_os = "macos")]
        {
            let mut c = std::process::Command::new("caffeinate").arg("-d").spawn().unwrap();
            wait();
            let busy = os::busy();
            c.kill().unwrap();
            c.wait().unwrap();
            assert!(busy, "caffeinate tidak kelihatan");
        }
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            extern "system" {
                fn SetThreadExecutionState(flags: u32) -> u32;
            }
            unsafe { SetThreadExecutionState(0x8000_0002) };
            wait();
            assert!(os::busy(), "permintaan layar nyala tidak kelihatan");
        }
    }
}
