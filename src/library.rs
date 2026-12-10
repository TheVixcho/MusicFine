//! Biblioteca local: escanea carpetas leyendo etiquetas (lofty) y guarda una caché JSON para arrancar al instante.
use crate::model::{Source, Track};
use lofty::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const EXTS: &[&str] = &["mp3", "flac", "ogg", "opus", "m4a", "aac", "wav", "wma"];

#[derive(Default, Serialize, Deserialize)]
pub struct Library {
    pub folders: Vec<PathBuf>,
    /// Pistas locales (escaneadas de las carpetas).
    pub tracks: Vec<Track>,
    /// Pistas de otras fuentes (YouTube, y más adelante Spotify) guardadas en la biblioteca.
    #[serde(default)]
    pub saved: Vec<Track>,
}

pub fn data_dir() -> PathBuf {
    let d = dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("MusicFine");
    let _ = std::fs::create_dir_all(&d);
    d
}

impl Library {
    pub fn load() -> Self {
        std::fs::read_to_string(data_dir().join("library.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn is_saved(&self, src: &Source) -> bool {
        self.saved.iter().any(|t| &t.source == src)
    }

    /// Guarda o quita una pista no local. Devuelve true si quedó guardada.
    pub fn toggle_saved(&mut self, t: &Track) -> bool {
        if let Some(i) = self.saved.iter().position(|s| s.source == t.source) {
            self.saved.remove(i);
            false
        } else {
            self.saved.push(t.clone());
            true
        }
    }

    /// La "playlist definitiva": todo junto (local + guardadas), ordenado por artista, álbum y título.
    pub fn merged(&self) -> Vec<Track> {
        let mut all: Vec<Track> = self.tracks.iter().chain(self.saved.iter()).cloned().collect();
        all.sort_by_cached_key(|t| (t.artist.to_lowercase(), t.album.to_lowercase(), t.title.to_lowercase()));
        all
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string(self) {
            // Escritura atómica: nunca deja la caché a medias.
            let dst = data_dir().join("library.json");
            let tmp = dst.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &dst);
            }
        }
    }
}

/// Escanea las carpetas (se llama desde un hilo; devuelve todas las pistas ordenadas).
pub fn scan(folders: &[PathBuf]) -> Vec<Track> {
    let mut out = Vec::new();
    for f in folders {
        for e in WalkDir::new(f).follow_links(true).into_iter().filter_map(|e| e.ok()) {
            if !e.file_type().is_file() {
                continue;
            }
            let ext = e.path().extension().and_then(|x| x.to_str()).map(|x| x.to_lowercase());
            if ext.map_or(false, |x| EXTS.contains(&x.as_str())) {
                out.push(read_track(e.path()));
            }
        }
    }
    out.sort_by(|a, b| {
        (a.artist.to_lowercase(), a.album.to_lowercase(), a.title.to_lowercase())
            .cmp(&(b.artist.to_lowercase(), b.album.to_lowercase(), b.title.to_lowercase()))
    });
    out.dedup_by(|a, b| a.source == b.source);
    out
}

fn read_track(path: &Path) -> Track {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Sin título").to_string();
    let mut t = Track {
        title: stem,
        artist: String::new(),
        album: String::new(),
        duration: 0.0,
        source: Source::Local(path.to_path_buf()),
    };
    if let Ok(tf) = lofty::read_from_path(path) {
        t.duration = tf.properties().duration().as_secs_f64();
        if let Some(tag) = tf.primary_tag().or_else(|| tf.first_tag()) {
            if let Some(v) = tag.title() {
                t.title = v.to_string();
            }
            if let Some(v) = tag.artist() {
                t.artist = v.to_string();
            }
            if let Some(v) = tag.album() {
                t.album = v.to_string();
            }
        }
    }
    t
}
