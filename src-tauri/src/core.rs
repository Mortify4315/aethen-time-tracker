//! Aturan timer, dipindahkan dari extension/background.js. Tidak menyentuh jaringan, layar, atau jam sistem.
use chrono::{Duration, Local, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MIN: i64 = 60_000;
pub type Res<T = ()> = Result<T, String>;

/// Satu baris di tab Log. end None = masih jalan.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Entry {
    pub id: String,
    pub task_type: String,
    pub other: String,
    pub note: String,
    pub start: i64,
    pub end: Option<i64>,
    pub source: String,
}

/// Perubahan yang belum sampai ke sheet.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Op {
    pub op: String,
    #[serde(flatten)]
    pub entry: Entry,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rejected {
    #[serde(flatten)]
    pub entry: Entry,
    pub error: String,
}

/// Timer yang jalan atau dijeda. `start` = mulai jalan, atau mulai dijeda.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Timer {
    pub id: String,
    pub task_type: String,
    pub other: String,
    pub note: String,
    pub start: i64,
    pub done_ms: i64,
}

/// Balik setelah pergi selama ini: tidak lanjut sendiri, ditanya dulu. Begitu juga kalau sudah ganti hari.
const RESUME_MAX: i64 = 180 * MIN;
/// Aktivitas harus berlanjut selama ini sebelum timer lanjut sendiri. Harus di atas 60 detik (ambang `idle.rs`),
/// supaya mouse yang kesenggol sekali tidak dianggap balik.
const SURE: i64 = 75_000;
/// Jeda antara dua aktivitas yang masih dianggap satu kali balik (mis. dengar audio, klik sesekali).
const PATIENT: i64 = 5 * MIN;

/// Timer sedang dijeda otomatis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Away {
    /// Gerakan terakhir.
    pub from: i64,
    /// Aktivitas pertama setelah pergi, belum pasti user-nya benar-benar balik.
    pub back: Option<i64>,
    /// Pergi terlalu lama: tidak lanjut sendiri, sudah ditanya.
    pub asked: bool,
}

/// Yang perlu diketahui user, hasil `check`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Paused,
    /// Lanjut sendiri; waktu di antaranya tidak dihitung.
    Resumed { from: i64, to: i64 },
    /// Balik setelah lama: mau dilanjut?
    Ask { from: i64 },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sync {
    pub error: String,
    pub at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    /// Alamat Code.gs. Diisi dari config.json saat app dibuka (lihat sheet::config_url).
    pub url: String,
    pub key: String,
    pub person: String,
    pub tasks: Vec<String>,
    pub running: Option<Timer>,
    pub paused: Option<Timer>,
    pub away: Option<Away>,
    /// Waktu nggak aktif yang tidak dihitung, siap jadi entri kalau user menjawab "Hitung semua".
    pub skipped: Vec<Entry>,
    pub queue: Vec<Op>,
    pub rejected: Vec<Rejected>,
    /// Entri sejak kemarin.
    pub log: Vec<Entry>,
    pub sync: Sync,
    /// Jeda otomatis setelah nggak ada gerakan sekian menit. Nama lama `idleMin` (bertanya, bawaan 15) sengaja tidak dibaca.
    #[serde(rename = "pauseMin")]
    pub idle_min: i64,
    pub idle_since: Option<i64>,
    pub last_seen: i64,
    pub rev: u64,
    /// Tema seru-seruan: jambu biji.
    pub jambu: bool,
    /// grafit, hijau, atau putih (lihat ui/app.css).
    pub theme: String,
    /// Nama dan kode akses tim dari config.json, untuk layar pilih nama. Tidak ikut disimpan ke state.json.
    #[serde(skip)]
    pub people: Vec<(String, String)>,
    /// Buka app saat login (diam di tray, tanpa memulai timer).
    pub autostart: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            url: String::new(), key: String::new(), person: String::new(), tasks: vec![], running: None, paused: None, away: None, skipped: vec![],
            queue: vec![], rejected: vec![], log: vec![], sync: Sync::default(), idle_min: 30, idle_since: None, last_seen: 0, rev: 0, jambu: false, theme: "grafit".into(), people: vec![], autostart: true,
        }
    }
}

