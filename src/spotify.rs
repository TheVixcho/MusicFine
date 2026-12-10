//! Spotify: MusicFine no puede sacar el audio de Spotify (está cifrado y su licencia no lo permite).
//! Lo que sí hace: detectar el cliente oficial, ayudar a instalarlo, parchearlo con SpotX-Bash
//! (bloquea anuncios) en una terminal visible, y controlarlo por MPRIS (playerctl): qué suena,
//! reproducir/pausar, siguiente y anterior.
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Comando oficial de SpotX-Bash (Linux / macOS), tal cual aparece en su README.
pub const SPOTX_CMD: &str = "bash <(curl -sSL https://spotx-official.github.io/run.sh)";
pub const FLATPAK_INSTALL: &str = "flatpak install -y flathub com.spotify.Client";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Client { Native, Flatpak, Snap }

impl Client {
    pub fn label(self) -> &'static str {
        match self { Client::Native => "nativo", Client::Flatpak => "Flatpak", Client::Snap => "Snap" }
    }
}

fn ok(cmd: &mut Command) -> bool {
    cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .status().map(|s| s.success()).unwrap_or(false)
}

pub fn detect() -> Option<Client> {
    if std::path::Path::new("/snap/bin/spotify").exists() {
        return Some(Client::Snap);
    }
    if ok(Command::new("flatpak").args(["info", "com.spotify.Client"])) {
        return Some(Client::Flatpak);
    }
    if ok(Command::new("sh").args(["-c", "command -v spotify"])) {
        return Some(Client::Native);
    }
    None
}

pub fn launch(c: Client) {
    let _ = match c {
        Client::Flatpak => Command::new("flatpak").args(["run", "com.spotify.Client"]).spawn(),
        Client::Snap => Command::new("/snap/bin/spotify").spawn(),
        Client::Native => Command::new("spotify").spawn(),
    };
}

pub fn has_playerctl() -> bool {
    ok(Command::new("playerctl").arg("--version"))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NowPlaying {
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art_url: String,
    pub position: f64,
    pub length: f64,
}

/// Lee el estado de Spotify por MPRIS. None si Spotify no está abierto.
pub fn now_playing() -> Option<NowPlaying> {
    let out = Command::new("playerctl")
        .args(["-p", "spotify", "metadata", "--format",
               "{{status}}\t{{title}}\t{{artist}}\t{{album}}\t{{mpris:artUrl}}\t{{position}}\t{{mpris:length}}"])
        .output().ok()?;
    if !out.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&out.stdout);
    let f: Vec<&str> = line.trim_end_matches('\n').split('\t').collect();
    if f.len() < 7 {
        return None;
    }
    let us = |s: &str| s.trim().parse::<f64>().map(|v| v / 1_000_000.0).unwrap_or(0.0);
    Some(NowPlaying {
        playing: f[0] == "Playing",
        title: f[1].into(),
        artist: f[2].into(),
        album: f[3].into(),
        art_url: f[4].replace("open.spotify.com/image", "i.scdn.co/image"),
        position: us(f[5]),
        length: us(f[6]),
    })
}

/// Envía play-pause / next / previous a Spotify.
pub fn control(cmd: &'static str) {
    std::thread::spawn(move || { let _ = Command::new("playerctl").args(["-p", "spotify", cmd]).status(); });
}

/// Hilo que consulta el estado cada segundo (sin bloquear la interfaz).
pub fn spawn_poller(ctx: eframe::egui::Context) -> Arc<Mutex<Option<NowPlaying>>> {
    let shared = Arc::new(Mutex::new(None));
    let out = shared.clone();
    std::thread::spawn(move || loop {
        let np = now_playing();
        let changed = { let mut g = out.lock().unwrap(); let c = *g != np; *g = np; c };
        if changed { ctx.request_repaint(); }
        std::thread::sleep(Duration::from_secs(1));
    });
    shared
}

/// Ejecuta un comando en una terminal visible (el usuario ve lo que pasa y responde si hace falta).
pub fn run_in_terminal(cmd: &str) -> Result<(), String> {
    let script = format!("{cmd}; echo; read -rp 'Listo. Pulsa Enter para cerrar…' _");
    let mut candidates: Vec<(String, Vec<String>)> = Vec::new();
    if let Ok(t) = std::env::var("TERMINAL") {
        candidates.push((t, vec!["-e".into()]));
    }
    for (t, pre) in [
        ("kitty", vec![]),
        ("alacritty", vec!["-e"]),
        ("wezterm", vec!["start", "--"]),
        ("konsole", vec!["-e"]),
        ("gnome-terminal", vec!["--"]),
        ("ptyxis", vec!["--"]),
        ("foot", vec![]),
        ("xfce4-terminal", vec!["-x"]),
        ("xterm", vec!["-e"]),
    ] {
        candidates.push((t.into(), pre.into_iter().map(String::from).collect()));
    }
    for (term, pre) in candidates {
        let spawned = Command::new(&term).args(&pre).args(["bash", "-c", &script]).spawn();
        if spawned.is_ok() {
            return Ok(());
        }
    }
    Err("No encontré ninguna terminal. Copia el comando y ejecútalo a mano.".into())
}
