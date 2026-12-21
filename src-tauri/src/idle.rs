//! Sejak kapan tidak ada input. Linux: protokol Wayland ext-idle-notify (KDE, Hyprland, Sway).
//! Mac dan Windows belum diisi; di sana baru laptop tidur yang terdeteksi.
use std::sync::atomic::{AtomicI64, Ordering};

static FROM: AtomicI64 = AtomicI64::new(0);

pub fn from() -> Option<i64> {
    Some(FROM.load(Ordering::Relaxed)).filter(|t| *t > 0)
}

#[cfg(target_os = "linux")]
pub use linux::watch;
#[cfg(not(target_os = "linux"))]
pub fn watch(_: impl Fn(i64) + Send + 'static) {}

#[cfg(target_os = "linux")]
mod linux {
    use super::{Ordering, FROM};
    use crate::now;
    use wayland_client::protocol::{wl_registry, wl_seat};
    use wayland_client::{globals::registry_queue_init, globals::GlobalListContents, delegate_noop, Connection, Dispatch, QueueHandle};
    use wayland_protocols::ext::idle_notify::v1::client::{ext_idle_notification_v1 as note, ext_idle_notifier_v1::ExtIdleNotifierV1};

    const AFTER: u32 = 60_000;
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
        idle.get_idle_notification(AFTER, &seat, &qh, ());
        let mut w = Watch(back);
        loop {
            queue.blocking_dispatch(&mut w)?;
        }
    }

    impl<F: Fn(i64) + 'static> Dispatch<note::ExtIdleNotificationV1, ()> for Watch<F> {
        fn event(w: &mut Self, _: &note::ExtIdleNotificationV1, e: note::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
            match e {
                note::Event::Idled => FROM.store(now() - AFTER as i64, Ordering::Relaxed),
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
