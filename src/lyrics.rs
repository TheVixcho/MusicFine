//! Letras sincronizadas para la isla dinámica.
//!
//! Fuentes, por orden:
//! 1. Archivo `.lrc` junto a la canción local.
//! 2. Letra incrustada en las etiquetas (USLT / LYRICS / ©lyr), en formato LRC o texto plano.
//! 3. Subtítulos de YouTube, con el método de subtitle-grabber (github.com/SudoMeke/subtitle-grabber):
//!    yt-dlp lista `subtitles` (oficiales) y `automatic_captions`, se descartan las traducciones
//!    automáticas (`tlang=`) y se elige una pista. Aquí se pide el formato `json3`, que trae el tiempo
//!    de cada palabra (para el efecto karaoke).
//! 4. LRCLIB (lrclib.net), base de datos abierta de letras sincronizadas (opcional).
//!
//! El resultado se guarda en caché en ~/.cache/MusicFine/lyrics.
use crate::model::{Source, Track};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Word {
    pub t: f64,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Line {
    pub start: f64,
    pub end: f64,
    pub text: String,
    /// Tiempo de cada palabra (si la fuente lo trae: subtítulos automáticos de YouTube).
    #[serde(default)]
    pub words: Vec<Word>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Lyrics {
    pub lines: Vec<Line>,
    pub synced: bool,
    pub source: String,
}

impl Lyrics {
    /// Índice de la línea que suena en `t` (None antes de la primera o en un hueco largo).
    pub fn current(&self, t: f64) -> Option<usize> {
        if !self.synced {
            return None;
        }
        let i = self.lines.partition_point(|l| l.start <= t);
        let i = i.checked_sub(1)?;
        (t <= self.lines[i].end).then_some(i)
    }

    /// Progreso 0..1 dentro de la línea (por palabras si las hay; si no, por tiempo).
    pub fn progress(&self, i: usize, t: f64) -> f32 {
        let l = &self.lines[i];
        if !l.words.is_empty() {
            let done = l.words.iter().filter(|w| w.t <= t).count();
            let chars_total: usize = l.words.iter().map(|w| w.text.chars().count()).sum::<usize>().max(1);
            let chars_done: usize = l.words.iter().take(done).map(|w| w.text.chars().count()).sum();
            // Interpola dentro de la palabra actual para que el relleno avance suave.
            let frac_in = if done > 0 && done < l.words.len() {
                let (a, b) = (l.words[done - 1].t, l.words[done].t);
                let k = ((t - a) / (b - a).max(0.05)).clamp(0.0, 1.0);
                k * l.words[done].text.chars().count() as f64
            } else { 0.0 };
            return ((chars_done as f64 + frac_in) / chars_total as f64).clamp(0.0, 1.0) as f32;
        }
        ((t - l.start) / (l.end - l.start).max(0.1)).clamp(0.0, 1.0) as f32
    }
}

// ── Parsers ──────────────────────────────────────────────────────────────────

fn parse_ts(s: &str) -> Option<f64> {
    // mm:ss(.xx) o hh:mm:ss(.xx)
    let parts: Vec<&str> = s.trim().split(':').collect();
    let secs: f64 = parts.last()?.replace(',', ".").parse().ok()?;
    let mut total = secs;
    let mut mul = 60.0;
    for p in parts.iter().rev().skip(1) {
        total += p.parse::<f64>().ok()? * mul;
        mul *= 60.0;
    }
    Some(total)
}

/// LRC: `[mm:ss.xx]texto`, varias marcas por línea permitidas. Sin marcas → texto plano.
pub fn parse_lrc(text: &str, source: &str) -> Option<Lyrics> {
    let mut lines: Vec<Line> = Vec::new();
    let mut plain: Vec<String> = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end) = stripped.find(']') else { break };
            match parse_ts(&stripped[..end]) {
                Some(t) => stamps.push(t),
                None => { stamps.clear(); rest = ""; break; } // [ar:...], [ti:...] → metadatos
            }
            rest = stripped[end + 1..].trim();
        }
        if stamps.is_empty() {
            if !rest.is_empty() && !raw.trim_start().starts_with('[') { plain.push(rest.to_string()); }
            continue;
        }
        for t in stamps {
            lines.push(Line { start: t, end: 0.0, text: rest.to_string(), words: Vec::new() });
        }
    }
    if lines.is_empty() {
        return (!plain.is_empty()).then(|| Lyrics {
            lines: plain.into_iter().map(|t| Line { start: 0.0, end: 0.0, text: t, words: Vec::new() }).collect(),
            synced: false,
            source: source.into(),
        });
    }
    lines.sort_by(|a, b| a.start.total_cmp(&b.start));
    finish(lines, source)
}