/// Jawaban Code.gs.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Reply {
    pub ok: bool,
    pub error: String,
    pub person: String,
    pub tasks: Vec<String>,
    pub results: Vec<OpResult>,
    pub running: Option<Entry>,
    recent: Vec<Value>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct OpResult {
    pub op: String,
    pub ok: bool,
    pub error: String,
}

fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
fn new_id(now: i64) -> String {
    let t = Local.timestamp_millis_opt(now).unwrap();
    format!("T{}-{}", t.format("%Y%m%d-%H%M%S"), fastrand::u32(100_000..1_000_000))
}
/// Awal hari kemarin: batas catatan yang diminta ke sheet.
pub fn since(now: i64) -> i64 {
    let d = Local.timestamp_millis_opt(now).unwrap().date_naive() - Duration::days(1);
    Local.from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap()).earliest().map_or(now - 2 * 86_400_000, |t| t.timestamp_millis())
}

pub const THEMES: [(&str, &str); 3] = [("grafit", "Grafit"), ("hijau", "Hijau"), ("putih", "Putih")];

impl State {
    pub fn set_theme(&mut self, name: &str) -> Res {
        if !THEMES.iter().any(|t| t.0 == name) {
            return Err("Tema nggak dikenal".into());
        }
        (self.theme, self.jambu) = (name.into(), false);
        Ok(())
    }

    fn enqueue(&mut self, e: Entry) {
        let op = Op { op: format!("{:032x}", fastrand::u128(..)), entry: e.clone() };
        match self.queue.iter_mut().find(|x| x.entry.id == e.id) {
            Some(q) => *q = op,
            None => self.queue.push(op),
        }
        match self.log.iter_mut().find(|x| x.id == e.id) {
            Some(l) => *l = e,
            None => self.log.push(e),
        }
    }

    fn enqueue_running(&mut self, end: Option<i64>) {
        if let Some(r) = self.running.clone() {
            self.enqueue(Entry { id: r.id, task_type: r.task_type, other: r.other, note: r.note, start: r.start, end, source: "Timer".into() });
        }
    }

    fn open(&mut self, t: Timer, start: i64, done_ms: i64, now: i64) {
        self.running = Some(Timer { id: new_id(start), start, done_ms, ..t });
        (self.paused, self.away) = (None, None);
        self.idle_since = None;
        self.last_seen = now;
        self.enqueue_running(None);
    }

    /// Tutup timer; hasilnya dipakai untuk melanjutkan dengan total yang sama.
    fn close(&mut self, at: i64, now: i64) -> Option<Timer> {
        let r = self.running.as_ref()?;
        let end = at.min(now).max(r.start);
        self.enqueue_running(Some(end));
        let mut r = self.running.take()?;
        r.done_ms += end - r.start;
        self.idle_since = None;
        Some(r)
    }

    fn valid(&self, task: &str, other: &str) -> Res {
        if !self.tasks.iter().any(|t| t == task) {
            return Err("Pilih task dulu".into());
        }
        if task == "Other" && other.trim().is_empty() {
            return Err("Isi dulu kerjaannya apa".into());
        }
        Ok(())
    }

    pub fn start(&mut self, task: String, other: String, now: i64) -> Res {
        self.valid(&task, &other)?;
        let other = if task == "Other" { cut(other.trim(), 200) } else { String::new() };
        // Salah pencet: ganti dalam 1 menit pertama dianggap koreksi, bukan entri baru.
        if let Some(r) = self.running.as_mut().filter(|r| r.done_ms == 0 && now - r.start < MIN) {
            r.task_type = task;
            r.other = other;
            self.enqueue_running(None);
            return Ok(());
        }
        self.close(now, now);
        self.open(Timer { task_type: task, other, ..Timer::default() }, now, 0, now);
        Ok(())
    }

    pub fn toggle(&mut self, now: i64) -> Res {
        if let Some(t) = self.close(now, now) {
            self.paused = Some(Timer { start: now, ..t });
        } else if let Some(t) = self.paused.take() {
            // Dijeda otomatis dan baru balik: hitung sejak balik, bukan sejak tombolnya dipencet.
            let at = self.away.filter(|a| !a.asked).and_then(|a| a.back).filter(|b| now - b <= PATIENT);
            self.resume(t, at.unwrap_or(now), now);
        }
        Ok(())
    }

