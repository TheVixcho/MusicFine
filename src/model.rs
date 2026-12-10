//! Modelo común: una pista puede venir de cualquier fuente y todas conviven en la misma biblioteca y cola.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Source {
    Local(PathBuf),
    YouTube(String), // id de vídeo
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64, // segundos (0 = desconocida)
    pub source: Source,
}

impl Track {
    /// Lo que se le entrega a mpv (ruta o URL; mpv resuelve YouTube con yt-dlp).
    pub fn target(&self) -> String {
        match &self.source {
            Source::Local(p) => p.to_string_lossy().into_owned(),
            Source::YouTube(id) => format!("https://www.youtube.com/watch?v={id}"),
        }
    }
    pub fn source_label(&self) -> &'static str {
        match self.source {
            Source::Local(_) => "Local",
            Source::YouTube(_) => "YouTube",
        }
    }
    pub fn matches(&self, q: &str) -> bool {
        if q.is_empty() {
            return true;
        }
        let q = q.to_lowercase();
        self.title.to_lowercase().contains(&q)
            || self.artist.to_lowercase().contains(&q)
            || self.album.to_lowercase().contains(&q)
    }
}

pub fn fmt_time(secs: f64) -> String {
    if secs <= 0.0 || !secs.is_finite() {
        return "0:00".into();
    }
    let s = secs as u64;
    format!("{}:{:02}", s / 60, s % 60)
}
