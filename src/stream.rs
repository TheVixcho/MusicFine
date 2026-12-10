//! Resolución rápida de audio de YouTube.
//!
//! Reproducir un enlace de YouTube con mpv obliga a ejecutar yt-dlp (≈1,5 s) justo al pulsar play,
//! y mpv lo vuelve a hacer por dentro. Aquí lo hacemos nosotros por adelantado:
//! - `resolve_blocking` pide a yt-dlp la URL directa del audio con la calidad elegida.
//! - Las URLs se guardan en caché hasta poco antes de caducar (YouTube las firma por ~6 h).
//! - `prefetch` las resuelve en segundo plano (siguientes de la cola, canción bajo el ratón, primeros
//!   resultados de una búsqueda), así que al pulsar play ya están listas y el audio empieza al instante.
use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Calidad de streaming de audio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    /// El mejor formato disponible (con YouTube Premium puede llegar a 256 kbps).
    Max,
    /// Hasta ~130 kbps (Opus 251 / AAC 140).
    High,
    /// ~70 kbps (Opus 250).
    Normal,
    /// ~50 kbps: ahorra datos.
    Low,
}

pub const QUALITIES: [(Quality, &str, &str); 4] = [
    (Quality::Max, "Máxima", "El mejor audio disponible (hasta 256 kbps con YouTube Premium)"),
    (Quality::High, "Alta", "~130 kbps · Opus/AAC, equilibrio entre calidad y datos"),
    (Quality::Normal, "Normal", "~70 kbps · conexiones lentas o medidas"),
    (Quality::Low, "Ahorro de datos", "~50 kbps · el mínimo, para conexiones muy limitadas"),
];