    /// Lanjutkan timer yang dijeda. Kalau tadi dijeda otomatis, waktu di antaranya disimpan untuk "Hitung semua".
    fn resume(&mut self, t: Timer, at: i64, now: i64) {
        if let Some(a) = self.away.filter(|a| at > a.from) {
            self.skipped.retain(|e| e.start >= since(now));
            self.skipped.push(Entry { id: new_id(a.from), task_type: t.task_type.clone(), other: t.other.clone(), note: t.note.clone(), start: a.from, end: Some(at), source: "Timer".into() });
        }
        let done = t.done_ms;
        self.open(t, at, done, now);
    }

    pub fn stop(&mut self, at: Option<i64>, now: i64) -> Res {
        if let (Some(at), Some(r)) = (at, &self.running) {
            if at < r.start || at > now {
                return Err("Jamnya harus di antara mulai dan sekarang".into());
            }
        }
        self.close(at.unwrap_or(now), now);
        (self.paused, self.away) = (None, None);
        Ok(())
    }

    pub fn note(&mut self, id: &str, note: &str) -> Res {
        if let Some(r) = self.running.as_mut().filter(|r| r.id == id) {
            r.note = cut(note, 500);
            self.enqueue_running(None);
        }
        Ok(())
    }

    pub fn manual(&mut self, e: Entry, now: i64) -> Res {
        self.valid(&e.task_type, &e.other)?;
        let end = e.end.unwrap_or(0);
        if end <= e.start {
            return Err("Jam selesai harus setelah jam mulai".into());
        }
        if end > now {
            return Err("Jam selesai belum lewat".into());
        }
        let other = if e.task_type == "Other" { cut(e.other.trim(), 200) } else { String::new() };
        self.enqueue(Entry { id: new_id(now), other, note: cut(e.note.trim(), 500), source: "Manual".into(), ..e });
        Ok(())
    }

    /// Jawaban soal waktu nggak aktif yang mulai di `from`: `count` = tetap dihitung.
    /// Dicari dari jam mulainya, jadi notifikasi mana pun yang dijawab kena ke waktu yang benar.
    pub fn skip(&mut self, from: i64, count: bool, now: i64) -> Res {
        // Dijawab sebelum timer lanjut: jawabannya sekaligus berarti lanjut.
        if count && self.away.is_some_and(|a| a.from == from) {
            self.toggle(now)?;
        }
        let Some(i) = self.skipped.iter().position(|e| e.start == from) else {
            return if count { Err("Waktu ini sudah dijawab".into()) } else { Ok(()) };
        };
        let e = self.skipped.remove(i);
        if count {
            let ms = e.end.unwrap_or(e.start) - e.start;
            if let Some(t) = self.running.as_mut().or(self.paused.as_mut()).filter(|t| t.done_ms > 0 && t.task_type == e.task_type && t.other == e.other) {
                t.done_ms += ms;
            }
            self.enqueue(e);
        }
        Ok(())
    }

    /// Dipanggil tiap menit, tiap beberapa detik selama dijeda otomatis, dan saat user kembali.
    /// `idle_from` = sejak kapan tidak ada input, None = user ada. `woke` = user baru kembali.
    pub fn check(&mut self, idle_from: Option<i64>, woke: bool, now: i64) -> Option<Event> {
        let prev = std::mem::replace(&mut self.last_seen, now);
        let slept = prev > 0 && now - prev > 3 * MIN; // laptop tidur atau app ditutup
        let active = woke || idle_from.is_none();
        // Nggak aktif sejak kapan. Diam sebelum laptop tidur ikut dihitung, bukan cuma tidurnya.
        let from = [self.idle_since, slept.then_some(prev), idle_from].into_iter().flatten().min().filter(|_| slept || idle_from.is_some());
        self.idle_since = if active { None } else { from };

        if let (Some(r), Some(f)) = (&self.running, from) {
            let f = f.max(r.start);
            if now - f >= self.idle_min * MIN {
                let t = self.close(f, now)?;
                self.paused = Some(Timer { start: f, ..t });
                self.away = Some(Away { from: f, back: active.then_some(now), asked: false });
                self.rev += 1;
                return Some(Event::Paused);
            }
            return None;
        }

        let mut a = self.away.filter(|a| self.paused.is_some() && !a.asked)?;
        if slept || a.back.is_some_and(|b| !active && now - b > PATIENT) {
            a.back = None; // cuma kesenggol
        }
        let back = if active { *a.back.get_or_insert(now) } else { now };
        self.away = Some(a);
        if now - back < SURE {
            return None;
        }
        let day = |t| Local.timestamp_millis_opt(t).unwrap().date_naive();
        if back - a.from > RESUME_MAX || day(back) != day(a.from) {
            self.away = Some(Away { asked: true, ..a });
            return Some(Event::Ask { from: a.from });
        }
        let t = self.paused.take()?;
        self.resume(t, back, now);
        self.rev += 1;
        Some(Event::Resumed { from: a.from, to: back })
    }

