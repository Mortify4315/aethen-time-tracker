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

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gap {
    pub from: i64,
    pub to: i64,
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
    /// Waktu nggak aktif yang belum diputuskan.
    pub gaps: Vec<Gap>,
    pub queue: Vec<Op>,
    pub rejected: Vec<Rejected>,
    /// Entri sejak kemarin.
    pub log: Vec<Entry>,
    pub sync: Sync,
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
            url: String::new(), key: String::new(), person: String::new(), tasks: vec![], running: None, paused: None, gaps: vec![],
            queue: vec![], rejected: vec![], log: vec![], sync: Sync::default(), idle_min: 15, idle_since: None, last_seen: 0, rev: 0, jambu: false, theme: "grafit".into(), people: vec![], autostart: true,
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
        self.paused = None;
        self.gaps.clear();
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
        self.gaps.clear();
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

    fn no_gap(&self) -> Res {
        if self.gaps.is_empty() { Ok(()) } else { Err("Jawab dulu soal waktu nggak aktif".into()) }
    }

    pub fn start(&mut self, task: String, other: String, now: i64) -> Res {
        self.valid(&task, &other)?;
        self.no_gap()?;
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
        self.no_gap()?;
        if let Some(t) = self.close(now, now) {
            self.paused = Some(Timer { start: now, ..t });
        } else if let Some(t) = self.paused.take() {
            let done = t.done_ms;
            self.open(t, now, done, now);
        }
        Ok(())
    }

    pub fn stop(&mut self, at: Option<i64>, now: i64) -> Res {
        self.no_gap()?;
        if let (Some(at), Some(r)) = (at, &self.running) {
            if at < r.start || at > now {
                return Err("Jamnya harus di antara mulai dan sekarang".into());
            }
        }
        self.close(at.unwrap_or(now), now);
        self.paused = None;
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

    /// keep = hitung semua, cut = buang waktu nggak aktif lalu lanjut, stop = berhenti sejak nggak aktif.
    /// `from` memastikan jawaban dari notifikasi lama tidak kena ke waktu yang lain.
    pub fn gap(&mut self, mode: &str, from: i64, now: i64) -> Res {
        let Some(g) = self.gaps.first().copied().filter(|g| g.from == from) else { return Ok(()) };
        if self.running.is_none() {
            self.gaps.clear();
            return Ok(());
        }
        if mode == "keep" {
            self.gaps.remove(0);
            return Ok(());
        }
        let rest = self.gaps.split_off(1);
        let (seen, idle) = (self.last_seen, self.idle_since);
        let t = self.close(g.from, now);
        if let (Some(t), "cut") = (t, mode) {
            let done = t.done_ms;
            self.open(t, g.to, done, now);
            (self.gaps, self.last_seen, self.idle_since) = (rest, seen, idle);
        }
        Ok(())
    }

    /// Dipanggil tiap menit dan saat user kembali. `idle_from` = sejak kapan tidak ada input; `active` = user ada.
    pub fn check(&mut self, idle_from: Option<i64>, active: bool, now: i64) -> Option<Gap> {
        let (lim, prev) = (self.idle_min * MIN, self.last_seen);
        self.last_seen = now;
        let Some(start) = self.running.as_ref().map(|r| r.start) else {
            self.idle_since = None;
            return None;
        };
        if self.idle_since.is_none() && prev > 0 && now - prev > lim {
            self.idle_since = Some(prev); // laptop tidur atau app ditutup
        }
        if let Some(f) = idle_from.filter(|f| now - f >= lim) {
            self.idle_since.get_or_insert(f);
        }
        if !active {
            return None;
        }
        let g = Gap { from: self.idle_since.take()?.max(start), to: now };
        if g.to - g.from < lim {
            return None;
        }
        if let Some(l) = self.gaps.last_mut().filter(|l| g.from <= l.to) {
            l.to = g.to; // tumpang tindih: satu pertanyaan saja
            return None;
        }
        self.gaps.push(g);
        Some(g)
    }

    pub fn connect(&mut self, key: String, r: Reply, now: i64) -> Res {
        if !self.queue.is_empty() && self.person != r.person {
            return Err(format!("Masih ada catatan {} yang belum terkirim. Tunggu terkirim dulu sebelum ganti orang.", self.person));
        }
        if self.person != r.person {
            (self.running, self.paused) = (None, None);
            self.gaps.clear();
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
                self.gaps.clear();
                self.idle_since = None;
            }
            (Some(e), Some(t)) if t.id == e.id => (t.task_type, t.other, t.note) = (e.task_type, e.other, e.note),
            (Some(e), _) => {
                self.running = Some(Timer { id: e.id, task_type: e.task_type, other: e.other, note: e.note, start: e.start, done_ms: 0 });
                self.paused = None;
                self.gaps.clear();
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

    #[test]
    fn nggak_aktif_potong_hitung_stop() {
        let pergi = || {
            let mut s = mulai();
            s.last_seen = T0 + 20 * MIN;
            assert_eq!(s.check(Some(T0 + 10 * MIN), false, T0 + 20 * MIN), None); // belum 15 menit
            assert_eq!(s.check(Some(T0 + 10 * MIN), false, T0 + 26 * MIN), None); // belum kembali
            let g = s.check(Some(T0 + 10 * MIN), true, T0 + 40 * MIN).unwrap();
            assert_eq!(g, Gap { from: T0 + 10 * MIN, to: T0 + 40 * MIN });
            assert!(s.toggle(T0 + 41 * MIN).is_err());
            s
        };
        let (from, now) = (T0 + 10 * MIN, T0 + 41 * MIN);
        let mut a = pergi();
        a.gap("cut", from, now).unwrap();
        assert_eq!((a.log[0].end, a.log[1].start, a.running.unwrap().done_ms), (Some(from), T0 + 40 * MIN, 10 * MIN));
        let mut b = pergi();
        b.gap("keep", from - 1, now).unwrap();
        assert_eq!(b.gaps.len(), 1); // notifikasi lama diabaikan
        b.gap("keep", from, now).unwrap();
        assert!(b.gaps.is_empty() && b.running.unwrap().start == T0 && b.log.len() == 1);
        let mut c = pergi();
        c.gap("stop", from, now).unwrap();
        assert!(c.running.is_none() && c.log[0].end == Some(from) && c.gaps.is_empty());
    }

    #[test]
    fn sebentar_pergi_tidak_ditanya_dan_laptop_tidur_ditanya() {
        let mut s = mulai();
        assert_eq!(s.check(Some(T0), true, T0 + 14 * MIN), None);
        assert_eq!(s.check(None, true, T0 + 15 * MIN), None);
        assert_eq!(s.check(None, true, T0 + 100 * MIN), Some(Gap { from: T0 + 15 * MIN, to: T0 + 100 * MIN }));
    }

    #[test]
    fn nggak_aktif_tumpang_tindih_digabung() {
        let mut s = mulai();
        assert!(s.check(Some(T0), true, T0 + 20 * MIN).is_some());
        assert_eq!(s.check(Some(T0 + 5 * MIN), true, T0 + 21 * MIN), None);
        assert_eq!(s.gaps, vec![Gap { from: T0, to: T0 + 21 * MIN }]);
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
