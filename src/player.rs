//! Reproductor sobre libmpv (solo audio). Un único motor para local y YouTube.
use libmpv2::Mpv;

/// Efectos de audio (portados de la isla de ProyecThor) + EQ dinámico.
#[derive(Clone, Debug, PartialEq)]
pub struct Fx {
    pub eq_on: bool,
    pub bands: [f32; 5], // 60, 230, 910, 3600, 12000 Hz (dB)
    pub normalize: bool,
    pub reverb: f32, // 0..100
    pub room: u8,    // 0 Sala · 1 Capilla · 2 Catedral
    pub echo: f32,
    pub wide: f32,
    /// EQ dinámico: cada banda solo actúa cuando esa zona del espectro se pasa de la raya.
    pub dyn_on: bool,
    pub dyn_amount: f32, // 0..100
    pub dyn_preset: u8,
}

impl Default for Fx {
    fn default() -> Self {
        Self {
            eq_on: false, bands: [0.0; 5], normalize: false, reverb: 0.0, room: 1, echo: 0.0, wide: 0.0,
            dyn_on: false, dyn_amount: 50.0, dyn_preset: 0,
        }
    }
}

pub const EQ_PRESETS: &[(&str, [f32; 5])] = &[
    ("Plano", [0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Alabanza", [4.0, 2.0, 1.0, 3.0, 4.5]),
    ("Voz", [-4.0, -1.5, 4.0, 3.5, 1.5]),
    ("Acústico", [1.5, 2.5, 1.5, 2.5, 3.0]),
    ("Bajos", [7.0, 4.0, 0.0, 1.0, 2.0]),
    ("Estudio", [2.0, 0.5, 0.0, 2.0, 3.5]),
];

const EQ_HZ: [u32; 5] = [60, 230, 910, 3600, 12000];
const EQ_W: [f32; 5] = [1.1, 1.2, 1.2, 1.2, 1.1];

/// Bandas del EQ dinámico: (nombre, frecuencia Hz, Q). Todas recortan solo cuando la banda se dispara.
pub const DYN_BANDS: [(&str, u32, f32); 4] = [
    ("Retumbe", 90, 0.8),
    ("Barro", 300, 1.0),
    ("Dureza", 3200, 1.2),
    ("Sibilancia", 7000, 1.6),
];

/// Presets del EQ dinámico: (nombre, peso de cada banda 0..1).
pub const DYN_PRESETS: &[(&str, [f32; 4])] = &[
    ("Equilibrado", [0.5, 0.6, 0.7, 0.6]),
    ("Voz clara", [0.3, 0.9, 0.4, 0.9]),
    ("Graves firmes", [1.0, 0.5, 0.25, 0.2]),
    ("Sin fatiga", [0.2, 0.3, 1.0, 1.0]),
];

impl Fx {
    fn any_fx(&self) -> bool {
        self.reverb > 0.0 || self.echo > 0.0 || self.wide > 0.0
    }

    /// Parte de la cadena que NO se puede cambiar en vivo (aecho no admite comandos).
    /// Solo cuando esto cambia se reconstruye el grafo; lo demás va por `af-command`, sin cortes.
    fn structure(&self) -> String {
        let mut f: Vec<String> = Vec::new();
        if self.echo > 0.0 {
            let m = self.echo as f64 / 100.0;
            f.push(format!("aecho=0.85:0.9:340|680:{:.2}|{:.2}", m * 0.45, m * 0.25));
        }
        if self.reverb > 0.0 {
            let s = [1.0, 1.7, 2.6][self.room.min(2) as usize];
            let m = self.reverb as f64 / 100.0;
            f.push(format!(
                "aecho=0.85:0.9:{}|{}|{}|{}:{:.2}|{:.2}|{:.2}|{:.2}",
                (40.0 * s) as i32, (73.0 * s) as i32, (121.0 * s) as i32, (187.0 * s) as i32,
                m * 0.50, m * 0.38, m * 0.28, m * 0.20
            ));
        }
        f.join(",")
    }

    /// Parámetros que se cambian en vivo: (filtro destino, comando, valor).
    fn live(&self) -> Vec<(String, &'static str, String)> {
        let mut v = Vec::new();
        for i in 0..5 {
            let g = if self.eq_on { self.bands[i].clamp(-12.0, 12.0) } else { 0.0 };
            v.push((format!("equalizer@b{i}"), "g", format!("{g:.1}")));
        }
        let w = DYN_PRESETS.get(self.dyn_preset as usize).map_or([0.0; 4], |p| p.1);
        let amt = if self.dyn_on { (self.dyn_amount / 100.0).clamp(0.0, 1.0) } else { 0.0 };
        for i in 0..4 {
            let k = w[i] * amt;
            v.push((format!("adynamicequalizer@d{i}"), "enable", if k > 0.01 { "1" } else { "0" }.into()));
            v.push((format!("adynamicequalizer@d{i}"), "ratio", format!("{:.2}", 1.0 + 3.0 * k)));
            v.push((format!("adynamicequalizer@d{i}"), "range", format!("{:.2}", 1.0 + 9.0 * k)));
        }
        v.push(("dynaudnorm@n".into(), "enable", if self.normalize { "1" } else { "0" }.into()));
        v.push(("extrastereo@w".into(), "m", format!("{:.2}", 1.0 + self.wide / 100.0)));
        v.push(("alimiter@l".into(), "enable", if self.any_fx() || self.eq_on || self.dyn_on { "1" } else { "0" }.into()));
        v
    }

    /// Grafo completo con los valores actuales ya puestos.
    /// EQ (5) → EQ dinámico (4) → normalización → ensanchado → [eco/reverb] → limitador.
    pub fn build_af(&self) -> String {
        let live = self.live();
        let val = |t: &str, c: &str| live.iter().find(|x| x.0 == t && x.1 == c).map(|x| x.2.clone()).unwrap_or_default();
        let en = |t: &str| if val(t, "enable") == "1" { "" } else { ":enable=0" };
        let mut f: Vec<String> = Vec::new();
        for i in 0..5 {
            f.push(format!("equalizer@b{i}=f={}:t=q:w={}:g={}", EQ_HZ[i], EQ_W[i], val(&format!("equalizer@b{i}"), "g")));
        }
        for (i, (_, hz, q)) in DYN_BANDS.iter().enumerate() {
            let t = format!("adynamicequalizer@d{i}");
            f.push(format!(
                "{t}=dfrequency={hz}:dqfactor={q}:tfrequency={hz}:tqfactor={q}:mode=cutabove:auto=adaptive:attack=15:release=250:ratio={}:range={}{}",
                val(&t, "ratio"), val(&t, "range"), en(&t)
            ));
        }
        f.push(format!("dynaudnorm@n=f=150:g=15:p=0.90:m=5.0:s=10{}", en("dynaudnorm@n")));
        f.push(format!("extrastereo@w=m={}", val("extrastereo@w", "m")));
        let st = self.structure();
        if !st.is_empty() {
            f.push(st);
        }
        f.push(format!("alimiter@l=limit=0.95:level=0{}", en("alimiter@l")));
        format!("@mf:lavfi=[{}]", f.join(","))
    }
}

extern "C" {
    fn setlocale(category: i32, locale: *const std::os::raw::c_char) -> *mut std::os::raw::c_char;
}

/// libmpv exige `LC_NUMERIC=C`. winit/GTK llaman a `setlocale(LC_ALL, "")` y, con un sistema en
/// es_MX/es_CL, mpv se niega a iniciar ("Non-C locale detected"). Hay que restaurarlo.
pub fn force_c_numeric_locale() {
    const LC_NUMERIC: i32 = 1; // glibc
    unsafe {
        setlocale(LC_NUMERIC, c"C".as_ptr());
    }
}

/// Entrecomilla un argumento para la sintaxis de comandos de mpv.
fn quote(s: &str) -> String {
    let mut q = String::with_capacity(s.len() + 2);
    q.push('"');
    for c in s.chars() {
        match c {
            '"' => q.push_str("\\\""),
            '\\' => q.push_str("\\\\"),
            '\n' => q.push_str("\\n"),
            c => q.push(c),
        }
    }
    q.push('"');
    q
}

pub struct Player {
    mpv: Mpv,
    /// Estructura del grafo instalada (None = aún no hay grafo).
    applied_structure: Option<String>,
    applied_live: Vec<(String, &'static str, String)>,
    /// Tras cargar una pista se reconstruye el grafo con los valores actuales (al empezar no se nota).
    fresh_load: std::cell::Cell<bool>,
}

impl Player {
    pub fn new() -> Result<Self, String> {
        force_c_numeric_locale();
        let mpv = Mpv::with_initializer(|init| {
            init.set_property("vo", "null")?;
            init.set_property("vid", "no")?;
            init.set_property("idle", "yes")?;
            init.set_property("keep-open", "yes")?; // al terminar se queda en pausa y eof-reached = true
            init.set_property("ytdl", "yes")?;
            init.set_property("ytdl-format", "bestaudio/best")?;
            init.set_property("audio-display", "no")?;
            init.set_property("cache", "yes")?;
            init.set_property("volume-max", 100i64)?; // el volumen nunca pasa del 100 %
            // Depuración: `MUSICFINE_MPV_LOG=1` imprime el log detallado de mpv.
            if std::env::var("MUSICFINE_MPV_LOG").is_ok() {
                init.set_property("terminal", "yes")?;
                init.set_property("msg-level", "all=v")?;
            }
            // En CI no hay tarjeta de sonido: MUSICFINE_AO=null.
            if let Ok(ao) = std::env::var("MUSICFINE_AO") {
                init.set_property("ao", ao.as_str())?;
            }
            init.set_property("demuxer-readahead-secs", 8i64)?;
            Ok(())
        })
        .map_err(|e| format!("No se pudo iniciar libmpv: {e}"))?;
        Ok(Self { mpv, applied_structure: None, applied_live: Vec::new(), fresh_load: std::cell::Cell::new(true) })
    }

    pub fn load(&self, target: &str) -> Result<(), String> {
        // libmpv2 une los argumentos con espacios en una línea de comando: hay que entrecomillar
        // (si no, una ruta como ".../Camilo Superstar/..." se parte y mpv rechaza el comando).
        self.mpv.command("loadfile", &[&quote(target), "replace"]).map_err(|e| e.to_string())?;
        let _ = self.mpv.set_property("pause", false);
        self.fresh_load.set(true);
        Ok(())
    }
    /// Sesión de YouTube para mpv (vídeos privados, de tus playlists o con restricción de edad).
    pub fn set_youtube_browser(&self, browser: &str) {
        let v = crate::youtube::session_mpv_option(browser);
        let _ = self.mpv.set_property("ytdl-raw-options", v.as_str());
    }
    /// Reproduce una URL de audio ya resuelta (sin pasar por el ytdl_hook de mpv).
    pub fn load_stream(&self, r: &crate::stream::Resolved) -> Result<(), String> {
        if !r.user_agent.is_empty() {
            let _ = self.mpv.set_property("user-agent", r.user_agent.as_str());
        }
        self.load(&r.url)
    }
    /// ¿El audio ya está sonando de verdad? (hay posición, avanza y no espera a la red)
    pub fn has_position(&self) -> bool {
        self.mpv.get_property::<f64>("time-pos").map_or(false, |t| t > 0.05) && !self.buffering()
    }
    /// mpv se ha quedado sin datos y espera a la red.
    pub fn buffering(&self) -> bool {
        self.mpv.get_property::<bool>("paused-for-cache").unwrap_or(false)
    }
    /// mpv no está reproduciendo nada (tras un fallo al abrir, o sin pista).
    pub fn idle(&self) -> bool {
        self.mpv.get_property::<bool>("idle-active").unwrap_or(false)
    }
    pub fn stop(&self) {
        let _ = self.mpv.command("stop", &[]);
    }
    pub fn set_paused(&self, p: bool) {
        let _ = self.mpv.set_property("pause", p);
    }
    pub fn paused(&self) -> bool {
        self.mpv.get_property::<bool>("pause").unwrap_or(false)
    }
    pub fn position(&self) -> f64 {
        self.mpv.get_property::<f64>("time-pos").unwrap_or(0.0)
    }
    pub fn duration(&self) -> f64 {
        self.mpv.get_property::<f64>("duration").unwrap_or(0.0)
    }
    /// Pista terminada (con keep-open mpv no avanza solo: lo hace la cola).
    pub fn finished(&self) -> bool {
        self.mpv.get_property::<bool>("eof-reached").unwrap_or(false)
    }
    pub fn seek(&self, secs: f64) {
        let _ = self.mpv.command("seek", &[&format!("{secs:.3}"), "absolute"]);
    }
    pub fn set_volume(&self, v: f32) {
        let _ = self.mpv.set_property("volume", v.clamp(0.0, 100.0) as f64);
    }
    /// Aplica los efectos sin cortes: los parámetros cambian en vivo (`af-command`) y el grafo solo se
    /// reconstruye si cambia el eco/reverb, y únicamente con `allow_rebuild` (p. ej. al soltar el slider).
    pub fn apply_fx(&mut self, fx: &Fx, allow_rebuild: bool) {
        let structure = fx.structure();
        if self.fresh_load.replace(false) {
            self.applied_structure = None;
        }
        if self.applied_structure.as_ref() != Some(&structure) {
            if !allow_rebuild && self.applied_structure.is_some() {
                // Mientras se arrastra, sigue cambiando en vivo lo que se pueda.
            } else {
                let _ = self.mpv.set_property("af", fx.build_af().as_str());
                self.applied_structure = Some(structure);
                self.applied_live = fx.live();
                return;
            }
        }
        let live = fx.live();
        for (i, (target, cmd, value)) in live.iter().enumerate() {
            if self.applied_live.get(i).map_or(true, |old| &old.2 != value) {
                let _ = self.mpv.command("af-command", &["mf", cmd, &quote(value), &quote(target)]);
            }
        }
        self.applied_live = live;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{thread::sleep, time::Duration};

    #[test]
    fn af_vacia_sin_efectos_y_con_cadena_al_activarlos() {
        let mut fx = Fx::default();
        let base = fx.build_af();
        assert!(base.starts_with("@mf:lavfi=[") && !base.contains("aecho"));
        assert!(base.contains("equalizer@b0") && base.contains("adynamicequalizer@d3"));
        // Mover el EQ no cambia la estructura (no hay reconstrucción → no hay cortes).
        let s0 = fx.structure();
        fx.eq_on = true;
        fx.bands[2] = 5.0;
        fx.dyn_on = true;
        assert_eq!(fx.structure(), s0);
        fx.reverb = 40.0;
        assert!(fx.build_af().contains("aecho") && fx.structure() != s0);
    }

    #[test]
    fn grafo_de_efectos_valido_en_ffmpeg() {
        let mut fx = Fx::default();
        fx.eq_on = true;
        fx.dyn_on = true;
        fx.normalize = true;
        fx.wide = 30.0;
        fx.reverb = 40.0;
        fx.echo = 20.0;
        for graph in [Fx::default().build_af(), fx.build_af()] {
            let inner = graph.trim_start_matches("@mf:lavfi=[").trim_end_matches(']').to_string();
            let out = std::process::Command::new("ffmpeg")
                .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=1", "-af"])
                .arg(&inner)
                .args(["-f", "null", "-"])
                .output();
            let Ok(out) = out else { return }; // sin ffmpeg no se puede comprobar
            assert!(out.status.success(), "grafo inválido:\n{inner}\n{}", String::from_utf8_lossy(&out.stderr));
        }
    }

    #[test]
    fn reproduce_ruta_con_espacios_y_comillas() {
        let dir = std::env::temp_dir().join("musicfine test \"dir\" ñ");
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("pista con espacios.wav");
        let ok = std::process::Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=3"])
            .arg(&f)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok { return; } // sin ffmpeg no se puede generar el archivo
        let p = Player::new().expect("libmpv");
        p.load(f.to_str().unwrap()).expect("load");
        sleep(Duration::from_millis(1200));
        assert!(p.position() > 0.2, "la posición debería avanzar: {}", p.position());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reproduce_pausa_y_aplica_efectos() {
        let mut p = Player::new().expect("libmpv");
        p.load("av://lavfi:sine=frequency=440:duration=3").expect("load");
        sleep(Duration::from_millis(1200));
        assert!(p.position() > 0.2, "la posición debería avanzar: {}", p.position());
        p.set_paused(true);
        assert!(p.paused());
        let mut fx = Fx::default();
        p.apply_fx(&fx, true);
        fx.eq_on = true;
        fx.dyn_on = true;
        fx.bands = [6.0, 0.0, -3.0, 2.0, 4.0];
        p.apply_fx(&fx, false); // en vivo, sin reconstruir
        assert!(p.mpv.command("af-command", &["mf", "g", "3.0", "equalizer@b1"]).is_ok(), "af-command debe llegar al filtro");
        assert!(p.mpv.command("af-command", &["mf", "ratio", "2.5", "adynamicequalizer@d2"]).is_ok());
        assert_eq!(p.mpv.get_property::<String>("af").unwrap_or_default().matches("lavfi").count(), 1);
        fx.reverb = 50.0;
        p.apply_fx(&fx, true);
        p.set_paused(false);
        sleep(Duration::from_millis(400));
        assert!(!p.paused());
    }
}