    pub fn connect(&mut self, key: String, r: Reply, now: i64) -> Res {
        if !self.queue.is_empty() && self.person != r.person {
            return Err(format!("Masih ada catatan {} yang belum terkirim. Tunggu terkirim dulu sebelum ganti orang.", self.person));
        }
        if self.person != r.person {
            (self.running, self.paused) = (None, None);
            self.away = None;
            self.skipped.clear();
            self.rejected.clear();
        }
        (self.key, self.person, self.tasks) = (key, r.person.clone(), r.tasks.clone());
        self.sync = Sync { error: String::new(), at: now };
        if self.queue.is_empty() {
            self.reconcile(r, now);
        }
        Ok(())
    }

    /// Terapkan jawaban sheet. `rev` = keadaan saat permintaan dikirim.
    pub fn synced(&mut self, r: Reply, rev: u64, now: i64) {
        for x in &r.results {
            // Tidak ketemu berarti sudah diganti versi yang lebih baru.
            if let Some(i) = self.queue.iter().position(|q| q.op == x.op) {
                let q = self.queue.remove(i);
                if !x.ok {
                    self.rejected.push(Rejected { entry: q.entry, error: x.error.clone() });
                }
            }
        }
        self.person = r.person.clone();
        self.tasks = r.tasks.clone();
        self.sync = Sync { error: String::new(), at: now };
        if self.queue.is_empty() && self.rev == rev {
            self.reconcile(r, now);
        }
    }

