//! Update otomatis dari GitHub Releases. Repo-nya publik, jadi tanpa akun dan tanpa token.
//! App mengunduh paket untuk OS-nya, mengecek app barunya bisa jalan, menukar dirinya
//! sendiri, lalu menyala ulang. Data dan timer ada di folder data, jadi tidak tersentuh.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tauri::{AppHandle, Manager};

const REPO: &str = "Mortify4315/aethen-time-tracker";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// App baru dicek dengan argumen ini sebelum dipasang: cetak versi, lalu keluar.
/// Jangan dihapus: versi lama memakainya untuk mengecek versi baru.
pub const PRINT_VERSION: &str = "--versi";
/// App yang dinyalakan ulang menunggu sebentar sampai app lama selesai keluar.
pub const AFTER_UPDATE: &str = "--setelah-update";
const EVERY: i64 = 6 * 3600 * 1000;
const RETRY: i64 = 3600 * 1000;

/// Nama paket di Releases, dan isinya yang dipasang.
#[cfg(target_os = "linux")]
const PACKAGE: (&str, &str) = ("aethen-time-tracker-fedora.tar.gz", "aethen-time-tracker");
#[cfg(target_os = "macos")]
const PACKAGE: (&str, &str) = ("aethen-time-tracker-mac.zip", "Aethen Time Tracker.app");
#[cfg(windows)]
const PACKAGE: (&str, &str) = ("aethen-time-tracker-windows.zip", "aethen-time-tracker.exe");

type R<T = ()> = Result<T, String>;

fn err(what: &str) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{what}: {e}")
}

/// Cek 20 detik setelah nyala, lalu tiap 6 jam. `AETHEN_UPDATE_URL` (khusus tes) mengganti
/// alamat GitHub dengan server tes yang isinya meniru GitHub.
pub fn watch(app: AppHandle) {
    let base = std::env::var("AETHEN_UPDATE_URL").ok();
    std::thread::spawn(move || {
        if let Ok(t) = target() {
            cleanup(&t);
        }
        std::thread::sleep(Duration::from_secs(if base.is_some() { 2 } else { 20 }));
        loop {
            let wait = match check(&app, base.as_deref()) {
                Ok(()) => EVERY,
                Err(e) => {
                    eprintln!("update: {e}");
                    RETRY
                }
            };
            // Jam dinding, bukan jam monoton: laptop yang habis tidur langsung dicek.
            let due = crate::now() + wait;
            while crate::now() < due {
                std::thread::sleep(Duration::from_secs(30));
            }
        }
    });
}

fn check(app: &AppHandle, base: Option<&str>) -> R {
    let target = target()?;
    cleanup(&target);
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(600))).build().into();
    let api = base.unwrap_or("https://api.github.com");
    let body = agent
        .get(format!("{api}/repos/{REPO}/releases/latest"))
        .header("User-Agent", "aethen-time-tracker")
        .header("Accept", "application/vnd.github+json")
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| format!("cek rilis terbaru: {e}"))?;
    let tag = serde_json::from_str::<serde_json::Value>(&body).ok().and_then(|v| v["tag_name"].as_str().map(str::to_owned)).ok_or("cek rilis terbaru: tag tidak ada")?;
    if !newer(&tag, VERSION) {
        return Ok(());
    }
    eprintln!("update: {VERSION} -> {tag}");

    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("update");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(err("folder update"))?;
    let file = dir.join(PACKAGE.0);
    let web = base.unwrap_or("https://github.com");
    let mut res = agent.get(format!("{web}/{REPO}/releases/download/{tag}/{}", PACKAGE.0)).header("User-Agent", "aethen-time-tracker").call().map_err(|e| format!("unduh: {e}"))?;
    let mut out = std::fs::File::create(&file).map_err(err("unduh"))?;
    std::io::copy(&mut res.body_mut().with_config().limit(200 << 20).reader(), &mut out).map_err(err("unduh"))?;
    drop(out);
    extract(&file, &dir)?;
    let new = dir.join("Aethen Time Tracker").join(PACKAGE.1);
    let got = run_version(&new)?;
    if got != tag.trim_start_matches('v') {
        return Err(format!("app baru menyebut versinya '{got}', bukan {tag}"));
    }

    // Jangan menutup jendela yang sedang dipakai.
    while app.get_webview_window("popup").is_some_and(|w| w.is_visible().unwrap_or(false)) {
        std::thread::sleep(Duration::from_secs(5));
    }
    swap(&new, &target)?;
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("update: {tag} terpasang, menyala ulang");
    relaunch(&target).map_err(err("menyala ulang"))?;
    app.exit(0);
    Ok(())
}

