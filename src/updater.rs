//! Actualización automática desde los Releases de GitHub.
//! Busca el último release, compara versiones y, si el usuario acepta, descarga el binario,
//! verifica su SHA-256 (si el release lo publica) y reemplaza el ejecutable actual.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// Repositorio de GitHub donde se publican los releases.
pub const REPO: &str = "TheVixcho/MusicFine";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub name: String,
    pub notes: String,
    pub page: String,
    pub asset_url: Option<String>,
    pub sha_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release),
    /// Instalada: hay que reiniciar para usarla.
    Installed(String),
    Failed(String),
}

static STATE: Mutex<State> = Mutex::new(State::Idle);

pub fn state() -> State {
    STATE.lock().unwrap().clone()
}
fn set(s: State) {
    *STATE.lock().unwrap() = s;
}

/// Nombre del binario publicado para esta plataforma (lo genera el workflow de release).
pub fn asset_name() -> String {
    format!("musicfine-{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// "v1.2.3" / "1.2.3-beta" → (1, 2, 3).
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let core = v.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|x| x.parse::<u64>().ok());
    Some((it.next()??, it.next().flatten().unwrap_or(0), it.next().flatten().unwrap_or(0)))
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    match (parse_version(remote), parse_version(local)) {
        (Some(r), Some(l)) => r > l,
        _ => false,
    }
}

fn curl() -> Command {
    let mut c = Command::new("curl");
    c.args(["-fsSL", "--retry", "2", "--max-time", "300", "-A", "MusicFine-updater"]);
    c
}

pub fn check() {
    if matches!(state(), State::Checking | State::Downloading(_)) {
        return;
    }
    set(State::Checking);
    std::thread::spawn(|| set(match fetch_latest() {
        Ok(Some(r)) => State::Available(r),
        Ok(None) => State::UpToDate,
        Err(e) => State::Failed(e),
    }));
}

fn fetch_latest() -> Result<Option<Release>, String> {
    let out = curl()
        .args(["-H", "Accept: application/vnd.github+json"])
        .arg(format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .output()
        .map_err(|_| "No se pudo buscar actualizaciones: falta curl".to_string())?;
    if !out.status.success() {
        return Err("No se pudo contactar con GitHub (¿sin conexión o aún no hay releases?)".into());
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("Respuesta de GitHub no válida: {e}"))?;
    let tag = v["tag_name"].as_str().unwrap_or_default().to_string();
    if !is_newer(&tag, VERSION) {
        return Ok(None);
    }
    let asset = asset_name();
    let find = |name: &str| {
        v["assets"].as_array().and_then(|a| {
            a.iter().find(|x| x["name"].as_str() == Some(name)).and_then(|x| x["browser_download_url"].as_str()).map(String::from)
        })
    };
    Ok(Some(Release {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        name: v["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&tag).to_string(),
        notes: v["body"].as_str().unwrap_or_default().to_string(),
        page: v["html_url"].as_str().unwrap_or_default().to_string(),
        asset_url: find(&asset),
        sha_url: find(&format!("{asset}.sha256")),
    }))
}

pub fn install(rel: Release) {
    if matches!(state(), State::Downloading(_)) {
        return;
    }
    set(State::Downloading(rel.clone()));
    std::thread::spawn(move || set(match do_install(&rel) {
        Ok(()) => State::Installed(rel.version.clone()),
        Err(e) => State::Failed(e),
    }));
}

fn do_install(rel: &Release) -> Result<(), String> {
    let url = rel.asset_url.as_ref().ok_or_else(|| format!("Este release no trae binario para tu sistema ({})", asset_name()))?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.canonicalize().unwrap_or(exe);
    let dir = exe.parent().ok_or("Ruta del ejecutable no válida")?;
    if is_readonly(dir) {
        return Err("MusicFine está instalado en una carpeta del sistema: actualízalo con tu gestor de paquetes".into());
    }
    let tmp: PathBuf = dir.join(".musicfine-update.part");
    let ok = curl().arg("-o").arg(&tmp).arg(url).status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        return Err("Falló la descarga de la actualización".into());
    }
    if let Some(sha_url) = &rel.sha_url {
        let expected = curl().arg(sha_url).output().ok().filter(|o| o.status.success())
            .and_then(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().next().map(|s| s.to_lowercase()))
            .ok_or("No se pudo descargar la suma SHA-256")?;
        let got = sha256(&tmp).ok_or("No se pudo calcular la suma SHA-256 (falta sha256sum)")?;
        if got != expected {
            let _ = std::fs::remove_file(&tmp);
            return Err("La descarga está corrupta (SHA-256 no coincide); no se instaló nada".into());
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    // El binario nuevo tiene que arrancar y decir su versión antes de reemplazar al actual.
    let reported = Command::new(&tmp).arg("--version").output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    if !reported.contains(&rel.version) {
        let _ = std::fs::remove_file(&tmp);
        return Err("El binario descargado no funciona en este sistema; no se instaló nada".into());
    }
    // En Linux se puede renombrar encima del ejecutable en uso: el proceso actual sigue con el viejo.
    std::fs::rename(&tmp, &exe).map_err(|e| format!("No se pudo reemplazar el ejecutable: {e}"))?;
    Ok(())
}

fn is_readonly(dir: &Path) -> bool {
    let probe = dir.join(".musicfine-write-test");
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    !ok
}

fn sha256(path: &Path) -> Option<String> {
    let o = Command::new("sha256sum").arg(path).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).split_whitespace().next().unwrap_or("").to_lowercase())
}

/// Abre la versión nueva y cierra esta.
pub fn restart(ctx: &eframe::egui::Context) {
    if let Ok(exe) = std::env::current_exe() {
        if Command::new(exe).spawn().is_ok() {
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compara_versiones() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("1.0"), Some((1, 0, 0)));
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(is_newer("2.0.0-beta", "1.9.9"));
        assert!(!is_newer("v1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.0", "1.0.0"));
        assert!(!is_newer("basura", "1.0.0"));
    }
}
