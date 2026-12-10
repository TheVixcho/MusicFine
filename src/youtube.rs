//! YouTube vía el yt-dlp integrado: búsqueda, y con sesión, tus playlists y tus «Me gusta».
//!
//! La sesión no usa contraseña: yt-dlp lee las cookies del navegador donde ya iniciaste sesión en
//! YouTube (`--cookies-from-browser`). MusicFine nunca ve ni guarda tu contraseña.
use crate::model::{Source, Track};
use std::process::Command;

/// Navegadores que yt-dlp sabe leer: (valor para yt-dlp, nombre visible, carpeta de perfil).
pub const BROWSERS: &[(&str, &str, &str)] = &[
    ("brave", "Brave", ".config/BraveSoftware/Brave-Browser"),
    ("chrome", "Google Chrome", ".config/google-chrome"),
    ("chromium", "Chromium", ".config/chromium"),
    ("firefox", "Firefox", ".mozilla/firefox"),
    ("edge", "Microsoft Edge", ".config/microsoft-edge"),
    ("opera", "Opera", ".config/opera"),
    ("vivaldi", "Vivaldi", ".config/vivaldi"),
];

/// La «sesión» es un solo texto: "" (sin sesión), un navegador ("brave") o un archivo de cookies
/// importado ("file:/ruta/youtube-cookies.txt").
pub const FILE_PREFIX: &str = "file:";

pub fn browser_label(id: &str) -> &str {
    if id.starts_with(FILE_PREFIX) {
        return "Cookies importadas";
    }
    BROWSERS.iter().find(|b| b.0 == id).map_or("Sin sesión", |b| b.1)
}

/// Argumentos de yt-dlp para usar la sesión.
pub fn session_args(session: &str) -> Vec<String> {
    match session.strip_prefix(FILE_PREFIX) {
        Some(path) => vec!["--cookies".into(), path.into()],
        None if session.is_empty() => vec![],
        None => vec!["--cookies-from-browser".into(), session.into()],
    }
}

/// Opción equivalente para mpv (`ytdl-raw-options`).
pub fn session_mpv_option(session: &str) -> String {
    match session.strip_prefix(FILE_PREFIX) {
        Some(path) => format!("cookies={path}"),
        None if session.is_empty() => String::new(),
        None => format!("cookies-from-browser={session}"),
    }
}

/// Dónde se guarda el archivo de cookies importado.
pub fn cookies_path() -> std::path::PathBuf {
    crate::library::data_dir().join("youtube-cookies.txt")
}

/// Navegadores instalados (los que tienen perfil en tu carpeta personal).
pub fn installed_browsers() -> Vec<&'static str> {
    let home = dirs::home_dir().unwrap_or_default();
    BROWSERS.iter().filter(|b| home.join(b.2).exists()).map(|b| b.0).collect()
}

pub fn available() -> bool {
    crate::ytdlp::ready()
}

fn ytdlp(browser: &str) -> Command {
    let mut c = Command::new("yt-dlp");
    c.args(["--flat-playlist", "--dump-json", "--no-warnings", "--skip-download", "--ignore-errors"]);
    c.args(session_args(browser));
    c
}

fn run(mut c: Command) -> Result<Vec<serde_json::Value>, String> {
    let out = c.output().map_err(|_| "yt-dlp aún no está listo (se está descargando)".to_string())?;
    let items: Vec<serde_json::Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    if items.is_empty() && !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
        return Err(friendly(last));
    }
    Ok(items)
}

/// Traduce los errores típicos de yt-dlp a algo entendible.
pub fn friendly_error(e: &str) -> String {
    friendly(e)
}

fn friendly(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("could not find") && l.contains("cookies") {
        "No encontré la sesión de ese navegador. ¿Has iniciado sesión en YouTube en él?".into()
    } else if l.contains("could not copy") || l.contains("database is locked") {
        "El navegador tiene bloqueadas sus cookies: ciérralo un momento y vuelve a intentarlo.".into()
    } else if l.contains("sign in") || l.contains("login") {
        "YouTube pide iniciar sesión: elige tu navegador en Ajustes → YouTube.".into()
    } else if e.is_empty() {
        "yt-dlp no devolvió resultados".into()
    } else {
        format!("yt-dlp: {}", e.trim_start_matches("ERROR: "))
    }
}

