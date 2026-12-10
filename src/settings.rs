//! Ajustes persistentes (~/.config/MusicFine/settings.json). Cualquier campo nuevo toma su valor
//! por defecto al leer un archivo antiguo, así que actualizar nunca rompe la configuración.
use crate::library::data_dir;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Pestaña al abrir: 0 Biblioteca · 1 Local · 2 YouTube · 3 Spotify.
    pub start_tab: u8,
    pub volume: f32,
    /// Al acabar una canción (y con la cola vacía) seguir con la siguiente de la lista.
    pub autoplay: bool,
    pub normalize_default: bool,
    pub animations: bool,
    /// Navegador del que yt-dlp toma la sesión de YouTube ("" = sin sesión).
    /// Sesión de YouTube: "" (ninguna), un navegador ("brave") o "file:<ruta>" (cookies importadas).
    pub yt_browser: String,
    /// La sesión pasó la comprobación contra YouTube. Si no, se ignora.
    pub yt_verified: bool,
    pub yt_results: u32,
    /// Calidad del audio de YouTube: 0 Máxima · 1 Alta · 2 Normal · 3 Ahorro de datos.
    pub yt_quality: u8,
    /// Resolver por adelantado las siguientes canciones de YouTube para que empiecen al instante.
    pub prefetch: bool,
    pub ytdlp_auto_update: bool,
    pub check_updates: bool,
    /// Letras sincronizadas en la isla dinámica.
    pub lyrics: bool,
    /// Buscar letras en LRCLIB cuando la canción no trae (envía título, artista y duración).
    pub lyrics_lrclib: bool,
    /// Idioma preferido para los subtítulos de YouTube ("" = el original del vídeo).
    pub lyrics_lang: String,
    /// Última versión cuyas novedades ya se mostraron.
    pub last_seen_version: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_tab: 0,
            volume: 80.0,
            autoplay: true,
            normalize_default: false,
            animations: true,
            yt_browser: String::new(),
            yt_verified: false,
            yt_results: 20,
            yt_quality: 0,
            prefetch: true,
            ytdlp_auto_update: true,
            check_updates: true,
            lyrics: true,
            lyrics_lrclib: true,
            lyrics_lang: "es".into(),
            last_seen_version: String::new(),
        }
    }
}

impl Settings {
    fn path() -> std::path::PathBuf {
        data_dir().join("settings.json")
    }

    pub fn load() -> Self {
        let mut s: Settings = std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        // Una sesión que nunca se verificó (p. ej. elegida con una versión anterior) no cuenta.
        if !s.yt_verified {
            s.yt_browser.clear();
        }
        s
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let dst = Self::path();
            let tmp = dst.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &dst);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archivo_antiguo_conserva_valores_y_rellena_lo_nuevo() {
        let s: Settings = serde_json::from_str(r#"{"volume": 35.0}"#).unwrap();
        assert_eq!(s.volume, 35.0);
        assert!(s.check_updates && s.autoplay);
        assert!(!s.yt_verified);
    }
}