/// Cierra cada línea donde empieza la siguiente (máx. 10 s) y quita las vacías.
fn finish(mut lines: Vec<Line>, source: &str) -> Option<Lyrics> {
    for i in 0..lines.len() {
        let next = lines.get(i + 1).map_or(lines[i].start + 6.0, |n| n.start);
        if lines[i].end <= lines[i].start {
            lines[i].end = next.min(lines[i].start + 10.0);
        } else {
            lines[i].end = lines[i].end.min(next.max(lines[i].start + 0.3));
        }
    }
    lines.retain(|l| !l.text.trim().is_empty());
    (!lines.is_empty()).then(|| Lyrics { lines, synced: true, source: source.into() })
}

/// Subtítulos `json3` de YouTube: eventos con `tStartMs` y segmentos con `tOffsetMs` por palabra.
pub fn parse_json3(data: &str, source: &str) -> Option<Lyrics> {
    let v: serde_json::Value = serde_json::from_str(data).ok()?;
    let mut lines = Vec::new();
    for ev in v["events"].as_array()? {
        let Some(segs) = ev["segs"].as_array() else { continue };
        let t0 = ev["tStartMs"].as_f64().unwrap_or(0.0) / 1000.0;
        let dur = ev["dDurationMs"].as_f64().unwrap_or(0.0) / 1000.0;
        let mut words = Vec::new();
        let mut text = String::new();
        for s in segs {
            let w = s["utf8"].as_str().unwrap_or("");
            if w == "\n" { text.push(' '); continue; }
            let off = s["tOffsetMs"].as_f64().unwrap_or(0.0) / 1000.0;
            text.push_str(w);
            if !w.trim().is_empty() { words.push(Word { t: t0 + off, text: w.to_string() }); }
        }
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        // Quita marcas como [Música] / [Music] / ♪ sueltas.
        let bare = text.trim_matches(|c: char| c == '♪' || c.is_whitespace());
        if bare.is_empty() || (bare.starts_with('[') && bare.ends_with(']')) { continue; }
        let words = if segs.len() > 1 { words } else { Vec::new() };
        lines.push(Line { start: t0, end: t0 + dur, text: text.trim_matches('♪').trim().to_string(), words });
    }
    // Los automáticos repiten la línea anterior mientras "escriben" la nueva: se juntan duplicados.
    lines.dedup_by(|b, a| a.text == b.text);
    finish(lines, source)
}

// ── Fuentes ──────────────────────────────────────────────────────────────────

fn cache_dir() -> PathBuf {
    let d = dirs::cache_dir().unwrap_or_else(|| PathBuf::from(".")).join("MusicFine").join("lyrics");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn cache_key(t: &Track) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{:?}", t.source).hash(&mut h);
    format!("{:016x}", h.finish())
}

fn from_local(path: &Path) -> Option<Lyrics> {
    if let Ok(s) = std::fs::read_to_string(path.with_extension("lrc")) {
        if let Some(l) = parse_lrc(&s, "Archivo .lrc") { return Some(l); }
    }
    use lofty::prelude::*;
    let tf = lofty::read_from_path(path).ok()?;
    for tag in tf.tags() {
        if let Some(s) = tag.get_string(&lofty::prelude::ItemKey::Lyrics) {
            if let Some(l) = parse_lrc(s, "Letra incrustada") { return Some(l); }
        }
    }
    None
}

