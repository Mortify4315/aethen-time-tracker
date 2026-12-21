//! Kirim ke Code.gs dan simpan keadaan di laptop.
use crate::core::{since, Op, Reply, Res, State};
use serde::Deserialize;
use std::{fs, io::Write, path::Path, time::Duration};

pub fn call(url: &str, key: &str, ops: &[Op], now: i64) -> Res<Reply> {
    if url.is_empty() {
        return Err("File config belum dipasang. Minta agent lo memasangnya lagi, lihat README.".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(45))).http_status_as_error(false).build().into();
    let body = serde_json::json!({ "key": key, "ops": ops, "since": since(now) }).to_string();
    let text = agent
        .post(url)
        .header("Content-Type", "text/plain;charset=utf-8")
        .send(body)
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| {
            eprintln!("sinkron: {e}");
            "Belum nyambung, nanti dicoba lagi".to_string()
        })?;
    let r: Reply = serde_json::from_str(&text).map_err(|_| "Balasan sheet nggak terbaca, nanti dicoba lagi".to_string())?;
    if r.ok { Ok(r) } else { Err(r.error) }
}

/// config.json: file dari Drive tim yang dipasang install script.
/// Repo-nya publik, jadi alamat sheet dan kode akses tidak boleh ada di kode.
#[derive(Deserialize)]
pub struct Config {
    pub url: String,
    /// Nama → kode akses. Urut abjad di layar pilih nama.
    #[serde(default)]
    pub people: std::collections::BTreeMap<String, String>,
}

pub fn config(path: &Path) -> Option<Config> {
    let text = fs::read(path).ok()?;
    let mut c: Config = serde_json::from_slice(&text).map_err(|e| eprintln!("config.json rusak: {e}")).ok()?;
    c.url = c.url.trim().to_string();
    c.url.starts_with("http").then_some(c)
}

pub fn load(path: &Path) -> State {
    let Ok(text) = fs::read(path) else { return State::default() };
    serde_json::from_slice(&text).unwrap_or_else(|e| {
        // Jangan ditimpa: mungkin ada catatan yang belum terkirim.
        eprintln!("state.json rusak: {e}");
        let _ = fs::rename(path, path.with_extension(format!("rusak-{}.json", fastrand::u32(..))));
        State::default()
    })
}

/// Tulis ke file sementara dulu, supaya mati lampu tidak meninggalkan file setengah jadi. Isinya termasuk kode akses.
pub fn save(path: &Path, s: &State) -> Res {
    let tmp = path.with_extension("tmp");
    let write = || -> std::io::Result<()> {
        let mut o = fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let mut f = o.open(&tmp)?;
        f.write_all(&serde_json::to_vec(s)?)?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    };
    write().map_err(|e| format!("Gagal menyimpan di laptop: {e}"))
}