    /// Sheet jadi acuan kalau tidak ada perubahan lokal (mis. timer dinyalakan atau distop lewat extension).
    fn reconcile(&mut self, r: Reply, now: i64) {
        self.log = r.recent.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
        match (r.running, &mut self.running) {
            (None, None) => {}
            (None, _) => {
                self.running = None;
                self.idle_since = None;
            }
            (Some(e), Some(t)) if t.id == e.id => (t.task_type, t.other, t.note) = (e.task_type, e.other, e.note),
            (Some(e), _) => {
                self.running = Some(Timer { id: e.id, task_type: e.task_type, other: e.other, note: e.note, start: e.start, done_ms: 0 });
                (self.paused, self.away) = (None, None);
                self.idle_since = None;
                self.last_seen = now;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T0: i64 = 1_797_840_000_000;
    fn s() -> State {
        State { key: "k".into(), person: "Ani".into(), tasks: vec!["Audio QC".into(), "Meetings".into(), "Other".into()], ..State::default() }
    }
    fn mulai() -> State {
        let mut s = s();
        s.start("Audio QC".into(), String::new(), T0).unwrap();
        s
    }
    fn balas(v: Value) -> Reply {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn jeda_lanjut_total_tetap() {
        let mut s = mulai();
        s.note(&s.running.clone().unwrap().id, "batch 1").unwrap();
        s.toggle(T0 + 10 * MIN).unwrap();
        assert!(s.running.is_none() && s.paused.as_ref().unwrap().done_ms == 10 * MIN);
        s.toggle(T0 + 30 * MIN).unwrap();
        let r = s.running.clone().unwrap();
        assert_eq!((r.done_ms, r.start, r.note.as_str()), (10 * MIN, T0 + 30 * MIN, "batch 1"));
        assert_eq!(s.log.len(), 2);
        assert_eq!(s.log[0].end, Some(T0 + 10 * MIN));
        s.stop(None, T0 + 40 * MIN).unwrap();
        assert!(s.running.is_none() && s.paused.is_none() && s.log[1].end == Some(T0 + 40 * MIN));
    }

    #[test]
    fn salah_pencet_dikoreksi_dalam_semenit() {
        let mut s = mulai();
        s.start("Meetings".into(), String::new(), T0 + 30_000).unwrap();
        assert_eq!((s.log.len(), s.log[0].task_type.as_str(), s.queue.len()), (1, "Meetings", 1));
        s.start("Audio QC".into(), String::new(), T0 + 5 * MIN).unwrap();
        assert_eq!((s.log.len(), s.log[0].end), (2, Some(T0 + 5 * MIN)));
    }

    #[test]
    fn masukan_salah_ditolak() {
        let mut s = mulai();
        assert!(s.start("Ngarang".into(), String::new(), T0).is_err());
        assert!(s.start("Other".into(), "  ".into(), T0).is_err());
        assert!(s.stop(Some(T0 - 1), T0 + MIN).is_err());
        assert!(s.stop(Some(T0 + 2 * MIN), T0 + MIN).is_err());
        let e = |a, b| Entry { task_type: "Meetings".into(), start: a, end: Some(b), ..Entry::default() };
        assert!(s.manual(e(T0, T0), T0 + MIN).is_err());
        assert!(s.manual(e(T0, T0 + 2 * MIN), T0 + MIN).is_err());
        s.manual(e(T0 - 60 * MIN, T0 - MIN), T0).unwrap();
        assert_eq!(s.log.last().unwrap().source, "Manual");
        assert!(s.running.is_some());
    }

    /// Jalankan jam per detik seperti app asli. `input` = detik-detik ada gerakan; `tidur` = laptop tidur (dari, sampai).
    /// Aturan `idle.rs`: dianggap nggak aktif setelah 60 detik tanpa input, dan `woke` begitu ada input lagi.
    fn jalan(s: &mut State, dari: i64, sampai: i64, input: impl Fn(i64) -> bool, tidur: Option<(i64, i64)>) -> Vec<Event> {
        let (mut last, mut idle, mut out) = (dari, None, vec![]);
        for d in dari..=sampai {
            if tidur.is_some_and(|(a, b)| d > a && d < b) {
                continue;
            }
            let now = T0 + d * 1000;
            if input(d) {
                last = d;
                if let Some(f) = idle.take() {
                    out.extend(s.check(Some(f), true, now));
                }
            } else if d - last >= 60 {
                idle = Some(T0 + last * 1000);
            }
            if d % 60 == 0 || (s.away.is_some() && d % 5 == 0) {
                out.extend(s.check(idle, false, now));
            }
        }
        out
    }
    const M: i64 = 60;
    fn menit(e: &Entry) -> (i64, Option<i64>) {
        ((e.start - T0) / MIN, e.end.map(|t| (t - T0) / MIN))
    }

    #[test]
    fn jeda_sendiri_dan_lanjut_sendiri() {
        let mut s = mulai();
        let e = jalan(&mut s, 0, 120 * M, |d| d <= 10 * M || d >= 100 * M, None);
        assert_eq!(e, [Event::Paused, Event::Resumed { from: T0 + 10 * MIN, to: T0 + 100 * MIN }]);
        assert_eq!(s.log.iter().map(menit).collect::<Vec<_>>(), [(0, Some(10)), (100, None)]);
        assert_eq!((s.running.as_ref().unwrap().done_ms, s.away), (10 * MIN, None));
    }

    #[test]
    fn kesenggol_tidak_dianggap_balik() {
        let mut s = mulai();
        // Bug lama: kesenggol di menit 45 membuat sisanya terhitung.
        let e = jalan(&mut s, 0, 170 * M, |d| d <= 10 * M || d == 45 * M || d == 80 * M || d >= 160 * M, None);
        assert_eq!(e, [Event::Paused, Event::Resumed { from: T0 + 10 * MIN, to: T0 + 160 * MIN }]);
        assert_eq!(s.log.iter().map(menit).collect::<Vec<_>>(), [(0, Some(10)), (160, None)]);
    }

    #[test]
    fn klik_sesekali_tetap_dihitung() {
        let mut s = mulai();
        assert_eq!(jalan(&mut s, 0, 180 * M, |d| d % (25 * M) == 0, None), []); // di bawah 30 menit
        assert_eq!(s.log.len(), 1);
        // Balik lalu cuma klik tiap 2 menit (dengar audio): lanjut sejak klik pertama.
        let mut s = mulai();
        jalan(&mut s, 0, 80 * M, |d| d == 0 || (d >= 60 * M && d % (2 * M) == 0), None);
        assert_eq!(s.running.unwrap().start, T0 + 60 * MIN);
    }

    #[test]
    fn diam_sebelum_laptop_tidur_ikut_dibuang() {
        let mut s = mulai();
        jalan(&mut s, 0, 130 * M, |d| d <= 10 * M || d >= 120 * M, Some((25 * M, 120 * M)));
        assert_eq!(s.log.iter().map(menit).collect::<Vec<_>>(), [(0, Some(10)), (120, None)]);
        // Tidur sebentar: tidak dijeda.
        let mut s = mulai();
        assert_eq!(jalan(&mut s, 0, 40 * M, |d| d <= 10 * M || d >= 30 * M, Some((15 * M, 30 * M))), []);
    }

    #[test]
    fn bangun_sebentar_waktu_tidur_tetap_satu() {
        // Mac bangun sendiri tiap 12 menit tanpa input (idle::from tetap terisi karena layarnya mati).
        let mut s = mulai();
        s.last_seen = T0 + 11 * MIN;
        s.check(Some(T0 + 10 * MIN), false, T0 + 12 * MIN);
        let e: Vec<_> = (2..10).filter_map(|i| s.check(Some(T0 + i * 12 * MIN), false, T0 + i * 12 * MIN)).collect();
        assert_eq!((e, s.log[0].end), (vec![Event::Paused], Some(T0 + 10 * MIN)));
        // Kesenggol lalu tidur lagi: jam baliknya bukan yang lama.
        s.check(None, true, T0 + 125 * MIN);
        s.check(None, false, T0 + 160 * MIN);
        assert_eq!(s.away.unwrap().back, Some(T0 + 160 * MIN));
    }

    #[test]
    fn pergi_lama_atau_ganti_hari_ditanya() {
        let mut s = mulai();
        let e = jalan(&mut s, 0, 230 * M, |d| d <= 10 * M || d >= 200 * M, None);
        assert_eq!(e, [Event::Paused, Event::Ask { from: T0 + 10 * MIN }]);
        assert!(s.running.is_none() && s.paused.is_some());
        s.toggle(T0 + 230 * MIN).unwrap(); // dipencet lama setelah balik: hitung sejak dipencet
        assert_eq!(s.running.unwrap().start, T0 + 230 * MIN);

        let mut s = mulai();
        let malam = since(T0 + 48 * 60 * MIN); // 00:00 berikutnya
        s.last_seen = malam - 40 * MIN;
        s.running.as_mut().unwrap().start = malam - 60 * MIN;
        assert_eq!(s.check(None, true, malam + 10 * MIN), Some(Event::Paused));
        assert_eq!(s.check(None, false, malam + 12 * MIN), Some(Event::Ask { from: malam - 40 * MIN }));
    }

    #[test]
    fn dijeda_sendiri_tidak_dilanjut_otomatis() {
        let mut s = mulai();
        s.toggle(T0 + 5 * MIN).unwrap();
        assert_eq!(jalan(&mut s, 5 * M, 120 * M, |d| d <= 10 * M || d >= 100 * M, None), []);
        assert!(s.running.is_none() && s.away.is_none());
    }

    #[test]
    fn lanjut_manual_dihitung_sejak_balik() {
        let mut s = mulai();
        jalan(&mut s, 0, 100 * M + 30, |d| d <= 10 * M || d >= 100 * M, None);
        s.toggle(T0 + 100 * MIN + 30_000).unwrap();
        assert_eq!((s.running.as_ref().unwrap().start, s.skipped.len()), (T0 + 100 * MIN, 1));
        s.stop(None, T0 + 110 * MIN).unwrap();
        assert!(s.paused.is_none() && s.away.is_none());
    }

    #[test]
    fn hitung_semua_urutan_bebas() {
        let mut s = mulai();
        jalan(&mut s, 0, 210 * M, |d| d <= 10 * M || (100 * M..110 * M).contains(&d) || d >= 200 * M, None);
        assert_eq!(s.skipped.iter().map(menit).collect::<Vec<_>>(), [(10, Some(100)), (109, Some(200))]);
        let (satu, dua) = (s.skipped[0].start, s.skipped[1].start);
        s.skip(dua, true, T0 + 210 * MIN).unwrap(); // yang terbaru dulu
        s.skip(satu, true, T0 + 210 * MIN).unwrap();
        assert!(s.skip(satu, true, T0 + 210 * MIN).is_err() && s.skipped.is_empty());
        let r = s.running.clone().unwrap();
        assert_eq!(r.done_ms + T0 + 210 * MIN - r.start, 210 * MIN); // total penuh
        let mut log = s.log.clone();
        log.sort_by_key(|e| e.start);
        assert!(log.windows(2).all(|w| w[0].end == Some(w[1].start))); // tidak bolong, tidak tumpang tindih

        // Dijawab sebelum timer lanjut: sekaligus lanjut.
        let mut s = mulai();
        jalan(&mut s, 0, 230 * M, |d| d <= 10 * M || d >= 200 * M, None);
        s.skip(T0 + 10 * MIN, true, T0 + 230 * MIN).unwrap();
        assert_eq!(s.log.iter().map(menit).collect::<Vec<_>>(), [(0, Some(10)), (230, None), (10, Some(230))]);
        // "Oke": tidak dihitung.
        let mut s = mulai();
        jalan(&mut s, 0, 110 * M, |d| d <= 10 * M || d >= 100 * M, None);
        s.skip(T0 + 10 * MIN, false, T0 + 110 * MIN).unwrap();
        assert!(s.skipped.is_empty() && s.log.len() == 2);
    }

    #[test]
    fn state_lama_terbaca() {
        let s: State = serde_json::from_str(r#"{"person":"Ani","gaps":[{"from":1,"to":2}],"idleMin":15}"#).unwrap();
        assert_eq!((s.person.as_str(), s.idle_min), ("Ani", 30));
    }

    #[test]
    fn sinkron_tidak_menimpa_perubahan_baru() {
        let mut s = mulai();
        let (op, rev) = (s.queue[0].op.clone(), s.rev);
        let id = s.running.clone().unwrap().id;
        s.rev += 1;
        s.note(&id, "ketikan baru").unwrap();
        s.synced(balas(serde_json::json!({"ok":true,"person":"Ani","tasks":["Audio QC"],"results":[{"op":op,"ok":true}],"running":null,"recent":[]})), rev, T0);
        assert_eq!((s.queue.len(), s.running.unwrap().note.as_str()), (1, "ketikan baru"));
    }

    #[test]
    fn timer_dari_extension_diikuti() {
        let mut s = s();
        let e = serde_json::json!({"id":"T20261221-160900-123456","taskType":"Meetings","other":"","note":"x","start":T0,"end":null,"source":"Timer"});
        s.synced(balas(serde_json::json!({"ok":true,"person":"Ani","tasks":["Meetings"],"running":e,"recent":[e]})), 0, T0 + MIN);
        assert_eq!((s.running.as_ref().unwrap().start, s.log.len()), (T0, 1));
        s.synced(balas(serde_json::json!({"ok":true,"person":"Ani","tasks":["Meetings"],"running":null,"recent":[]})), 0, T0 + MIN);
        assert!(s.running.is_none());
    }

    #[test]
    fn ditolak_sheet_disimpan_dan_ganti_orang_ditahan() {
        let mut s = mulai();
        let r = || balas(serde_json::json!({"ok":true,"person":"Budi","tasks":[]}));
        assert!(s.connect("k2".into(), r(), T0).is_err());
        let op = s.queue[0].op.clone();
        s.synced(balas(serde_json::json!({"ok":true,"person":"Ani","results":[{"op":op,"ok":false,"error":"ID salah"}]})), 0, T0);
        assert_eq!((s.rejected.len(), s.queue.len()), (1, 0));
        s.connect("k2".into(), r(), T0).unwrap();
        assert!(s.person == "Budi" && s.rejected.is_empty());
    }

    #[test]
    fn id_cocok_dengan_code_gs() {
        let id = new_id(T0);
        assert!(id.len() == 23 && id.starts_with('T') && id.as_bytes()[9] == b'-' && id.as_bytes()[16] == b'-');
        assert!(since(T0) <= T0 - 24 * 60 * MIN && since(T0) > T0 - 49 * 60 * MIN);
    }
}