/// Yang ditukar: file app (Linux, Windows) atau bundel .app (Mac).
fn target() -> R<PathBuf> {
    let exe = std::env::current_exe().map_err(err("lokasi app"))?;
    // Linux menambahkan ini kalau filenya sudah diganti selagi app jalan.
    let exe = PathBuf::from(exe.to_string_lossy().trim_end_matches(" (deleted)"));
    if cfg!(target_os = "macos") {
        let bundle = exe.ancestors().nth(3).ok_or("lokasi app")?;
        if bundle.extension().is_none_or(|e| e != "app") {
            return Err(format!("{} bukan dari dalam .app", exe.display()));
        }
        return Ok(bundle.to_path_buf());
    }
    Ok(exe)
}

fn sibling(target: &Path, ext: &str) -> PathBuf {
    target.with_extension(ext)
}

/// Sisa update sebelumnya. Di Windows app lama baru bisa dihapus setelah dia keluar.
fn cleanup(target: &Path) {
    for ext in ["lama", "baru"] {
        let p = sibling(target, ext);
        let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
    }
}

fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // tanpa jendela konsol
    c
}

fn run(c: &mut Command, what: &str) -> R {
    let o = c.output().map_err(err(what))?;
    if o.status.success() {
        return Ok(());
    }
    Err(format!("{what}: {} {}", o.status, String::from_utf8_lossy(&o.stderr).trim()))
}

fn extract(file: &Path, dir: &Path) -> R {
    #[cfg(target_os = "linux")]
    let mut c = command("tar");
    #[cfg(target_os = "linux")]
    c.arg("-xzf").arg(file).arg("-C").arg(dir);
    #[cfg(target_os = "macos")]
    let mut c = command("ditto");
    #[cfg(target_os = "macos")]
    c.arg("-x").arg("-k").arg(file).arg(dir);
    // tar bawaan Windows (bukan tar Git yang mungkin lebih dulu di PATH) bisa membuka zip.
    #[cfg(windows)]
    let mut c = command(Path::new(&std::env::var("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\tar.exe"));
    #[cfg(windows)]
    c.arg("-xf").arg(file).arg("-C").arg(dir);
    run(&mut c, "buka paket")
}

fn run_version(new: &Path) -> R<String> {
    let exe = if cfg!(target_os = "macos") { new.join("Contents/MacOS/aethen-time-tracker") } else { new.to_path_buf() };
    let o = command(&exe).arg(PRINT_VERSION).output().map_err(err("cek app baru"))?;
    if !o.status.success() {
        return Err(format!("cek app baru: {}", o.status));
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned())
}

/// Salin dulu ke sebelahnya, baru tukar nama. Gagal di tengah: yang lama dikembalikan.
fn swap(new: &Path, target: &Path) -> R {
    let (baru, lama) = (sibling(target, "baru"), sibling(target, "lama"));
    cleanup(target);
    #[cfg(target_os = "macos")]
    run(command("ditto").arg(new).arg(&baru), "salin app baru")?;
    #[cfg(not(target_os = "macos"))]
    std::fs::copy(new, &baru).map_err(err("salin app baru"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if !cfg!(target_os = "macos") {
            std::fs::set_permissions(&baru, std::fs::Permissions::from_mode(0o755)).map_err(err("izin app baru"))?;
        }
    }
    // Windows mengizinkan app yang sedang jalan diganti namanya, tapi tidak ditimpa.
    std::fs::rename(target, &lama).map_err(err("pindahkan app lama"))?;
    if let Err(e) = std::fs::rename(&baru, target) {
        let _ = std::fs::rename(&lama, target);
        return Err(format!("pasang app baru: {e}"));
    }
    Ok(())
}

fn relaunch(target: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    command("open").arg("-n").arg(target).args(["--args", AFTER_UPDATE]).spawn()?;
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        if std::env::var_os("INVOCATION_ID").is_some() {
            // Di dalam service systemd semua proses ikut dimatikan saat app lama keluar,
            // jadi app baru dijalankan sebagai service tersendiri.
            let unit = format!("--unit=aethen-timer-{}", crate::now() / 1000);
            let s = command("systemd-run").args(["--user", "--quiet", "--collect", &unit]).arg(target).arg(AFTER_UPDATE).status()?;
            if !s.success() {
                return Err(std::io::Error::other(format!("systemd-run: {s}")));
            }
        } else {
            command(target).arg(AFTER_UPDATE).process_group(0).spawn()?;
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
        Command::new(target).arg(AFTER_UPDATE).creation_flags(0x0000_0008 | 0x0000_0200).spawn()?;
    }
    Ok(())
}

fn parts(v: &str) -> Vec<u64> {
    v.trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

fn newer(tag: &str, current: &str) -> bool {
    parts(tag) > parts(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("v0.1.4", "0.1.3"));
        assert!(newer("v0.1.10", "0.1.9"));
        assert!(newer("v0.2", "0.1.9"));
        assert!(newer("v1.0.0", "0.9.9"));
        assert!(!newer("v0.1.3", "0.1.3"));
        assert!(!newer("v0.1.2", "0.1.3"));
    }
}
