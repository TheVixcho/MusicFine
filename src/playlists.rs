//! Playlists propias del usuario: mezclan pistas locales y de YouTube a su gusto.
//! Se guardan en `playlists.json` (aparte de la biblioteca, para no mezclar lo que se escanea con lo que se crea).
use crate::model::{Source, Track};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX_NAME: usize = 80;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserPlaylist {
    pub id: u64,
    pub name: String,
    pub tracks: Vec<Track>,
}

impl UserPlaylist {
    pub fn total_secs(&self) -> f64 {
        self.tracks.iter().map(|t| t.duration.max(0.0)).sum()
    }
    pub fn count_local(&self) -> usize {
        self.tracks.iter().filter(|t| matches!(t.source, Source::Local(_))).count()
    }
    pub fn count_youtube(&self) -> usize {
        self.tracks.iter().filter(|t| matches!(t.source, Source::YouTube(_))).count()
    }
    pub fn contains(&self, src: &Source) -> bool {
        self.tracks.iter().any(|t| &t.source == src)
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Playlists {
    pub items: Vec<UserPlaylist>,
}

fn path() -> PathBuf {
    crate::library::data_dir().join("playlists.json")
}

/// Nombre limpio: sin espacios sobrantes, con tope de longitud; vacío → «Nueva playlist».
pub fn clean_name(raw: &str) -> String {
    let n: String = raw.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_NAME).collect();
    if n.is_empty() { "Nueva playlist".into() } else { n }
}

impl Playlists {
    pub fn load() -> Self {
        let p = path();
        let Ok(s) = std::fs::read_to_string(&p) else { return Self::default() };
        match Self::from_json(&s) {
            Some(v) => v,
            None => {
                // Archivo ilegible: se conserva una copia en vez de pisarlo con una lista vacía.
                let _ = std::fs::copy(&p, p.with_extension("json.bad"));
                Self::default()
            }
        }
    }

    pub fn from_json(s: &str) -> Option<Self> {
        serde_json::from_str(s).ok()
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            // Escritura atómica: nunca deja el archivo a medias.
            let dst = path();
            let tmp = dst.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &dst);
            }
        }
    }

    pub fn get(&self, id: u64) -> Option<&UserPlaylist> {
        self.items.iter().find(|p| p.id == id)
    }

    fn get_mut(&mut self, id: u64) -> Option<&mut UserPlaylist> {
        self.items.iter_mut().find(|p| p.id == id)
    }

    /// Crea una playlist vacía y devuelve su id.
    pub fn create(&mut self, name: &str) -> u64 {
        let id = self.items.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        self.items.push(UserPlaylist { id, name: clean_name(name), tracks: Vec::new() });
        id
    }

    pub fn rename(&mut self, id: u64, name: &str) {
        if let Some(p) = self.get_mut(id) {
            p.name = clean_name(name);
        }
    }

    pub fn delete(&mut self, id: u64) {
        self.items.retain(|p| p.id != id);
    }

    /// Añade una pista al final. Devuelve false si ya estaba (o la playlist no existe).
    pub fn add(&mut self, id: u64, t: &Track) -> bool {
        match self.get_mut(id) {
            Some(p) if !p.contains(&t.source) => {
                p.tracks.push(t.clone());
                true
            }
            _ => false,
        }
    }

    /// Quita la pista con esa fuente (para el selector «Añadir canciones»).
    pub fn remove_source(&mut self, id: u64, src: &Source) {
        if let Some(p) = self.get_mut(id) {
            p.tracks.retain(|t| &t.source != src);
        }
    }

    pub fn remove_at(&mut self, id: u64, i: usize) {
        if let Some(p) = self.get_mut(id) {
            if i < p.tracks.len() {
                p.tracks.remove(i);
            }
        }
    }

    pub fn move_up(&mut self, id: u64, i: usize) {
        if let Some(p) = self.get_mut(id) {
            if i > 0 && i < p.tracks.len() {
                p.tracks.swap(i, i - 1);
            }
        }
    }

    pub fn move_down(&mut self, id: u64, i: usize) {
        if let Some(p) = self.get_mut(id) {
            if i + 1 < p.tracks.len() {
                p.tracks.swap(i, i + 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(n: &str) -> Track {
        Track { title: n.into(), artist: "A".into(), album: String::new(), duration: 100.0, source: Source::Local(PathBuf::from(format!("/m/{n}.mp3"))) }
    }
    fn yt(id: &str) -> Track {
        Track { title: id.into(), artist: "B".into(), album: String::new(), duration: 50.0, source: Source::YouTube(id.into()) }
    }

    #[test]
    fn crea_mezcla_edita_y_elimina() {
        let mut p = Playlists::default();
        let a = p.create("  Mi   mezcla ");
        let b = p.create("");
        assert_ne!(a, b);
        assert_eq!(p.get(a).unwrap().name, "Mi mezcla");
        assert_eq!(p.get(b).unwrap().name, "Nueva playlist");

        assert!(p.add(a, &local("uno")));
        assert!(p.add(a, &yt("abc")));
        assert!(p.add(a, &local("dos")));
        assert!(!p.add(a, &yt("abc")), "sin duplicados");
        assert!(!p.add(999, &yt("abc")), "playlist inexistente");
        let pl = p.get(a).unwrap();
        assert_eq!((pl.count_local(), pl.count_youtube()), (2, 1));
        assert_eq!(pl.total_secs(), 250.0);

        p.move_down(a, 0);
        p.move_up(a, 2);
        p.move_up(a, 0); // sin efecto
        p.move_down(a, 2); // sin efecto
        let t: Vec<_> = p.get(a).unwrap().tracks.iter().map(|t| t.title.clone()).collect();
        assert_eq!(t, ["abc", "dos", "uno"]);

        p.remove_at(a, 1);
        p.remove_source(a, &Source::YouTube("abc".into()));
        p.remove_at(a, 50); // fuera de rango: no pasa nada
        assert_eq!(p.get(a).unwrap().tracks.len(), 1);

        p.rename(a, "Renombrada");
        assert_eq!(p.get(a).unwrap().name, "Renombrada");
        p.delete(a);
        assert!(p.get(a).is_none());
        assert_eq!(p.items.len(), 1);
        // El id de una playlist borrada no se reutiliza mientras queden otras con ids mayores.
        assert!(p.create("x") > b);
    }

    #[test]
    fn se_guarda_y_se_lee_igual() {
        let mut p = Playlists::default();
        let id = p.create("Ñandú — 日本語");
        p.add(id, &local("uno"));
        p.add(id, &yt("abc"));
        let json = serde_json::to_string(&p).unwrap();
        let q = Playlists::from_json(&json).unwrap();
        assert_eq!(q.get(id).unwrap().name, "Ñandú — 日本語");
        assert_eq!(q.get(id).unwrap().tracks.len(), 2);
        assert!(Playlists::from_json("esto no es json").is_none());
    }

    #[test]
    fn nombre_largo_se_recorta() {
        assert_eq!(clean_name(&"x".repeat(500)).chars().count(), MAX_NAME);
    }
}