impl Quality {
    pub fn from_index(i: u8) -> Self {
        QUALITIES.get(i as usize).map_or(Quality::Max, |q| q.0)
    }
    pub fn index(self) -> u8 {
        QUALITIES.iter().position(|q| q.0 == self).unwrap_or(0) as u8
    }
    /// Selector de formato de yt-dlp. Siempre hay un último recurso para que nunca falle por no existir el formato.
    pub fn selector(self) -> &'static str {
        match self {
            Quality::Max => "bestaudio/best",
            Quality::High => "bestaudio[abr<=160]/bestaudio/best",
            // `protocol=https` evita los formatos HLS (233/234), que no traen códec ni bitrate fiables.
            Quality::Normal => "bestaudio[abr<=80][protocol=https]/bestaudio[abr<=80]/worstaudio/best",
            Quality::Low => "bestaudio[abr<=60][protocol=https]/worstaudio[protocol=https]/worstaudio/best",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Resolved {
    pub url: String,
    pub user_agent: String,
    pub abr: f64,
    pub codec: String,
    pub duration: f64,
    /// Momento (Unix, s) a partir del cual no hay que fiarse de la URL.
    valid_until: u64,
}

impl Resolved {
    /// «Opus · 131 kbps».
    pub fn label(&self) -> String {
        let codec = match self.codec.split('.').next().unwrap_or("") {
            "opus" => "Opus",
            "mp4a" => "AAC",
            "vorbis" => "Vorbis",
            "" | "none" => "Audio",
            other => other,
        };
        if self.abr > 0.0 { format!("{codec} · {:.0} kbps", self.abr) } else { codec.to_string() }
    }
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `expire=1796953967` dentro de la URL firmada.
fn expire_of(url: &str) -> Option<u64> {
    let i = url.find("expire=")? + "expire=".len();
    url[i..].split(['&', '/']).next()?.parse().ok()
}

static CACHE: Mutex<Option<HashMap<String, Resolved>>> = Mutex::new(None);
static INFLIGHT: Mutex<Option<HashSet<String>>> = Mutex::new(None);
const MAX_CACHE: usize = 64;
const MAX_PARALLEL: usize = 2;

fn key(id: &str, q: Quality, session: &str) -> String {
    format!("{id}|{}|{}", q.index(), !session.is_empty())
}

pub fn cached(id: &str, q: Quality, session: &str) -> Option<Resolved> {
    let g = CACHE.lock().unwrap();
    let r = g.as_ref()?.get(&key(id, q, session))?;
    (r.valid_until > now_unix()).then(|| r.clone())
}

fn store(k: String, r: Resolved) {
    let mut g = CACHE.lock().unwrap();
    let map = g.get_or_insert_with(HashMap::new);
    if map.len() >= MAX_CACHE {
        let now = now_unix();
        map.retain(|_, v| v.valid_until > now);
        while map.len() >= MAX_CACHE {
            let Some(oldest) = map.iter().min_by_key(|(_, v)| v.valid_until).map(|(k, _)| k.clone()) else { break };
            map.remove(&oldest);
        }
    }
    map.insert(k, r);
}

/// Interpreta la salida de `yt-dlp -J`.
pub fn parse(json: &[u8]) -> Result<Resolved, String> {
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|_| "Respuesta de yt-dlp no válida".to_string())?;
    // Con un solo formato de audio el enlace está en la raíz; con varios, en requested_formats.
    let f = v["requested_formats"].as_array().and_then(|a| a.iter().find(|f| f["vcodec"] == "none")).unwrap_or(&v);
    let url = f["url"].as_str().filter(|u| !u.is_empty()).ok_or("YouTube no devolvió un enlace de audio")?.to_string();
    let valid_until = expire_of(&url).map_or(now_unix() + 4 * 3600, |e| e.saturating_sub(300)).min(now_unix() + 5 * 3600);
    Ok(Resolved {
        user_agent: f["http_headers"]["User-Agent"].as_str().or(v["http_headers"]["User-Agent"].as_str()).unwrap_or("").to_string(),
        abr: f["abr"].as_f64().unwrap_or(0.0),
        codec: f["acodec"].as_str().unwrap_or("").to_string(),
        duration: v["duration"].as_f64().unwrap_or(0.0),
        valid_until,
        url,
    })
}

/// Bloqueante (llamar desde un hilo). Usa la caché si puede.
pub fn resolve_blocking(id: &str, q: Quality, session: &str) -> Result<Resolved, String> {
    if let Some(r) = cached(id, q, session) {
        return Ok(r);
    }
    // Con la cuenta de Google YouTube a veces no ofrece formatos de audio («Requested format is not
    // available») aunque sin sesión sí los da. El audio no necesita la cuenta: si falla con ella, se
    // reintenta sin sesión, y se recuerda para no perder tiempo con las siguientes canciones.
    let use_session = !session.is_empty() && !SESSION_FAILS.load(Ordering::Relaxed);
    let res = match run(id, q, if use_session { session } else { "" }) {
        Err(_) if use_session => {
            let anon = run(id, q, "");
            if anon.is_ok() { SESSION_FAILS.store(true, Ordering::Relaxed); }
            anon
        }
        other => other,
    };
    let r = res?;
    store(key(id, q, session), r.clone());
    Ok(r)
}

static SESSION_FAILS: AtomicBool = AtomicBool::new(false);

fn run(id: &str, q: Quality, session: &str) -> Result<Resolved, String> {
    let mut c = Command::new("yt-dlp");
    c.args(["-J", "--no-playlist", "--no-warnings", "-f", q.selector()]);
    c.args(crate::youtube::session_args(session));
    c.arg(format!("https://www.youtube.com/watch?v={id}"));
    let out = c.output().map_err(|_| "yt-dlp aún no está listo (se está descargando)".to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
        return Err(crate::youtube::friendly_error(last));
    }
    parse(&out.stdout)
}

/// Olvida una URL (p. ej. si dejó de funcionar) para que la próxima vez se pida una nueva.
pub fn forget(id: &str, q: Quality, session: &str) {
    if let Some(map) = CACHE.lock().unwrap().as_mut() {
        map.remove(&key(id, q, session));
    }
}

/// Resuelve en segundo plano para tener la URL lista (no hace nada si ya está en caché o en curso).
pub fn prefetch(id: &str, q: Quality, session: &str) {
    if cached(id, q, session).is_some() || !crate::ytdlp::ready() {
        return;
    }
    let k = key(id, q, session);
    {
        let mut g = INFLIGHT.lock().unwrap();
        let set = g.get_or_insert_with(HashSet::new);
        if set.contains(&k) || set.len() >= MAX_PARALLEL {
            return;
        }
        set.insert(k.clone());
    }
    let (id, session) = (id.to_string(), session.to_string());
    std::thread::spawn(move || {
        let _ = resolve_blocking(&id, q, &session);
        if let Some(set) = INFLIGHT.lock().unwrap().as_mut() {
            set.remove(&k);
        }
    });
}

/// Cuánto tiempo falta (aprox.) para que caduque una entrada: solo para pruebas.
#[cfg(test)]
fn ttl(r: &Resolved) -> Duration {
    Duration::from_secs(r.valid_until.saturating_sub(now_unix()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectores_y_etiquetas() {
        for (q, _, _) in QUALITIES {
            assert_eq!(Quality::from_index(q.index()), q);
            assert!(q.selector().contains("best")); // siempre hay un último recurso
        }
        assert!(Quality::Normal.selector().starts_with("bestaudio[abr<=80]"));
    }

    #[test]
    fn interpreta_la_respuesta_de_yt_dlp() {
        let exp = now_unix() + 6 * 3600;
        let json = format!(r#"{{"duration":282,"url":"https://r1.googlevideo.com/videoplayback?expire={exp}&x=1",
            "abr":130.862,"acodec":"opus","http_headers":{{"User-Agent":"UA/1.0"}}}}"#);
        let r = parse(json.as_bytes()).unwrap();
        assert_eq!(r.label(), "Opus · 131 kbps");
        assert_eq!(r.user_agent, "UA/1.0");
        // Se queda por debajo del tope de 5 h aunque YouTube dé más.
        assert!(ttl(&r) <= Duration::from_secs(5 * 3600));
        assert!(ttl(&r) > Duration::from_secs(4 * 3600));
        assert!(parse(br#"{"url":""}"#).is_err());
    }

    #[test]
    fn urls_caducadas_no_se_usan() {
        let r = parse(br#"{"url":"https://x/videoplayback?expire=1000","acodec":"opus","abr":50}"#).unwrap();
        store(key("caducada", Quality::Max, ""), r);
        assert!(cached("caducada", Quality::Max, "").is_none());
        let ok = parse(format!(r#"{{"url":"https://x/videoplayback?expire={}"}}"#, now_unix() + 7200).as_bytes()).unwrap();
        store(key("vigente", Quality::Low, "brave"), ok);
        assert!(cached("vigente", Quality::Low, "brave").is_some());
        assert!(cached("vigente", Quality::Max, "brave").is_none()); // otra calidad
    }

    /// Mide tiempos reales (red + yt-dlp + mpv): `cargo test --release -- --ignored --nocapture red_stream`.
    #[test]
    #[ignore]
    fn red_stream_tiempos_y_calidades() {
        crate::ytdlp::init_path();
        std::env::set_var("MUSICFINE_AO", "null");
        let id = "kJQP7kiw5Fk";
        let t0 = std::time::Instant::now();
        let r = resolve_blocking(id, Quality::Max, "").expect("resolver");
        let first = t0.elapsed();
        let t1 = std::time::Instant::now();
        let _ = resolve_blocking(id, Quality::Max, "").unwrap();
        let again = t1.elapsed();
        println!("resolver: {first:?} · desde caché: {again:?} · {}", r.label());
        assert!(again < Duration::from_millis(50), "la caché debe ser instantánea");

        let p = crate::player::Player::new().expect("libmpv");
        let t2 = std::time::Instant::now();
        p.load_stream(&r).expect("load");
        while !p.has_position() && t2.elapsed() < Duration::from_secs(15) { std::thread::sleep(Duration::from_millis(20)); }
        println!("mpv empieza a {:?} de pedir el audio", t2.elapsed());
        assert!(p.has_position(), "mpv no llegó a empezar");
        std::thread::sleep(Duration::from_millis(1200));
        assert!(p.position() > 0.3, "el audio debe avanzar: {}", p.position());

        for q in [Quality::High, Quality::Normal, Quality::Low] {
            let r = resolve_blocking(id, q, "").unwrap();
            println!("{:?}: {}", q, r.label());
            assert!(r.abr > 0.0 && !r.codec.is_empty() && r.codec != "none", "formato sin datos: {q:?}");
        }
    }
}