fn curl(url: &str) -> Option<String> {
    let o = Command::new("curl").args(["-sfL", "--max-time", "15", "-A", "MusicFine"]).arg(url).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Elige la pista de subtítulos como subtitle-grabber: primero oficiales, luego automáticos sin
/// traducir; dentro de cada grupo, el idioma preferido y después el original del vídeo.
fn pick_caption(info: &serde_json::Value, pref: &str) -> Option<(String, bool)> {
    let pick = |group: &serde_json::Value, auto: bool| -> Option<String> {
        let map = group.as_object()?;
        let mut langs: Vec<(&String, &serde_json::Value)> = map.iter()
            .filter(|(k, _)| k.as_str() != "live_chat")
            .filter(|(_, v)| !auto || v.as_array().map_or(false, |a| a.iter().all(|f| !f["url"].as_str().unwrap_or("").contains("tlang="))))
            .collect();
        let orig = info["language"].as_str().unwrap_or("");
        let rank = |k: &str| {
            let base = k.split(['-', '_']).next().unwrap_or(k);
            if k.ends_with("-orig") { 0 } else if !pref.is_empty() && base == pref { 1 } else if !orig.is_empty() && base == orig { 2 } else { 3 }
        };
        langs.sort_by_key(|(k, _)| rank(k));
        let (_, formats) = langs.first()?;
        formats.as_array()?.iter().find(|f| f["ext"] == "json3").and_then(|f| f["url"].as_str()).map(String::from)
    };
    pick(&info["subtitles"], false).map(|u| (u, false)).or_else(|| pick(&info["automatic_captions"], true).map(|u| (u, true)))
}

fn from_youtube(id: &str, browser: &str, pref: &str) -> Option<Lyrics> {
    let mut c = Command::new("yt-dlp");
    c.args(["--dump-json", "--skip-download", "--no-warnings", "--no-playlist"]);
    c.args(crate::youtube::session_args(browser));
    let out = c.arg(format!("https://www.youtube.com/watch?v={id}")).output().ok()?;
    let info: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let (url, auto) = pick_caption(&info, pref)?;
    let data = curl(&url)?;
    parse_json3(&data, if auto { "Subtítulos automáticos de YouTube" } else { "Subtítulos de YouTube" })
}

fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

/// Títulos de YouTube como «Artista - Canción (Official Video) [4K]» → (artista, canción).
pub fn clean_title(t: &Track) -> (String, String) {
    let mut s = String::new();
    let mut depth = 0;
    for c in t.title.chars() {
        match c {
            '(' | '[' | '【' => depth += 1,
            ')' | ']' | '】' => depth = (depth - 1).max(0),
            _ if depth == 0 => s.push(c),
            _ => {}
        }
    }
    let lower = s.to_lowercase();
    let cut = ["official video", "video oficial", "lyric video", "lyrics", "letra", "audio", " ft.", " feat."]
        .iter().filter_map(|k| lower.find(k)).min().unwrap_or(s.len());
    let s = s[..cut].trim().trim_end_matches(['-', '|', '/']).trim().to_string();
    let artist = t.artist.trim_end_matches(" - Topic").trim_end_matches("VEVO").trim().to_string();
    match s.split_once(" - ").or_else(|| s.split_once(" – ")) {
        Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
        None => (artist, s),
    }
}

fn from_lrclib(t: &Track) -> Option<Lyrics> {
    let (artist, title) = match t.source { Source::YouTube(_) => clean_title(t), Source::Local(_) => (t.artist.clone(), t.title.clone()) };
    if title.trim().is_empty() { return None; }
    let mut url = format!("https://lrclib.net/api/search?track_name={}", enc(&title));
    if !artist.is_empty() { url.push_str(&format!("&artist_name={}", enc(&artist))); }
    let v: serde_json::Value = serde_json::from_str(&curl(&url)?).ok()?;
    let items = v.as_array()?;
    // La de duración más parecida y, a igualdad, con letra sincronizada.
    let best = items.iter()
        .filter(|i| i["syncedLyrics"].is_string() || i["plainLyrics"].is_string())
        .min_by(|a, b| {
            let d = |i: &serde_json::Value| (i["duration"].as_f64().unwrap_or(0.0) - t.duration).abs() + if i["syncedLyrics"].is_string() { 0.0 } else { 30.0 };
            d(a).total_cmp(&d(b))
        })?;
    if t.duration > 0.0 && (best["duration"].as_f64().unwrap_or(0.0) - t.duration).abs() > 8.0 { return None; }
    best["syncedLyrics"].as_str().or(best["plainLyrics"].as_str()).and_then(|s| parse_lrc(s, "LRCLIB"))
}

/// Bloqueante: llamar desde un hilo.
pub fn fetch(t: &Track, browser: &str, pref_lang: &str, use_lrclib: bool) -> Option<Lyrics> {
    let cache = cache_dir().join(format!("{}.json", cache_key(t)));
    if let Some(l) = std::fs::read_to_string(&cache).ok().and_then(|s| serde_json::from_str::<Lyrics>(&s).ok()) {
        return Some(l);
    }
    let found = match &t.source {
        Source::Local(p) => from_local(p),
        Source::YouTube(id) => from_youtube(id, browser, pref_lang),
    }
    .or_else(|| if use_lrclib { from_lrclib(t) } else { None });
    if let Some(l) = &found {
        if let Ok(s) = serde_json::to_string(l) { let _ = std::fs::write(&cache, s); }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_con_varias_marcas_y_metadatos() {
        let l = parse_lrc("[ar:Camilo]\n[00:01.00]Hola\n[00:05.50][00:20.00]Coro\n[00:09.00]Adiós", "t").unwrap();
        assert!(l.synced);
        let texts: Vec<&str> = l.lines.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(texts, ["Hola", "Coro", "Adiós", "Coro"]);
        assert_eq!(l.current(0.5), None);
        assert_eq!(l.current(6.0), Some(1));
        assert!((l.progress(0, 3.25) - 0.5).abs() < 0.01);
    }

    #[test]
    fn limpia_titulos_de_youtube() {
        let t = |title: &str, ch: &str| Track { title: title.into(), artist: ch.into(), album: String::new(), duration: 0.0, source: Source::YouTube("x".into()) };
        assert_eq!(clean_title(&t("Camilo Sesto - Algo de mí (Audio)", "Camilo Sesto")), ("Camilo Sesto".into(), "Algo de mí".into()));
        assert_eq!(clean_title(&t("Despacito [Official Video] ft. Daddy Yankee", "LuisFonsiVEVO")), ("LuisFonsi".into(), "Despacito".into()));
        assert_eq!(clean_title(&t("Jamás", "Camilo Sesto - Topic")), ("Camilo Sesto".into(), "Jamás".into()));
    }

    #[test]
    fn texto_plano_sin_sincronizar() {
        let l = parse_lrc("Primera\nSegunda", "t").unwrap();
        assert!(!l.synced && l.lines.len() == 2 && l.current(1.0).is_none());
    }

    #[test]
    fn json3_con_palabras_y_sin_marcas_de_musica() {
        let data = r#"{"events":[
            {"tStartMs":0,"dDurationMs":2000,"segs":[{"utf8":"[Música]"}]},
            {"tStartMs":2000,"dDurationMs":3000,"segs":[{"utf8":"algo"},{"utf8":" de","tOffsetMs":500},{"utf8":" mí","tOffsetMs":1000}]},
            {"tStartMs":5000,"dDurationMs":10,"segs":[{"utf8":"\n"}]}
        ]}"#;
        let l = parse_json3(data, "yt").unwrap();
        assert_eq!(l.lines.len(), 1);
        assert_eq!(l.lines[0].text, "algo de mí");
        assert_eq!(l.lines[0].words.len(), 3);
        assert!(l.progress(0, 2.0) < l.progress(0, 3.2));
    }

    #[test]
    fn elige_oficiales_antes_que_automaticos_y_sin_traducciones() {
        let info: serde_json::Value = serde_json::from_str(r#"{
            "language":"es",
            "subtitles":{},
            "automatic_captions":{
                "en":[{"ext":"json3","url":"https://x/tt?tlang=en"}],
                "es":[{"ext":"vtt","url":"https://x/a"},{"ext":"json3","url":"https://x/es"}]
            }}"#).unwrap();
        assert_eq!(pick_caption(&info, "es"), Some(("https://x/es".into(), true)));
        let info2: serde_json::Value = serde_json::from_str(r#"{"subtitles":{"es":[{"ext":"json3","url":"https://x/of"}]},"automatic_captions":{}}"#).unwrap();
        assert_eq!(pick_caption(&info2, "es"), Some(("https://x/of".into(), false)));
    }

    /// Requiere red y el yt-dlp integrado: `cargo test -- --ignored red_`.
    #[test]
    #[ignore]
    fn red_youtube_y_lrclib() {
        crate::ytdlp::init_path();
        let yt = Track { title: "Algo de mí".into(), artist: "Camilo Sesto".into(), album: String::new(), duration: 0.0,
                         source: Source::YouTube("_sTeDba7eHA".into()) };
        let l = from_youtube("kJQP7kiw5Fk", "", "es");
        println!("youtube: {:?}", l.as_ref().map(|l| (l.source.clone(), l.lines.len(), l.lines.iter().take(3).map(|x| x.text.clone()).collect::<Vec<_>>())));
        let local = Track { title: "Algo de Mí".into(), artist: "Camilo Sesto".into(), album: "Camilo Superstar".into(), duration: 243.9,
                            source: Source::Local("/no/existe.flac".into()) };
        let l2 = from_lrclib(&local).expect("lrclib");
        assert!(l2.synced && l2.lines.len() > 10);
        println!("lrclib: {} líneas, 1ª: {}", l2.lines.len(), l2.lines[0].text);
        let _ = yt;
    }
}
