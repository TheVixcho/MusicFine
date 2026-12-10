//! yt-dlp integrado: MusicFine trae su propia copia en ~/.local/share/MusicFine/bin (se descarga sola
//! la primera vez y se actualiza en segundo plano como mucho una vez al día). Esa carpeta se antepone
//! al PATH, así que tanto la búsqueda como mpv (ytdl_hook) usan esta copia sin instalar nada.
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Checking,
    Downloading,
    Ready { version: String, bundled: bool },
    Failed(String),
}

static STATE: Mutex<State> = Mutex::new(State::Checking);

const UPDATE_EVERY: Duration = Duration::from_secs(24 * 3600);

pub fn bin_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("MusicFine").join("bin")
}

fn exe_name() -> &'static str {
    if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" }
}

fn bundled() -> PathBuf {
    bin_dir().join(exe_name())
}

/// Binario oficial autónomo para esta plataforma (no necesita Python).
fn asset() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "aarch64") => "yt-dlp_linux_aarch64",
        ("linux", _) => "yt-dlp_linux",
        ("macos", _) => "yt-dlp_macos",
        ("windows", _) => "yt-dlp.exe",
        _ => "yt-dlp",
    }
}

/// Antepone la carpeta de MusicFine al PATH. Llamar al principio de `main`, antes de crear hilos.
pub fn init_path() {
    let dir = bin_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut paths = vec![dir];
    if let Some(old) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&old));
    }
    if let Ok(joined) = std::env::join_paths(paths) {
        std::env::set_var("PATH", joined);
    }
}

pub fn state() -> State {
    STATE.lock().unwrap().clone()
}

pub fn ready() -> bool {
    matches!(state(), State::Ready { .. })
}

fn set(s: State) {
    *STATE.lock().unwrap() = s;
}

fn version_of(bin: &std::path::Path) -> Option<String> {
    let out = Command::new(bin).arg("--version").output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Comprueba / descarga / actualiza en segundo plano (`auto_update`: actualizar como mucho 1 vez al día).
pub fn start(auto_update: bool) {
    std::thread::spawn(move || {
        let own = bundled();
        if let Some(v) = version_of(&own) {
            set(State::Ready { version: v, bundled: true });
            if auto_update { maybe_update(&own, false); }
            return;
        }
        // Sin copia propia: se descarga una (aunque haya otra en el sistema, así siempre está al día).
        set(State::Downloading);
        match download(&own) {
            Ok(v) => set(State::Ready { version: v, bundled: true }),
            Err(e) => match version_of(std::path::Path::new("yt-dlp")) {
                Some(v) => set(State::Ready { version: v, bundled: false }),
                None => set(State::Failed(e)),
            },
        }
    });
}

pub fn retry() {
    set(State::Checking);
    start(false);
}

/// Actualiza ya (botón de Ajustes), sin esperar al intervalo diario.
pub fn update_now() {
    let own = bundled();
    if !own.exists() {
        return retry();
    }
    set(State::Checking);
    std::thread::spawn(move || {
        maybe_update(&own, true);
        if let Some(v) = version_of(&own) {
            set(State::Ready { version: v, bundled: true });
        } else {
            set(State::Failed("yt-dlp dejó de funcionar tras actualizar".into()));
        }
    });
}

fn download(dst: &std::path::Path) -> Result<String, String> {
    let url = format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{}", asset());
    let tmp = dst.with_extension("part");
    let ok = Command::new("curl")
        .args(["-fsSL", "--retry", "2", "--max-time", "180", "-o"])
        .arg(&tmp)
        .arg(&url)
        .status()
        .map_err(|_| "No se pudo descargar yt-dlp: falta curl".to_string())?
        .success();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        return Err("No se pudo descargar yt-dlp (¿sin conexión?)".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
    }
    let v = version_of(&tmp).ok_or_else(|| {
        let _ = std::fs::remove_file(&tmp);
        "La copia descargada de yt-dlp no funciona".to_string()
    })?;
    std::fs::rename(&tmp, dst).map_err(|e| e.to_string())?;
    touch_stamp();
    Ok(v)
}

fn stamp() -> PathBuf {
    bin_dir().join(".last-update")
}

fn touch_stamp() {
    let _ = std::fs::write(stamp(), b"");
}

/// YouTube cambia a menudo y un yt-dlp viejo deja de funcionar: se actualiza una vez al día.
fn maybe_update(bin: &std::path::Path, force: bool) {
    let fresh = std::fs::metadata(stamp())
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .map_or(false, |age| age < UPDATE_EVERY);
    if fresh && !force {
        return;
    }
    let ok = Command::new(bin).args(["-U", "--no-warnings"]).output().map(|o| o.status.success()).unwrap_or(false);
    if ok {
        touch_stamp();
        if let Some(v) = version_of(bin) {
            set(State::Ready { version: v, bundled: true });
        }
    }
}