fn to_track(v: &serde_json::Value) -> Option<Track> {
    let id = v["id"].as_str()?;
    // En playlists, los vídeos borrados/privados vienen sin título real.
    let title = v["title"].as_str().unwrap_or("Sin título");
    if title == "[Deleted video]" || title == "[Private video]" {
        return None;
    }
    Some(Track {
        title: title.to_string(),
        artist: v["channel"].as_str().or(v["uploader"].as_str()).unwrap_or("").to_string(),
        album: String::new(),
        duration: v["duration"].as_f64().unwrap_or(0.0),
        source: Source::YouTube(id.to_string()),
    })
}

/// Bloqueante: llamar desde un hilo.
pub fn search(query: &str, browser: &str, n: u32) -> Result<Vec<Track>, String> {
    let mut c = ytdlp(browser);
    c.arg(format!("ytsearch{n}:{query}"));
    Ok(run(c)?.iter().filter_map(to_track).collect())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Playlist {
    pub id: String,
    pub title: String,
    pub count: Option<u64>,
    pub thumb: Option<String>,
}

impl Playlist {
    fn url(&self) -> String {
        format!("https://www.youtube.com/playlist?list={}", self.id)
    }
}

/// Tus playlists (requiere sesión). Incluye «Me gusta» y «Ver más tarde» al principio.
pub fn my_playlists(browser: &str) -> Result<Vec<Playlist>, String> {
    if browser.is_empty() {
        return Err("Elige el navegador con tu sesión de YouTube en Ajustes → YouTube".into());
    }
    let mut c = ytdlp(browser);
    c.arg("https://www.youtube.com/feed/playlists");
    let items = run(c)?;
    let mut out = vec![
        Playlist { id: "LL".into(), title: "Me gusta".into(), count: None, thumb: None },
        Playlist { id: "WL".into(), title: "Ver más tarde".into(), count: None, thumb: None },
    ];
    for v in items {
        let Some(id) = v["id"].as_str() else { continue };
        if out.iter().any(|p| p.id == id) {
            continue;
        }
        let thumb = v["thumbnails"].as_array().and_then(|t| t.last()).and_then(|t| t["url"].as_str()).map(String::from);
        out.push(Playlist {
            id: id.to_string(),
            title: v["title"].as_str().unwrap_or("Sin título").to_string(),
            count: v["playlist_count"].as_u64(),
            thumb,
        });
    }
    Ok(out)
}

pub fn playlist_tracks(browser: &str, pl: &Playlist) -> Result<Vec<Track>, String> {
    let mut c = ytdlp(browser);
    c.arg(pl.url());
    Ok(run(c)?.iter().filter_map(to_track).collect())
}

// ── Inicio de sesión ─────────────────────────────────────────────────────────

/// Página de inicio de sesión de Google que termina en YouTube.
pub const LOGIN_URL: &str = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2F";

/// Ejecutables de cada navegador (el primero que exista).
fn browser_bins(id: &str) -> &'static [&'static str] {
    match id {
        "brave" => &["brave", "brave-browser", "brave-browser-stable"],
        "chrome" => &["google-chrome-stable", "google-chrome"],
        "chromium" => &["chromium", "chromium-browser"],
        "firefox" => &["firefox"],
        "edge" => &["microsoft-edge-stable", "microsoft-edge"],
        "opera" => &["opera"],
        "vivaldi" => &["vivaldi-stable", "vivaldi"],
        _ => &[],
    }
}

/// Abre la página de inicio de sesión en ese navegador (o en el predeterminado si `id` está vacío).
pub fn open_login(id: &str) -> Result<(), String> {
    let url = LOGIN_URL;
    for bin in browser_bins(id) {
        if Command::new(bin).arg(url).spawn().is_ok() {
            return Ok(());
        }
    }
    Command::new("xdg-open").arg(url).spawn().map(|_| ()).map_err(|_| "No pude abrir el navegador: copia el enlace y pégalo tú".to_string())
}

