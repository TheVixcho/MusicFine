//! Portadas: se extraen en segundo plano (etiqueta embebida → imagen de la carpeta → miniatura de YouTube)
//! y se guardan como texturas en una caché por álbum, para no decodificar la misma imagen por cada pista.
use crate::model::{Source, Track};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use lofty::picture::PictureType;
use lofty::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

const THUMB: u32 = 160;
const WORKERS: usize = 3;
const DIR_NAMES: &[&str] = &["cover", "folder", "front", "album", "albumart", "albumartlarge", "portada"];
const IMG_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp"];

enum Slot {
    Pending,
    Ready(TextureHandle, std::time::Instant),
    Missing,
}

const FADE: f32 = 0.35;

enum Job {
    Track(Source),
    Url(String),
}

struct Req {
    key: String,
    job: Job,
}

pub struct Covers {
    map: HashMap<String, Slot>,
    tx: Sender<Req>,
    rx: Receiver<(String, Option<ColorImage>)>,
}

impl Covers {
    pub fn new() -> Self {
        let (tx, req_rx) = channel::<Req>();
        let (res_tx, rx) = channel();
        let req_rx = Arc::new(Mutex::new(req_rx));
        for _ in 0..WORKERS {
            let req_rx = req_rx.clone();
            let res_tx = res_tx.clone();
            std::thread::spawn(move || loop {
                let Ok(req) = req_rx.lock().unwrap().recv() else { return };
                let img = match &req.job {
                    Job::Track(src) => load(src),
                    Job::Url(url) => download(url).and_then(|b| decode(&b)),
                };
                if res_tx.send((req.key, img)).is_err() {
                    return;
                }
            });
        }
        Self { map: HashMap::new(), tx, rx }
    }

    /// Pasa a texturas las portadas que ya terminaron de cargarse.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let mut any = false;
        while let Ok((key, img)) = self.rx.try_recv() {
            let slot = match img {
                Some(img) => Slot::Ready(ctx.load_texture(format!("cover:{key}"), img, TextureOptions::LINEAR), std::time::Instant::now()),
                None => Slot::Missing,
            };
            self.map.insert(key, slot);
            any = true;
        }
        if any {
            ctx.request_repaint();
        }
    }

    /// Textura de la portada si ya está lista, con su opacidad de aparición (0→1 al cargarse);
    /// si no, la pide (una vez) y devuelve None.
    pub fn get(&mut self, t: &Track) -> Option<(TextureHandle, f32)> {
        let key = key(t);
        match self.map.get(&key) {
            Some(Slot::Ready(tex, at)) => Some((tex.clone(), (at.elapsed().as_secs_f32() / FADE).min(1.0))),
            Some(Slot::Pending) | Some(Slot::Missing) => None,
            None => {
                self.map.insert(key.clone(), Slot::Pending);
                let _ = self.tx.send(Req { key, job: Job::Track(t.source.clone()) });
                None
            }
        }
    }

    /// Imagen remota (portada de Spotify, miniatura de playlist).
    pub fn get_url(&mut self, url: &str) -> Option<(TextureHandle, f32)> {
        if url.is_empty() {
            return None;
        }
        let key = format!("url:{url}");
        match self.map.get(&key) {
            Some(Slot::Ready(tex, at)) => Some((tex.clone(), (at.elapsed().as_secs_f32() / FADE).min(1.0))),
            Some(_) => None,
            None => {
                self.map.insert(key.clone(), Slot::Pending);
                let _ = self.tx.send(Req { key, job: Job::Url(url.to_string()) });
                None
            }
        }
    }
}

/// Las pistas del mismo álbum en la misma carpeta comparten portada.
fn key(t: &Track) -> String {
    match &t.source {
        Source::YouTube(id) => format!("yt:{id}"),
        Source::Local(p) if !t.album.is_empty() => {
            format!("{}|{}", p.parent().map(|d| d.display().to_string()).unwrap_or_default(), t.album.to_lowercase())
        }
        Source::Local(p) => p.display().to_string(),
    }
}

fn load(source: &Source) -> Option<ColorImage> {
    let bytes = match source {
        Source::Local(p) => embedded(p).or_else(|| folder_image(p)),
        Source::YouTube(id) => youtube_thumb(id),
    }?;
    decode(&bytes)
}

fn embedded(path: &Path) -> Option<Vec<u8>> {
    let tf = lofty::read_from_path(path).ok()?;
    let pics: Vec<_> = tf.tags().iter().flat_map(|t| t.pictures()).collect();
    pics.iter()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| pics.first())
        .map(|p| p.data().to_vec())
}

fn folder_image(path: &Path) -> Option<Vec<u8>> {
    let dir = path.parent()?;
    let mut imgs: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|x| x.to_str())
                .map_or(false, |x| IMG_EXTS.contains(&x.to_lowercase().as_str()))
        })
        .collect();
    // Primero los nombres típicos (cover.jpg, folder.jpg…); si no, cualquier imagen de la carpeta.
    let rank = |p: &PathBuf| {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        DIR_NAMES.iter().position(|n| *n == stem).unwrap_or(DIR_NAMES.len())
    };
    imgs.sort_by_key(|p| (rank(p), p.clone()));
    imgs.first().and_then(|p| std::fs::read(p).ok())
}

fn youtube_thumb(id: &str) -> Option<Vec<u8>> {
    download(&format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"))
}

fn download(url: &str) -> Option<Vec<u8>> {
    if let Some(path) = url.strip_prefix("file://") {
        return std::fs::read(path).ok();
    }
    let out = std::process::Command::new("curl").args(["-sfL", "--max-time", "10"]).arg(url).output().ok()?;
    (out.status.success() && !out.stdout.is_empty()).then_some(out.stdout)
}

/// Decodifica y recorta al centro en un cuadrado de THUMB px.
fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = img.resize_to_fill(THUMB, THUMB, image::imageops::FilterType::Triangle).to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodifica_y_recorta_a_cuadrado() {
        let mut buf = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(320, 180, image::Rgb([200, 30, 30]))
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        let c = decode(buf.get_ref()).expect("decode");
        assert_eq!(c.size, [THUMB as usize, THUMB as usize]);
    }

    #[test]
    fn imagen_de_carpeta_prefiere_cover() {
        let dir = std::env::temp_dir().join("musicfine covers test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("zzz.jpg"), b"otra").unwrap();
        std::fs::write(dir.join("Cover.JPG"), b"portada").unwrap();
        let got = folder_image(&dir.join("pista.flac")).unwrap();
        assert_eq!(got, b"portada");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