/// ¿Esta sesión funciona de verdad? Pide a YouTube tu lista «Me gusta», que solo existe con sesión.
pub fn check_session(session: &str) -> Result<(), String> {
    let mut c = Command::new("yt-dlp");
    c.args(["--flat-playlist", "--playlist-items", "1", "--dump-json", "--no-warnings", "--skip-download"]);
    c.args(session_args(session));
    c.arg("https://www.youtube.com/playlist?list=LL");
    let out = c.output().map_err(|_| "yt-dlp aún no está listo (se está descargando)".to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
    let l = last.to_lowercase();
    // Sin sesión, YouTube dice que la lista no existe o pide iniciar sesión.
    Err(if l.contains("does not exist") || l.contains("sign in") || l.contains("login") || l.contains("private") {
        "YouTube no reconoce una sesión iniciada".into()
    } else {
        friendly(last)
    })
}

/// Prueba cada navegador instalado y devuelve el primero con sesión, o los motivos por los que falló cada uno.
pub fn detect_session(candidates: &[&str]) -> Result<String, Vec<String>> {
    let mut errors = Vec::new();
    for b in candidates {
        match check_session(b) {
            Ok(()) => return Ok(b.to_string()),
            Err(e) => errors.push(format!("{}: {e}", browser_label(b))),
        }
    }
    if candidates.is_empty() {
        errors.push("No detecté ningún navegador compatible: importa un archivo de cookies.".into());
    }
    Err(errors)
}

/// Comprueba que el texto parece un cookies.txt (formato Netscape) con cookies de YouTube/Google.
pub fn looks_like_cookies(text: &str) -> bool {
    text.lines().any(|l| {
        let f: Vec<&str> = l.trim_start_matches("#HttpOnly_").split('\t').collect();
        f.len() >= 7 && (f[0].contains("youtube.com") || f[0].contains("google.com"))
    })
}

/// Guarda cookies (pegadas o de un archivo) y devuelve la sesión «file:…» ya verificada.
pub fn import_cookies(text: &str) -> Result<String, String> {
    if !looks_like_cookies(text) {
        return Err("Eso no parece un cookies.txt de YouTube (formato Netscape, con cookies de youtube.com o google.com)".into());
    }
    let path = cookies_path();
    let normalized = if text.starts_with("# Netscape") || text.starts_with("# HTTP Cookie") { text.to_string() } else { format!("# Netscape HTTP Cookie File\n{text}") };
    std::fs::write(&path, normalized).map_err(|e| format!("No se pudo guardar las cookies: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    let session = format!("{FILE_PREFIX}{}", path.display());
    match check_session(&session) {
        Ok(()) => Ok(session),
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            Err(format!("Las cookies no sirven: {e}. Exporta de nuevo el archivo con la sesión iniciada."))
        }
    }
}

/// Borra las cookies importadas (cerrar sesión).
pub fn forget_cookies() {
    let _ = std::fs::remove_file(cookies_path());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sesion_a_argumentos() {
        assert!(session_args("").is_empty());
        assert_eq!(session_args("brave"), ["--cookies-from-browser", "brave"]);
        assert_eq!(session_args("file:/x/c.txt"), ["--cookies", "/x/c.txt"]);
        assert_eq!(session_mpv_option("file:/x/c.txt"), "cookies=/x/c.txt");
        assert_eq!(session_mpv_option("firefox"), "cookies-from-browser=firefox");
    }

    #[test]
    fn reconoce_cookies_netscape() {
        assert!(looks_like_cookies(".youtube.com\tTRUE\t/\tTRUE\t0\tSID\tabc"));
        assert!(looks_like_cookies("#HttpOnly_.google.com\tTRUE\t/\tTRUE\t0\tSID\tabc"));
        assert!(!looks_like_cookies("hola mundo"));
        assert!(!looks_like_cookies(".example.com\tTRUE\t/\tTRUE\t0\tSID\tabc"));
    }

    /// Requiere red: `cargo test -- --ignored red_sesion`.
    #[test]
    #[ignore]
    fn red_sesion_invalida_se_rechaza() {
        crate::ytdlp::init_path();
        let e = check_session("").expect_err("sin sesión no debe pasar");
        println!("sin sesión → {e}");
        let fake = ".youtube.com\tTRUE\t/\tTRUE\t2000000000\tSID\tfalso";
        let e2 = import_cookies(fake).expect_err("cookies falsas no deben pasar");
        println!("cookies falsas → {e2}");
        assert!(!cookies_path().exists(), "no deja archivo si fallan");
        assert!(import_cookies("hola").is_err());
    }
}
