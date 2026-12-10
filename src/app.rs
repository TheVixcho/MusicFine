use crate::covers::Covers;
use crate::library::{self, Library};
use crate::model::{fmt_time, Source, Track};
use crate::player::{Fx, Player, DYN_PRESETS, EQ_PRESETS};
use crate::settings::Settings;
use crate::{spotify, updater};
use crate::theme;
use crate::stream::{self, Quality};
use crate::widgets::{self, ease_out, Icon};
use crate::{youtube, ytdlp};
use eframe::egui::{self, Align2, Color32, Id, RichText, Rounding, Stroke, Vec2};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

#[path = "settings_ui.rs"]
mod settings_ui;
#[path = "youtube_login.rs"]
mod youtube_login;
use settings_ui::SetCat;

#[derive(PartialEq, Clone, Copy)]
enum Page { Main, Settings }
use std::time::{Duration, Instant};

#[derive(PartialEq, Clone, Copy)]
enum Tab { All, Local, YouTube, Spotify }

const TABS: [(Tab, &str); 4] = [(Tab::All, "Biblioteca"), (Tab::Local, "Local"), (Tab::YouTube, "YouTube"), (Tab::Spotify, "Spotify")];

/// Filtro por fuente dentro de la Biblioteca.
#[derive(PartialEq, Clone, Copy)]
enum Filter { All, Local, YouTube }

#[derive(Clone, Copy)]
enum ToastKind { Info, Error }

enum Act { Play(usize), PlayNext(usize), Enqueue(usize), ToggleSave(usize), Prefetch(usize) }

const ROW_H: f32 = 54.0;
const COVER: f32 = 42.0;
const TOAST_SECS: f32 = 3.5;
const VOLUME_MAX: f32 = 100.0;
/// Alto de la franja de letra en la isla.
const LYR_H: f32 = 40.0;

pub struct App {
    settings: Settings,
    page: Page,
    set_cat: SetCat,
    /// Ventana de novedades tras instalar una versión nueva.
    show_news: bool,
    confirm_spotx: bool,
    lib: Library,
    /// Caché de la Biblioteca combinada (local + guardadas); se rehace al cambiar algo.
    merged: Vec<Track>,
    player: Option<Player>,
    covers: Covers,
    /// Pista sonando ahora.
    now: Option<Track>,
    /// Lista desde la que se eligió la pista. No se muestra: sirve para seguir con la siguiente
    /// cuando la cola está vacía.
    context: Vec<Track>,
    ctx_pos: usize,
    /// De dónde viene la lista actual («Biblioteca», «Local», el nombre de una playlist…).
    ctx_name: String,
    /// Cola manual: solo lo que el usuario añade con «+».
    queue: Vec<Track>,
    history: Vec<Track>,
    tab: Tab,
    /// Momento del último cambio de pestaña (animación de entrada de la vista).
    tab_since: Instant,
    filter: Filter,
    search: String,
    yt_query: String,
    yt_results: Vec<Track>,
    yt_rx: Option<Receiver<Result<Vec<Track>, String>>>,
    scan_rx: Option<Receiver<Vec<Track>>>,
    fx: Fx,
    eq_preset: Option<usize>,
    volume: f32,
    studio_tab: u8,
    island_open: bool,
    toast: Option<(String, ToastKind, Instant)>,
    pos: f64,
    dur: f64,
    paused: bool,
    /// Evita saltar dos veces mientras mpv aún reporta el eof de la pista anterior.
    load_grace: Option<Instant>,
    /// Cargas hechas (para saber si `next` encontró algo) y fin de la lista alcanzado.
    loads: u64,
    ended: bool,
    ended_naturally: bool,
    // YouTube con sesión
    browsers: Vec<&'static str>,
    yt_mode: u8, // 0 Buscar · 1 Mis playlists
    yt_playlists: Vec<youtube::Playlist>,
    yt_pl_rx: Option<Receiver<Result<Vec<youtube::Playlist>, String>>>,
    yt_open: Option<youtube::Playlist>,
    yt_pl_tracks: Vec<Track>,
    yt_tracks_rx: Option<Receiver<Result<Vec<Track>, String>>>,
    // Inicio de sesión de YouTube
    login_rx: Option<Receiver<youtube_login::LoginMsg>>,
    login_errors: Vec<String>,
    login_opened: Option<String>,
    paste_text: String,
    show_paste: bool,
    // Spotify
    spotify_client: Option<Option<spotify::Client>>,
    playerctl: Option<bool>,
    spotify_np: Option<Arc<Mutex<Option<spotify::NowPlaying>>>>,
    /// Autotest (`MUSICFINE_SELFTEST_YT=<id>`): reproduce esa canción en silencio con el código real y registra el estado.
    selftest: Option<(String, Instant, bool)>,
    /// Cargando la canción actual (resolviendo el enlace de YouTube o abriendo el audio).
    loading: Option<Instant>,
    /// Ya se reintentó con un enlace nuevo la canción que no arrancaba.
    load_retried: bool,
    stream_rx: Option<Receiver<(Source, Result<stream::Resolved, String>)>>,
    /// Calidad del audio que suena ahora («Opus · 131 kbps»).
    now_quality: Option<String>,
    // Letras
    lyrics: Option<crate::lyrics::Lyrics>,
    lyrics_for: Option<Source>,
    lyrics_rx: Option<Receiver<(Source, Option<crate::lyrics::Lyrics>)>>,
    lyr_line: Option<usize>,
    lyr_prev: Option<usize>,
    lyr_changed: Instant,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        let (player, err) = match Player::new() {
            Ok(p) => (Some(p), None),
            Err(e) => (None, Some(e)),
        };
        let lib = Library::load();
        let merged = lib.merged();
        let settings = Settings::load();
        ytdlp::start(settings.ytdlp_auto_update);
        if settings.check_updates { updater::check(); }
        let tab = TABS.get(settings.start_tab as usize).map_or(Tab::All, |t| t.0);
        let show_news = settings.last_seen_version != updater::VERSION;
        let mut fx = Fx::default();
        fx.normalize = settings.normalize_default;
        let volume = settings.volume.clamp(0.0, VOLUME_MAX);
        let mut app = Self {
            // `musicfine --settings` abre directamente los Ajustes.
            page: if std::env::args().any(|a| a == "--settings") { Page::Settings } else { Page::Main },
            set_cat: SetCat::General,
            show_news,
            confirm_spotx: false,
            browsers: youtube::installed_browsers(),
            yt_mode: 0,
            yt_playlists: Vec::new(),
            yt_pl_rx: None,
            yt_open: None,
            yt_pl_tracks: Vec::new(),
            yt_tracks_rx: None,
            login_rx: None,
            login_errors: Vec::new(),
            login_opened: None,
            paste_text: String::new(),
            show_paste: false,
            spotify_client: None,
            playerctl: None,
            spotify_np: None,
            selftest: std::env::var("MUSICFINE_SELFTEST_YT").ok().map(|id| (id, Instant::now(), false)),
            loading: None,
            load_retried: false,
            stream_rx: None,
            now_quality: None,
            lyrics: None,
            lyrics_for: None,
            lyrics_rx: None,
            lyr_line: None,
            lyr_prev: None,
            lyr_changed: Instant::now(),
            lib,
            merged,
            player,
            covers: Covers::new(),
            now: None,
            context: Vec::new(),
            ctx_pos: 0,
            ctx_name: String::new(),
            queue: Vec::new(),
            history: Vec::new(),
            tab,
            tab_since: Instant::now(),
            filter: Filter::All,
            search: String::new(),
            yt_query: String::new(),
            yt_results: Vec::new(),
            yt_rx: None,
            scan_rx: None,
            fx,
            eq_preset: Some(0),
            volume,
            studio_tab: 0,
            island_open: false,
            toast: None,
            pos: 0.0,
            dur: 0.0,
            paused: false,
            load_grace: None,
            loads: 0,
            ended: false,
            ended_naturally: false,
            settings,
        };
        if let Some(p) = &app.player {
            p.set_volume(app.volume);
            p.set_youtube_browser(&app.settings.yt_browser);
        }
        if let Some(e) = err { app.toast(e, ToastKind::Error); }
        app
    }

    fn toast(&mut self, msg: impl Into<String>, kind: ToastKind) {
        let msg = msg.into();
        if self.selftest.is_some() { eprintln!("[selftest] aviso: {msg}"); }
        self.toast = Some((msg, kind, Instant::now()));
    }

    /// Progreso 0→1 de la animación de entrada de la vista actual (1 si las animaciones están apagadas).
    fn anim_k(&self) -> f32 {
        if !self.settings.animations { return 1.0; }
        ease_out(self.tab_since.elapsed().as_secs_f32() / 0.25)
    }
    fn anim_since(&self) -> f32 {
        if self.settings.animations { self.tab_since.elapsed().as_secs_f32() } else { 99.0 }
    }

    fn set_tab(&mut self, t: Tab) {
        self.page = Page::Main;
        if self.tab != t {
            self.tab = t;
            self.tab_since = Instant::now();
        }
    }

    fn lib_changed(&mut self) {
        self.lib.save();
        self.merged = self.lib.merged();
    }

    fn quality(&self) -> Quality {
        Quality::from_index(self.settings.yt_quality)
    }

    /// Resuelve por adelantado las siguientes canciones de YouTube (cola primero, luego la lista de origen).
    fn prefetch_upcoming(&self) {
        if !self.settings.prefetch { return; }
        let (q, session) = (self.quality(), self.settings.yt_browser.as_str());
        let upcoming = self.queue.iter().chain(self.context.iter().skip(self.ctx_pos + 1));
        for t in upcoming.filter(|t| matches!(t.source, Source::YouTube(_))).take(2) {
            if let Source::YouTube(id) = &t.source { stream::prefetch(id, q, session); }
        }
    }

    fn prefetch_track(&self, t: &Track) {
        if let (true, Source::YouTube(id)) = (self.settings.prefetch, &t.source) {
            stream::prefetch(id, self.quality(), &self.settings.yt_browser);
        }
    }

    /// Carga y reproduce una pista. Devuelve false si no se pudo.
    /// Local y YouTube con el enlace ya en caché empiezan al instante; si no, se resuelve en segundo
    /// plano (`loading`) y `poll` carga el audio cuando está listo.
    fn play(&mut self, t: Track, remember: bool) -> bool {
        if matches!(t.source, Source::YouTube(_)) && !youtube::available() {
            let msg = match ytdlp::state() {
                ytdlp::State::Failed(e) => format!("YouTube no disponible: {e}"),
                _ => "yt-dlp se está preparando, inténtalo en unos segundos".into(),
            };
            self.toast(msg, ToastKind::Error);
            return false;
        }
        if let Source::Local(p) = &t.source {
            if !p.exists() {
                self.toast(format!("No se encuentra el archivo: {}", p.display()), ToastKind::Error);
                return false;
            }
        }
        if self.player.is_none() {
            self.toast("El reproductor (libmpv) no está disponible", ToastKind::Error);
            return false;
        }
        let (q, session) = (self.quality(), self.settings.yt_browser.clone());
        let mut quality_label = None;
        let mut pending = None;
        let started = match &t.source {
            Source::Local(_) => self.player.as_ref().unwrap().load(&t.target()),
            Source::YouTube(id) => match stream::cached(id, q, &session) {
                Some(r) => {
                    quality_label = Some(r.label());
                    self.player.as_ref().unwrap().load_stream(&r)
                }
                None => {
                    // Se corta el audio anterior y se resuelve el enlace en segundo plano.
                    self.player.as_ref().unwrap().stop();
                    let (tx, rx) = channel();
                    let (id, src) = (id.clone(), t.source.clone());
                    std::thread::spawn(move || { let _ = tx.send((src, stream::resolve_blocking(&id, q, &session))); });
                    pending = Some(rx);
                    Ok(())
                }
            },
        };
        if let Err(e) = started {
            self.toast(format!("No se pudo reproducir: {e}"), ToastKind::Error);
            return false;
        }
        if remember {
            if let Some(prev) = self.now.take() { self.history.push(prev); }
        }
        self.pos = 0.0;
        self.dur = t.duration;
        self.paused = false;
        self.loading = matches!(t.source, Source::YouTube(_)).then(Instant::now);
        self.stream_rx = pending;
        self.load_retried = !remember && self.load_retried; // un reintento conserva su marca
        self.now_quality = quality_label;
        self.now = Some(t);
        self.load_grace = Some(Instant::now() + Duration::from_millis(1500));
        self.loads += 1;
        self.ended = false;
        self.prefetch_upcoming();
        true
    }

    /// Elegir una pista de una lista: esa lista pasa a ser el contexto (la cola no se toca).
    fn play_from(&mut self, list: Vec<Track>, i: usize) {
        let Some(t) = list.get(i).cloned() else { return };
        self.context = list;
        self.ctx_pos = i;
        self.play(t, true);
    }

    /// Siguiente: primero la cola manual, luego la lista de origen.
    fn next(&mut self) {
        // Primero la cola manual; un elemento que no se puede reproducir se descarta y se pasa al siguiente.
        while !self.queue.is_empty() {
            let t = self.queue.remove(0);
            if self.play(t, true) { return; }
        }
        if self.ended_naturally && !self.settings.autoplay { return; }
        while self.ctx_pos + 1 < self.context.len() {
            self.ctx_pos += 1;
            let t = self.context[self.ctx_pos].clone();
            if self.play(t, true) { return; }
        }
    }
    fn prev(&mut self) {
        if self.pos > 3.0 || self.history.is_empty() {
            if let Some(p) = &self.player { p.seek(0.0); }
            return;
        }
        if let Some(t) = self.history.pop() {
            if let Some(i) = self.context.iter().position(|c| c.source == t.source) { self.ctx_pos = i; }
            self.play(t, false);
        }
    }
    fn toggle_pause(&mut self) {
        if self.now.is_none() { self.next(); return; }
        if let Some(p) = &self.player {
            let now = !p.paused();
            p.set_paused(now);
            self.paused = now;
        }
    }

    fn start_scan(&mut self) {
        if self.lib.folders.is_empty() { return; }
        let folders = self.lib.folders.clone();
        let (tx, rx) = channel();
        std::thread::spawn(move || { let _ = tx.send(library::scan(&folders)); });
        self.scan_rx = Some(rx);
        self.toast("Escaneando biblioteca…", ToastKind::Info);
    }

    fn start_yt_search(&mut self) {
        let q = self.yt_query.trim().to_string();
        if q.is_empty() { return; }
        if !youtube::available() {
            self.toast("yt-dlp se está preparando, inténtalo en unos segundos", ToastKind::Error);
            return;
        }
        let (tx, rx) = channel();
        let (browser, n) = (self.settings.yt_browser.clone(), self.settings.yt_results);
        std::thread::spawn(move || { let _ = tx.send(youtube::search(&q, &browser, n)); });
        self.yt_rx = Some(rx);
        self.yt_mode = 0;
    }

    fn poll(&mut self) {
        if let Some(rx) = &self.scan_rx {
            if let Ok(tracks) = rx.try_recv() {
                let n = tracks.len();
                self.lib.tracks = tracks;
                self.scan_rx = None;
                self.lib_changed();
                self.toast(format!("Biblioteca lista: {n} pistas locales"), ToastKind::Info);
            }
        }
        if let Some(rx) = &self.yt_rx {
            if let Ok(res) = rx.try_recv() {
                self.yt_rx = None;
                match res {
                    Ok(t) => {
                        if let Some(first) = t.first() { self.prefetch_track(first); }
                        self.yt_results = t;
                        self.tab_since = Instant::now();
                    }
                    Err(e) => self.toast(e, ToastKind::Error),
                }
            }
        }
        if let Some(rx) = &self.yt_pl_rx {
            if let Ok(res) = rx.try_recv() {
                self.yt_pl_rx = None;
                match res {
                    Ok(p) => { self.yt_playlists = p; self.tab_since = Instant::now(); }
                    Err(e) => self.toast(e, ToastKind::Error),
                }
            }
        }
        if let Some(rx) = &self.yt_tracks_rx {
            if let Ok(res) = rx.try_recv() {
                self.yt_tracks_rx = None;
                match res {
                    Ok(t) => { self.yt_pl_tracks = t; self.tab_since = Instant::now(); }
                    Err(e) => { self.toast(e, ToastKind::Error); self.yt_open = None; }
                }
            }
        }
        self.poll_login();
        self.poll_stream();
        self.run_selftest();
        self.poll_lyrics();
        let mut finished = false;
        if let (Some(p), true) = (&self.player, self.now.is_some()) {
            self.pos = p.position();
            let d = p.duration();
            if d > 0.0 { self.dur = d; }
            self.paused = p.paused();
            let settled = self.load_grace.map_or(true, |g| Instant::now() >= g);
            finished = !self.ended && settled && p.finished();
        }
        if finished {
            let n = self.loads;
            self.ended_naturally = true;
            self.next();
            self.ended_naturally = false;
            if self.loads == n { self.ended = true; } // fin de la lista: no hay nada más
        }
    }

    /// Recoge el enlace de YouTube resuelto y empieza a sonar; controla cuándo termina la carga.
    fn poll_stream(&mut self) {
        let msg = self.stream_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some((src, res)) = msg {
            self.stream_rx = None;
            if self.now.as_ref().map(|t| &t.source) == Some(&src) {
                let loaded = match (&res, &self.player) {
                    (Ok(r), Some(p)) => p.load_stream(r).map(|_| r.label()),
                    (Err(e), _) => Err(e.clone()),
                    (_, None) => Err("El reproductor no está disponible".into()),
                };
                match loaded {
                    Ok(label) => {
                        self.now_quality = Some(label);
                        self.loading = Some(Instant::now());
                        self.load_grace = Some(Instant::now() + Duration::from_millis(1500));
                    }
                    Err(e) => {
                        self.loading = None;
                        self.toast(format!("No se pudo reproducir: {e}"), ToastKind::Error);
                    }
                }
            }
        }
        // La carga termina cuando mpv ya tiene posición de reproducción; si se queda inactivo, falló.
        if let (Some(since), true, Some(p)) = (self.loading, self.stream_rx.is_none(), &self.player) {
            let el = since.elapsed();
            if el > Duration::from_millis(250) && p.has_position() {
                self.loading = None;
            } else if el > Duration::from_millis(1500) && p.idle() {
                self.loading = None;
                self.toast("No se pudo abrir el audio de esta canción", ToastKind::Error);
            } else if el > Duration::from_secs(8) && !self.load_retried && self.now.as_ref().map_or(false, |t| matches!(t.source, Source::YouTube(_))) {
                // El enlace no arrancó: se descarta y se pide uno nuevo (una sola vez).
                if let Some(Track { source: Source::YouTube(id), .. }) = &self.now {
                    stream::forget(id, self.quality(), &self.settings.yt_browser);
                }
                if let Some(t) = self.now.clone() {
                    self.load_retried = true;
                    self.play(t, false);
                    self.load_retried = true;
                }
            } else if el > Duration::from_secs(40) {
                self.loading = None;
                self.toast("YouTube tarda demasiado en responder", ToastKind::Error);
            }
        }
    }

    /// Pide la letra cuando cambia la canción y sigue qué línea suena.
    fn poll_lyrics(&mut self) {
        let cur = self.now.as_ref().map(|t| t.source.clone());
        if self.settings.lyrics && cur.is_some() && cur != self.lyrics_for {
            let t = self.now.clone().unwrap();
            self.lyrics_for = cur.clone();
            self.lyrics = None;
            self.lyr_line = None;
            self.lyr_prev = None;
            let (tx, rx) = channel();
            let (browser, lang, lrclib) = (self.settings.yt_browser.clone(), self.settings.lyrics_lang.clone(), self.settings.lyrics_lrclib);
            std::thread::spawn(move || {
                let l = crate::lyrics::fetch(&t, &browser, &lang, lrclib);
                let _ = tx.send((t.source.clone(), l));
            });
            self.lyrics_rx = Some(rx);
        }
        if let Some(rx) = &self.lyrics_rx {
            if let Ok((src, l)) = rx.try_recv() {
                self.lyrics_rx = None;
                if Some(&src) == self.lyrics_for.as_ref() { self.lyrics = l; }
            }
        }
        let line = self.lyrics.as_ref().and_then(|l| l.current(self.pos));
        if line != self.lyr_line {
            self.lyr_prev = self.lyr_line;
            self.lyr_line = line;
            self.lyr_changed = Instant::now();
        }
    }

    fn run_selftest(&mut self) {
        let Some((id, t0, started)) = self.selftest.clone() else { return };
        if !started {
            if !youtube::available() { return; } // yt-dlp aún se está preparando
            self.volume = 0.0;
            if let Some(p) = &self.player { p.set_volume(0.0); }
            let t = Track { title: "Autotest".into(), artist: "MusicFine".into(), album: String::new(), duration: 0.0, source: Source::YouTube(id) };
            let ok = self.play(t, true);
            eprintln!("[selftest] play() → {ok}");
            self.selftest = Some((self.selftest.as_ref().unwrap().0.clone(), Instant::now(), true));
            return;
        }
        let el = t0.elapsed().as_secs_f32();
        let p = self.player.as_ref();
        eprintln!("[selftest] t={el:4.1}s pos={:5.2} loading={} pending={} paused={} quality={:?} ended={}",
            self.pos, self.loading.is_some(), self.stream_rx.is_some(), self.paused, self.now_quality, self.ended);
        let _ = p;
        if el > 14.0 {
            let ok = self.pos > 8.0 && self.loading.is_none();
            eprintln!("[selftest] {}", if ok { "OK: el audio avanza" } else { "FALLO: no avanzó" });
            std::process::exit(if ok { 0 } else { 1 });
        }
    }

    fn handle(&mut self, act: Option<Act>, list: &[Track]) {
        match act {
            Some(Act::Play(i)) => {
                self.ctx_name = match self.tab {
                    Tab::All => "Biblioteca".into(),
                    Tab::Local => "Local".into(),
                    Tab::YouTube => self.yt_open.as_ref().map_or("YouTube".to_string(), |p| p.title.clone()),
                    Tab::Spotify => String::new(),
                };
                self.play_from(list.to_vec(), i)
            }
            Some(Act::PlayNext(i)) => {
                let t = list[i].clone();
                self.prefetch_track(&t);
                self.toast(format!("Sonará a continuación: {}", t.title), ToastKind::Info);
                self.queue.insert(0, t);
            }
            Some(Act::Enqueue(i)) => self.enqueue(list[i].clone()),
            Some(Act::Prefetch(i)) => self.prefetch_track(&list[i]),
            Some(Act::ToggleSave(i)) => {
                let saved = self.lib.toggle_saved(&list[i]);
                self.lib_changed();
                self.toast(if saved { "Guardada en tu Biblioteca" } else { "Quitada de tu Biblioteca" }, ToastKind::Info);
            }
            None => {}
        }
    }

    fn enqueue(&mut self, t: Track) {
        let title = t.title.clone();
        self.queue.push(t);
        self.prefetch_upcoming();
        self.toast(format!("En cola: {title}"), ToastKind::Info);
    }

    // ── Vistas ───────────────────────────────────────────────────────────────
    fn search_box(ui: &mut egui::Ui, text: &mut String, hint: &str) -> egui::Response {
        let w = (ui.available_width() * 0.4).clamp(160.0, 320.0);
        ui.add(egui::TextEdit::singleline(text).hint_text(hint).desired_width(w))
    }

    fn header(ui: &mut egui::Ui, title: &str, sub: &str) {
        ui.label(RichText::new(title).strong().size(22.0));
        ui.label(RichText::new(sub).size(12.0).color(theme::TEXT_MUTED));
        ui.add_space(theme::space::SM);
    }

    /// Biblioteca: la playlist definitiva con todo junto (local + YouTube guardado + Spotify más adelante).
    fn view_all(&mut self, ui: &mut egui::Ui, since: f32) {
        let n_local = self.lib.tracks.len();
        let n_yt = self.lib.saved.iter().filter(|t| matches!(t.source, Source::YouTube(_))).count();
        Self::header(ui, "Biblioteca", &format!("{} pistas · {n_local} locales · {n_yt} de YouTube", n_local + n_yt));
        ui.horizontal_wrapped(|ui| {
            Self::search_box(ui, &mut self.search, "Buscar en toda tu biblioteca…");
            for (f, label) in [(Filter::All, "Todo"), (Filter::Local, "Local"), (Filter::YouTube, "YouTube")] {
                if widgets::chip(ui, self.filter == f, label).clicked() && self.filter != f {
                    self.filter = f;
                    self.tab_since = Instant::now();
                }
            }
        });
        ui.add_space(theme::space::SM);
        if self.merged.is_empty() {
            empty(ui, "Tu biblioteca está vacía",
                "Añade carpetas en «Local» o guarda canciones de YouTube con el corazón.");
            return;
        }
        let filter = self.filter;
        let list: Vec<Track> = self.merged.iter()
            .filter(|t| match filter {
                Filter::All => true,
                Filter::Local => matches!(t.source, Source::Local(_)),
                Filter::YouTube => matches!(t.source, Source::YouTube(_)),
            })
            .filter(|t| t.matches(&self.search))
            .cloned()
            .collect();
        if list.is_empty() {
            empty(ui, "Sin resultados", "Prueba con otra búsqueda o filtro.");
            return;
        }
        let act = track_list(ui, &list, self.now.as_ref().map(|t| &t.source), self.paused, self.loading.is_some() || self.stream_rx.is_some(), &self.lib, &mut self.covers, since);
        self.handle(act, &list);
    }

    /// Local: las carpetas del disco.
    fn view_local(&mut self, ui: &mut egui::Ui, since: f32) {
        Self::header(ui, "Local", &format!("{} pistas · {} carpetas", self.lib.tracks.len(), self.lib.folders.len()));
        ui.horizontal_wrapped(|ui| {
            Self::search_box(ui, &mut self.search, "Buscar en tus archivos…");
            if widgets::primary(ui, "Añadir carpeta…").clicked() {
                let picked = rfd::FileDialog::new().pick_folder();
                crate::player::force_c_numeric_locale(); // GTK vuelve a cambiar el locale al abrir el diálogo
                if let Some(dir) = picked {
                    if !self.lib.folders.contains(&dir) { self.lib.folders.push(dir); }
                    self.lib.save();
                    self.start_scan();
                }
            }
            if widgets::chip(ui, false, "Re-escanear").clicked() { self.start_scan(); }
            if self.scan_rx.is_some() { ui.spinner(); }
        });
        ui.add_space(theme::space::SM);
        if self.lib.tracks.is_empty() {
            empty(ui, "No hay música local", "Añade una carpeta con música para empezar.");
            return;
        }
        let list: Vec<Track> = self.lib.tracks.iter().filter(|t| t.matches(&self.search)).cloned().collect();
        let act = track_list(ui, &list, self.now.as_ref().map(|t| &t.source), self.paused, self.loading.is_some() || self.stream_rx.is_some(), &self.lib, &mut self.covers, since);
        self.handle(act, &list);
    }

    fn view_youtube(&mut self, ui: &mut egui::Ui, since: f32) {
        let status = match ytdlp::state() {
            ytdlp::State::Checking => "Comprobando yt-dlp…".to_string(),
            ytdlp::State::Downloading => "Descargando yt-dlp integrado (solo la primera vez)…".to_string(),
            ytdlp::State::Ready { version, bundled } =>
                format!("yt-dlp {version}{}", if bundled { " · integrado, se actualiza solo" } else { " · del sistema" }),
            ytdlp::State::Failed(e) => e,
        };
        Self::header(ui, "YouTube", &status);
        let mut go = false;
        ui.horizontal_wrapped(|ui| {
            let r = Self::search_box(ui, &mut self.yt_query, "Buscar en YouTube…");
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { go = true; }
            if widgets::primary(ui, "Buscar").clicked() { go = true; }
            if self.yt_rx.is_some() || matches!(ytdlp::state(), ytdlp::State::Checking | ytdlp::State::Downloading) { ui.spinner(); }
            if matches!(ytdlp::state(), ytdlp::State::Failed(_)) && widgets::chip(ui, false, "Reintentar").clicked() { ytdlp::retry(); }
        });
        if go { self.start_yt_search(); }
        ui.add_space(theme::space::SM);
        ui.horizontal(|ui| {
            for (m, label) in [(0u8, "Resultados"), (1u8, "Mis playlists")] {
                if widgets::chip(ui, self.yt_mode == m, label).clicked() && self.yt_mode != m {
                    self.yt_mode = m;
                    self.tab_since = Instant::now();
                    if m == 1 && self.yt_playlists.is_empty() && !self.settings.yt_browser.is_empty() && self.yt_pl_rx.is_none() { self.load_my_playlists(); }
                }
            }
        });
        ui.add_space(theme::space::SM);
        if self.yt_mode == 1 { self.view_my_playlists(ui, since); return; }
        if self.yt_results.is_empty() {
            if self.yt_rx.is_none() {
                empty(ui, "Busca música de YouTube", "Pulsa el corazón para guardar una canción en tu Biblioteca.");
            }
            return;
        }
        let list = self.yt_results.clone();
        let act = track_list(ui, &list, self.now.as_ref().map(|t| &t.source), self.paused, self.loading.is_some() || self.stream_rx.is_some(), &self.lib, &mut self.covers, since);
        self.handle(act, &list);
    }

    fn load_my_playlists(&mut self) {
        if !youtube::available() {
            self.toast("yt-dlp se está preparando, inténtalo en unos segundos", ToastKind::Error);
            return;
        }
        let browser = self.settings.yt_browser.clone();
        let (tx, rx) = channel();
        std::thread::spawn(move || { let _ = tx.send(youtube::my_playlists(&browser)); });
        self.yt_pl_rx = Some(rx);
        self.yt_open = None;
    }

    fn open_playlist(&mut self, pl: youtube::Playlist) {
        let browser = self.settings.yt_browser.clone();
        let (tx, rx) = channel();
        let p2 = pl.clone();
        std::thread::spawn(move || { let _ = tx.send(youtube::playlist_tracks(&browser, &p2)); });
        self.yt_tracks_rx = Some(rx);
        self.yt_pl_tracks.clear();
        self.yt_open = Some(pl);
        self.tab_since = Instant::now();
    }

    /// Mis playlists de YouTube (con la sesión del navegador).
    fn view_my_playlists(&mut self, ui: &mut egui::Ui, since: f32) {
        if !self.yt_connected() {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(10.0);
                ui.label(RichText::new("Conecta tu cuenta de YouTube").strong().size(17.0));
                ui.label(RichText::new("Para ver tus playlists, «Me gusta» y «Ver más tarde».").size(12.0).color(theme::TEXT_MUTED));
                ui.add_space(theme::space::MD);
                self.youtube_login_ui(ui);
            });
            return;
        }
        if let Some(pl) = self.yt_open.clone() {
            let mut back = false;
            let mut play_all = false;
            let mut save_all = false;
            ui.horizontal_wrapped(|ui| {
                if widgets::chip(ui, false, "← Playlists").clicked() { back = true; }
                ui.label(RichText::new(&pl.title).strong().size(16.0));
                if self.yt_tracks_rx.is_some() { ui.spinner(); }
                else {
                    ui.label(RichText::new(format!("{} canciones", self.yt_pl_tracks.len())).color(theme::TEXT_MUTED).size(12.0));
                    if widgets::primary(ui, "Reproducir todo").clicked() { play_all = true; }
                    if widgets::chip(ui, false, "Guardar todo en Biblioteca").clicked() { save_all = true; }
                }
            });
            ui.add_space(theme::space::SM);
            if back { self.yt_open = None; self.tab_since = Instant::now(); return; }
            let list = self.yt_pl_tracks.clone();
            if play_all && !list.is_empty() { self.play_from(list.clone(), 0); }
            if save_all {
                let mut n = 0;
                for t in &list { if !self.lib.is_saved(&t.source) { self.lib.saved.push(t.clone()); n += 1; } }
                self.lib_changed();
                self.toast(format!("{n} canciones guardadas en tu Biblioteca"), ToastKind::Info);
            }
            if !list.is_empty() {
                let act = track_list(ui, &list, self.now.as_ref().map(|t| &t.source), self.paused, self.loading.is_some() || self.stream_rx.is_some(), &self.lib, &mut self.covers, since);
                self.handle(act, &list);
            }
            return;
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Sesión: {}", youtube::browser_label(&self.settings.yt_browser))).color(theme::TEXT_MUTED).size(12.0));
            if widgets::chip(ui, false, "Cerrar sesión").clicked() { self.logout_youtube(); }
            if widgets::chip(ui, false, "Actualizar").clicked() { self.load_my_playlists(); }
            if self.yt_pl_rx.is_some() { ui.spinner(); }
        });
        ui.add_space(theme::space::SM);
        if self.yt_playlists.is_empty() {
            if self.yt_pl_rx.is_none() {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    if widgets::primary(ui, "Cargar mis playlists").clicked() { self.load_my_playlists(); }
                });
            }
            return;
        }
        let mut open = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let cols = ((ui.available_width() / 190.0).floor() as usize).max(1);
            let w = (ui.available_width() - (cols as f32 - 1.0) * 12.0) / cols as f32;
            for (row_i, chunk) in self.yt_playlists.chunks(cols).enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for (j, pl) in chunk.iter().enumerate() {
                        let k = ease_out((since - (row_i * cols + j) as f32 * 0.03) / 0.25);
                        if playlist_card(ui, pl, w, k, &mut self.covers).clicked() { open = Some(pl.clone()); }
                    }
                });
                ui.add_space(12.0);
            }
        });
        if let Some(pl) = open { self.open_playlist(pl); }
    }

    fn view_spotify(&mut self, ui: &mut egui::Ui) {
        Self::header(ui, "Spotify", "Cliente oficial de Spotify + SpotX, controlado desde MusicFine");
        if self.spotify_np.is_none() { self.spotify_np = Some(spotify::spawn_poller(ui.ctx().clone())); }
        let np = self.spotify_np.as_ref().and_then(|s| s.lock().unwrap().clone());
        // Tarjeta de "Sonando en Spotify".
        egui::Frame::none().fill(theme::BG_CARD).stroke(Stroke::new(1.0_f32, theme::BORDER)).rounding(Rounding::same(theme::radius::XL))
            .inner_margin(egui::Margin::same(16.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                match &np {
                    Some(np) => {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(84.0), egui::Sense::hover());
                            paint_cover(ui.painter(), r, self.covers.get_url(&np.art_url).as_ref(), theme::radius::LG, theme::GREEN);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    widgets::eq_bars(ui.painter(), ui.cursor().min + Vec2::new(8.0, 8.0), 12.0, theme::GREEN, ui.input(|i| i.time), np.playing);
                                    ui.add_space(20.0);
                                    ui.label(RichText::new(if np.playing { "Sonando en Spotify" } else { "En pausa en Spotify" }).size(11.5).color(theme::GREEN));
                                });
                                ui.add(egui::Label::new(RichText::new(&np.title).strong().size(17.0)).truncate());
                                ui.add(egui::Label::new(RichText::new(format!("{} · {}", np.artist, np.album)).size(12.5).color(theme::TEXT_MUTED)).truncate());
                                ui.horizontal(|ui| {
                                    if widgets::round_btn(ui, Icon::Prev, 30.0, false).clicked() { spotify::control("previous"); }
                                    let ic = if np.playing { Icon::Pause } else { Icon::Play };
                                    if widgets::round_btn(ui, ic, 36.0, true).clicked() { spotify::control("play-pause"); }
                                    if widgets::round_btn(ui, Icon::Next, 30.0, false).clicked() { spotify::control("next"); }
                                    ui.label(RichText::new(format!("{} / {}", fmt_time(np.position), fmt_time(np.length))).size(11.5).color(theme::TEXT_MUTED));
                                });
                            });
                        });
                    }
                    None => {
                        ui.horizontal(|ui| {
                            widgets::icon(ui, Icon::Spotify, 40.0, theme::GREEN);
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Spotify no está abierto").strong().size(15.0));
                                ui.label(RichText::new("Ábrelo y lo que suene aparecerá aquí para controlarlo.").size(12.0).color(theme::TEXT_MUTED));
                            });
                        });
                    }
                }
            });
        ui.add_space(theme::space::MD);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.spotify_setup(ui));
    }

    fn view_queue(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Reproduciendo").strong().size(13.0).color(theme::TEXT_MUTED));
        ui.add_space(4.0);
        match self.now.clone() {
            Some(t) => { mini_row(ui, &t, true, !self.paused && self.loading.is_none(), &mut self.covers); }
            None => { ui.label(RichText::new("Nada").color(theme::TEXT_MUTED).size(12.0)); }
        }
        ui.add_space(theme::space::SM);

        // Lo que sonará después de la canción actual, de la lista de origen.
        let upcoming: Vec<usize> = (self.ctx_pos + 1..self.context.len()).take(40).collect();
        let mut act: Option<QueueAct> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // 1. Cola manual.
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("En cola · {}", self.queue.len())).strong().size(14.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.queue.is_empty() && widgets::chip(ui, false, "Vaciar").clicked() { act = Some(QueueAct::Clear); }
                });
            });
            if self.queue.is_empty() {
                ui.label(RichText::new("Vacía. Usa «+» o clic derecho → «Reproducir a continuación».").color(theme::TEXT_MUTED).size(11.5));
            }
            let n = self.queue.len();
            for (i, t) in self.queue.iter().enumerate() {
                if let Some(a) = queue_row(ui, t, true, i > 0, i + 1 < n, &mut self.covers) { act = Some(match a {
                    QueueAct::Jump(_) => QueueAct::Jump(i), QueueAct::Remove(_) => QueueAct::Remove(i),
                    QueueAct::Up(_) => QueueAct::Up(i), QueueAct::Down(_) => QueueAct::Down(i), other => other }); }
            }
            // 2. Siguientes de la lista.
            if !upcoming.is_empty() {
                ui.add_space(theme::space::MD);
                ui.label(RichText::new("A continuación").strong().size(14.0));
                if !self.ctx_name.is_empty() {
                    ui.label(RichText::new(format!("Desde: {}", self.ctx_name)).size(11.5).color(theme::TEXT_MUTED));
                }
                for i in &upcoming {
                    if let Some(QueueAct::Jump(_)) = queue_row(ui, &self.context[*i], false, false, false, &mut self.covers) {
                        act = Some(QueueAct::JumpContext(*i));
                    }
                }
                if self.context.len() > self.ctx_pos + 1 + upcoming.len() {
                    ui.label(RichText::new(format!("… y {} más", self.context.len() - self.ctx_pos - 1 - upcoming.len())).size(11.5).color(theme::TEXT_MUTED));
                }
            } else if self.queue.is_empty() && self.now.is_some() {
                ui.add_space(theme::space::MD);
                ui.label(RichText::new("No hay nada más después de esta canción.").size(11.5).color(theme::TEXT_MUTED));
            }
        });
        match act {
            Some(QueueAct::Clear) => self.queue.clear(),
            Some(QueueAct::Remove(i)) if i < self.queue.len() => { self.queue.remove(i); }
            Some(QueueAct::Up(i)) if i > 0 && i < self.queue.len() => self.queue.swap(i, i - 1),
            Some(QueueAct::Down(i)) if i + 1 < self.queue.len() => self.queue.swap(i, i + 1),
            Some(QueueAct::Jump(i)) if i < self.queue.len() => { let t = self.queue.remove(i); self.play(t, true); }
            Some(QueueAct::JumpContext(i)) if i < self.context.len() => {
                self.ctx_pos = i;
                let t = self.context[i].clone();
                self.play(t, true);
            }
            _ => {}
        }
    }

    /// Pestañas con una "píldora" que se desliza hasta la seleccionada.
    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let font = egui::FontId::proportional(13.0);
        let mut items = Vec::new();
        for (tab, label) in TABS {
            let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), theme::TEXT);
            let (rect, resp) = ui.allocate_exact_size(galley.size() + Vec2::new(28.0, 12.0), egui::Sense::click());
            items.push((tab, rect, resp, galley));
        }
        let ctx = ui.ctx().clone();
        if let Some((_, sel, _, _)) = items.iter().find(|(t, ..)| *t == self.tab) {
            let x = ctx.animate_value_with_time(Id::new("tab_pill_x"), sel.left(), 0.28);
            let w = ctx.animate_value_with_time(Id::new("tab_pill_w"), sel.width(), 0.28);
            let pill = egui::Rect::from_min_size(egui::pos2(x, sel.top()), Vec2::new(w, sel.height()));
            ui.painter().rect(pill, Rounding::same(theme::radius::PILL), theme::ACCENT.linear_multiply(0.28), Stroke::new(1.0_f32, theme::ACCENT));
        }
        let mut clicked = None;
        for (tab, rect, resp, galley) in items {
            let sel = ctx.animate_bool_with_time(resp.id.with("sel"), tab == self.tab, 0.2);
            let hov = ctx.animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
            let col = widgets::lerp_color(theme::TEXT_MUTED, theme::TEXT, sel.max(hov * 0.7));
            ui.painter().galley(rect.center() - galley.size() / 2.0, galley, col);
            if tab == Tab::Spotify {
                ui.painter().circle_filled(rect.right_top() + Vec2::new(-8.0, 6.0), 3.0, theme::GREEN);
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { clicked = Some(tab); }
        }
        if let Some(t) = clicked { self.set_tab(t); }
    }

    // ── Isla dinámica ────────────────────────────────────────────────────────
    fn island(&mut self, ctx: &egui::Context) {
        let t = ctx.animate_bool_with_time(Id::new("island"), self.island_open, 0.32);
        // Curva con leve rebote al abrir.
        let e = if self.island_open { let x = t - 1.0; 1.0 + x * x * (2.6 * x + 1.6) } else { t * t * (3.0 - 2.0 * t) };
        let has_lyrics = self.settings.lyrics && self.lyrics.as_ref().map_or(false, |l| l.synced) && self.now.is_some();
        let lyr_t = ease_out(ctx.animate_bool_with_time(Id::new("island_lyrics"), has_lyrics, 0.35));
        let w = 620.0 + 120.0 * e;
        let h = 80.0 + 270.0 * e + LYR_H * lyr_t;
        let open_ui = t > 0.55;
        let track = self.now.clone();
        let cover_tex = track.as_ref().and_then(|t| self.covers.get(t));
        let loading = self.loading.is_some() || self.stream_rx.is_some();
        let playing = track.is_some() && !self.paused && !loading;
        let time = ctx.input(|i| i.time);
        // Al cambiar de canción, la isla "respira": un destello que se apaga en 0,6 s.
        let age = self.load_grace.map_or(9.0, |g| 1.5 - g.saturating_duration_since(Instant::now()).as_secs_f32());
        let pulse = if age < 0.6 { ctx.request_repaint(); 1.0 - ease_out(age / 0.6) } else { 0.0 };

        egui::Area::new(Id::new("island_area"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -14.0])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let glow = if playing { 0.55 + 0.15 * ((time * 1.6).sin() as f32) } else { 0.0 };
                let border = if self.fx.eq_on || playing {
                    widgets::lerp_color(theme::BORDER, theme::ACCENT, if self.fx.eq_on { 0.7 } else { glow })
                } else { theme::BORDER };
                egui::Frame::none()
                    .fill(theme::BG_CARD)
                    .stroke(Stroke::new(1.0_f32, border))
                    .rounding(Rounding::same(22.0))
                    .inner_margin(egui::Margin::same(12.0))
                    .shadow(egui::Shadow { offset: Vec2::new(0.0, 6.0), blur: 28.0 + 14.0 * pulse, spread: 0.0,
                        color: widgets::lerp_color(Color32::from_black_alpha(120), theme::ACCENT.linear_multiply(0.5), pulse) })
                    .show(ui, |ui| {
                        ui.set_width(w - 24.0);
                        ui.set_height(h - 24.0);
                        // Cabecera: carátula + título + transporte + plegar
                        ui.horizontal(|ui| {
                            let (cover, _) = ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
                            paint_cover(ui.painter(), cover, cover_tex.as_ref(), theme::radius::LG,
                                if playing { theme::ACCENT } else { theme::TEXT_MUTED });
                            if track.is_some() {
                                let badge = egui::Rect::from_min_size(cover.right_bottom() - Vec2::splat(18.0), Vec2::splat(18.0));
                                ui.painter().rect_filled(badge, Rounding::same(5.0), Color32::from_black_alpha(170));
                                if loading { widgets::spinner(ui.painter(), badge.center(), 5.5, theme::ACCENT, time); }
                                else { widgets::eq_bars(ui.painter(), badge.center(), 10.0, theme::ACCENT, time, playing); }
                            }
                            ui.vertical(|ui| {
                                ui.set_width(w - 24.0 - 44.0 - 8.0 * 6.0 - 4.0 * 40.0 - 20.0);
                                let (title, sub) = match &track {
                                    Some(t) => {
                                        let base = if t.artist.is_empty() { t.source_label().to_string() } else { t.artist.clone() };
                                        let sub = if loading { format!("{base} · Cargando…") }
                                                  else if let Some(q) = &self.now_quality { format!("{base} · {q}") } else { base };
                                        (t.title.clone(), sub)
                                    }
                                    None => ("Nada reproduciéndose".into(), "Elige una pista de tu biblioteca o de YouTube".into()),
                                };
                                ui.add(egui::Label::new(RichText::new(title).strong().size(14.0)).truncate());
                                ui.add(egui::Label::new(RichText::new(sub).size(11.5).color(theme::TEXT_MUTED)).truncate());
                            });
                            if widgets::round_btn(ui, Icon::Prev, 34.0, false).clicked() { self.prev(); }
                            let ic = if self.paused || track.is_none() { Icon::Play } else { Icon::Pause };
                            if widgets::round_btn(ui, ic, 40.0, true).clicked() { self.toggle_pause(); }
                            if widgets::round_btn(ui, Icon::Next, 34.0, false).clicked() { self.next(); }
                            let ch = if self.island_open { Icon::ChevronDown } else { Icon::ChevronUp };
                            if widgets::round_btn(ui, ch, 30.0, false).clicked() { self.island_open = !self.island_open; }
                        });
                        // Progreso (suavizado para que la barra no avance a saltos)
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(fmt_time(self.pos)).size(11.0).color(theme::TEXT_MUTED));
                            let target = if self.dur > 0.0 { (self.pos / self.dur) as f32 } else { 0.0 };
                            let frac = ctx.animate_value_with_time(Id::new("progress"), target, 0.12);
                            if loading {
                                widgets::indeterminate_bar(ui, ui.available_width() - 44.0, time);
                            } else if let Some(f) = widgets::seek_bar(ui, frac, ui.available_width() - 44.0) {
                                if let (Some(p), true) = (&self.player, self.dur > 0.0) { p.seek(f as f64 * self.dur); }
                            }
                            ui.label(RichText::new(fmt_time(self.dur)).size(11.0).color(theme::TEXT_MUTED));
                        });
                        if lyr_t > 0.01 {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), LYR_H * lyr_t), egui::Sense::hover());
                            self.paint_lyric_strip(ui, r, lyr_t, time);
                        }
                        if open_ui {
                            ui.set_opacity(((t - 0.55) / 0.45).clamp(0.0, 1.0));
                            self.studio(ui);
                        }
                    });
            });
    }

    /// Franja de letra en la isla: la línea nueva entra desde abajo, la anterior sube y se desvanece,
    /// y el texto se rellena de color al ritmo de la canción (palabra a palabra si hay tiempos).
    fn paint_lyric_strip(&self, ui: &egui::Ui, r: egui::Rect, alpha: f32, time: f64) {
        let Some(ly) = &self.lyrics else { return };
        let mut p = ui.painter_at(r);
        p.set_opacity(alpha);
        let t = if self.settings.animations { ease_out(self.lyr_changed.elapsed().as_secs_f32() / 0.38) } else { 1.0 };
        if t < 1.0 { ui.ctx().request_repaint(); }
        let font = egui::FontId::proportional(16.0);
        let center = r.center();
        // Línea saliente.
        if let Some(i) = self.lyr_prev {
            if t < 1.0 {
                if let Some(l) = ly.lines.get(i) {
                    let g = p.layout_no_wrap(l.text.clone(), font.clone(), theme::TEXT);
                    let pos = egui::pos2(center.x - g.size().x / 2.0, center.y - g.size().y / 2.0 - 16.0 * t);
                    p.galley(pos, g, theme::TEXT.gamma_multiply(1.0 - t));
                }
            }
        }
        match self.lyr_line.and_then(|i| ly.lines.get(i).map(|l| (i, l))) {
            Some((i, l)) => {
                let mut job = egui::text::LayoutJob::simple_singleline(l.text.clone(), font.clone(), theme::TEXT_MUTED);
                job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 24.0);
                let g = p.layout_job(job);
                let size = g.size();
                let pos = egui::pos2(center.x - size.x / 2.0, center.y - size.y / 2.0 + 14.0 * (1.0 - t));
                let a = t;
                p.galley_with_override_text_color(pos, g.clone(), theme::TEXT_MUTED.gamma_multiply(a));
                // Relleno karaoke: la misma línea en blanco, recortada hasta el progreso.
                let prog = ly.progress(i, self.pos);
                let fill_x = pos.x + size.x * prog;
                let clip = egui::Rect::from_min_max(egui::pos2(pos.x - 2.0, r.top()), egui::pos2(fill_x, r.bottom()));
                let pc = p.with_clip_rect(clip.intersect(r));
                pc.galley_with_override_text_color(pos, g, Color32::WHITE.gamma_multiply(a));
                // Brillo en el borde del relleno.
                if prog > 0.0 && prog < 1.0 {
                    let glow = 0.5 + 0.5 * ((time * 6.0).sin() as f32);
                    p.circle_filled(egui::pos2(fill_x, pos.y + size.y + 3.0), 2.0 + glow, theme::ACCENT.gamma_multiply(a));
                }
            }
            None => {
                // Intro o pausa instrumental: notas animadas.
                widgets::eq_bars(&p, center, 14.0, theme::ACCENT.gamma_multiply(0.8), time, !self.paused);
            }
        }
    }

    /// Pestaña «Letra» de la isla expandida: la letra completa se desplaza sola hasta la línea actual.
    fn lyrics_panel(&mut self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 200.0), egui::Sense::hover());
        let p = ui.painter_at(rect);
        let ly = match (&self.lyrics, self.lyrics_rx.is_some()) {
            (Some(l), _) => l,
            (None, true) => { p.text(rect.center(), Align2::CENTER_CENTER, "Buscando la letra…", egui::FontId::proportional(14.0), theme::TEXT_MUTED); return; }
            (None, false) => {
                let msg = if self.now.is_none() { "Reproduce una canción para ver su letra" } else if self.settings.lyrics { "No encontré la letra de esta canción" } else { "Las letras están desactivadas en Ajustes" };
                p.text(rect.center(), Align2::CENTER_CENTER, msg, egui::FontId::proportional(14.0), theme::TEXT_MUTED);
                return;
            }
        };
        let row = 26.0;
        let target = self.lyr_line.map_or(-1.0, |i| i as f32);
        let cur = ui.ctx().animate_value_with_time(Id::new("lyr_scroll"), target.max(0.0), 0.35);
        for (i, l) in ly.lines.iter().enumerate() {
            let y = rect.center().y + (i as f32 - cur) * row;
            if y < rect.top() - row || y > rect.bottom() + row { continue; }
            let d = (i as f32 - cur).abs();
            let active = Some(i) == self.lyr_line;
            let size = if active { 17.0 } else { 14.0 };
            let col = if active { Color32::WHITE } else { theme::TEXT_MUTED.gamma_multiply((1.0 - d * 0.22).clamp(0.15, 1.0)) };
            let mut job = egui::text::LayoutJob::simple_singleline(l.text.clone(), egui::FontId::proportional(size), col);
            job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 20.0);
            let g = p.layout_job(job);
            p.galley(egui::pos2(rect.center().x - g.size().x / 2.0, y - g.size().y / 2.0), g, col);
        }
        if !ly.synced {
            p.text(rect.left_bottom() + Vec2::new(4.0, -4.0), Align2::LEFT_BOTTOM, "Letra sin sincronizar", egui::FontId::proportional(10.5), theme::AMBER);
        }
        p.text(rect.right_bottom() - Vec2::new(4.0, 4.0), Align2::RIGHT_BOTTOM, &ly.source, egui::FontId::proportional(10.5), theme::TEXT_MUTED);
    }

    /// Estudio de audio: volumen + pestañas Ecualizador / Efectos.
    fn studio(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if widgets::chip(ui, self.studio_tab == 0, "Ecualizador").clicked() { self.studio_tab = 0; }
            if widgets::chip(ui, self.studio_tab == 2, "EQ dinámico").clicked() { self.studio_tab = 2; }
            if widgets::chip(ui, self.studio_tab == 1, "Efectos").clicked() { self.studio_tab = 1; }
            if widgets::chip(ui, self.studio_tab == 3, "Letra").clicked() { self.studio_tab = 3; }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("{:.0} %", self.volume)).size(11.5).color(theme::TEXT_MUTED));
                let r = ui.add(egui::Slider::new(&mut self.volume, 0.0..=VOLUME_MAX).show_value(false).trailing_fill(true));
                ui.label(RichText::new("Volumen").size(11.5).color(theme::TEXT_MUTED));
                if r.changed() { if let Some(p) = &self.player { p.set_volume(self.volume); } }
                if r.drag_stopped() || (r.changed() && !r.dragged()) { self.settings.volume = self.volume; self.save_settings(); }
            });
        });
        ui.add_space(4.0);
        if self.studio_tab == 0 {
            ui.horizontal_wrapped(|ui| {
                if widgets::chip(ui, self.fx.eq_on, if self.fx.eq_on { "EQ: ON" } else { "EQ: OFF" }).clicked() { self.fx.eq_on = !self.fx.eq_on; }
                if widgets::chip(ui, self.fx.normalize, "Normalizar").clicked() { self.fx.normalize = !self.fx.normalize; }
                for (i, (name, bands)) in EQ_PRESETS.iter().enumerate() {
                    if widgets::chip(ui, self.eq_preset == Some(i) && self.fx.eq_on, name).clicked() {
                        self.fx.eq_on = true; self.fx.bands = *bands; self.eq_preset = Some(i);
                    }
                }
            });
            ui.add_space(4.0);
            let names = ["60 Hz", "230 Hz", "910 Hz", "3.6 kHz", "12 kHz"];
            ui.horizontal(|ui| {
                for i in 0..5 {
                    ui.vertical(|ui| {
                        ui.set_width(118.0);
                        ui.label(RichText::new(format!("{}  {:+.0} dB", names[i], self.fx.bands[i])).size(11.0).color(theme::TEXT_MUTED));
                        if ui.add(egui::Slider::new(&mut self.fx.bands[i], -12.0..=12.0).show_value(false)).changed() {
                            self.fx.eq_on = true; self.eq_preset = None;
                        }
                    });
                }
            });
        } else if self.studio_tab == 3 {
            self.lyrics_panel(ui);
        } else if self.studio_tab == 2 {
            ui.horizontal_wrapped(|ui| {
                if widgets::chip(ui, self.fx.dyn_on, if self.fx.dyn_on { "EQ dinámico: ON" } else { "EQ dinámico: OFF" }).clicked() { self.fx.dyn_on = !self.fx.dyn_on; }
                for (i, (name, _)) in DYN_PRESETS.iter().enumerate() {
                    if widgets::chip(ui, self.fx.dyn_on && self.fx.dyn_preset as usize == i, name).clicked() {
                        self.fx.dyn_on = true; self.fx.dyn_preset = i as u8;
                    }
                }
            });
            widgets::fx_slider(ui, "Intensidad", &mut self.fx.dyn_amount);
            // Medidores de cuánto pesa cada banda en el perfil elegido.
            let w = DYN_PRESETS[self.fx.dyn_preset as usize % DYN_PRESETS.len()].1;
            ui.horizontal(|ui| {
                for (i, (name, hz, _)) in crate::player::DYN_BANDS.iter().enumerate() {
                    ui.vertical(|ui| {
                        ui.set_width(130.0);
                        let k = ui.ctx().animate_value_with_time(Id::new(("dynw", i)), if self.fx.dyn_on { w[i] * self.fx.dyn_amount / 100.0 } else { 0.0 }, 0.25);
                        let (r, _) = ui.allocate_exact_size(Vec2::new(120.0, 6.0), egui::Sense::hover());
                        ui.painter().rect_filled(r, Rounding::same(3.0), theme::BG_WIDGET);
                        let mut f = r; f.set_width(r.width() * k);
                        ui.painter().rect_filled(f, Rounding::same(3.0), theme::ACCENT);
                        ui.label(RichText::new(format!("{name} · {} Hz", hz)).size(11.0).color(theme::TEXT_MUTED));
                    });
                }
            });
            ui.label(RichText::new("Recorta solo cuando cada zona se dispara; cambia en vivo, sin cortes.").size(11.0).color(theme::TEXT_MUTED));
        } else {
            ui.horizontal(|ui| {
                for (i, n) in ["Sala", "Capilla", "Catedral"].iter().enumerate() {
                    if widgets::chip(ui, self.fx.room as usize == i, n).clicked() { self.fx.room = i as u8; }
                }
                if widgets::chip(ui, false, "Quitar efectos").clicked() { self.fx.reverb = 0.0; self.fx.echo = 0.0; self.fx.wide = 0.0; }
            });
            widgets::fx_slider(ui, "Reverb", &mut self.fx.reverb);
            widgets::fx_slider(ui, "Eco", &mut self.fx.echo);
            widgets::fx_slider(ui, "Ensanchado", &mut self.fx.wide);
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() { return; }
        let (space, next, prev, up, down, settings, esc) = ctx.input(|i| (
            i.key_pressed(egui::Key::Space),
            i.modifiers.command && i.key_pressed(egui::Key::ArrowRight),
            i.modifiers.command && i.key_pressed(egui::Key::ArrowLeft),
            i.modifiers.command && i.key_pressed(egui::Key::ArrowUp),
            i.modifiers.command && i.key_pressed(egui::Key::ArrowDown),
            i.modifiers.command && i.key_pressed(egui::Key::Comma),
            i.key_pressed(egui::Key::Escape),
        ));
        if space { self.toggle_pause(); }
        if next { self.next(); }
        if prev { self.prev(); }
        if up || down {
            self.volume = (self.volume + if up { 5.0 } else { -5.0 }).clamp(0.0, VOLUME_MAX);
            if let Some(p) = &self.player { p.set_volume(self.volume); }
            self.settings.volume = self.volume;
            self.save_settings();
            self.toast(format!("Volumen {:.0} %", self.volume), ToastKind::Info);
        }
        if settings { self.page = Page::Settings; self.tab_since = Instant::now(); }
        if esc {
            if self.show_news { self.close_news(); }
            else if self.confirm_spotx { self.confirm_spotx = false; }
            else if self.page == Page::Settings { self.page = Page::Main; self.tab_since = Instant::now(); }
        }
    }

    fn close_news(&mut self) {
        self.show_news = false;
        self.settings.last_seen_version = updater::VERSION.to_string();
        self.save_settings();
    }

    /// Ventanas modales: novedades de la versión y confirmación de SpotX.
    fn modals(&mut self, ctx: &egui::Context) {
        let modal = |id: &str, ctx: &egui::Context, add: &mut dyn FnMut(&mut egui::Ui)| {
            let t = ctx.animate_bool_with_time(Id::new((id, "modal")), true, 0.25);
            egui::Area::new(Id::new((id, "dim"))).order(egui::Order::Foreground).fixed_pos(egui::Pos2::ZERO).show(ctx, |ui| {
                let r = ctx.screen_rect();
                ui.allocate_rect(r, egui::Sense::click());
                ui.painter().rect_filled(r, Rounding::ZERO, Color32::from_black_alpha((150.0 * t) as u8));
            });
            egui::Area::new(Id::new((id, "win"))).order(egui::Order::Tooltip).anchor(Align2::CENTER_CENTER, [0.0, 16.0 * (1.0 - ease_out(t))]).show(ctx, |ui| {
                ui.set_opacity(t);
                egui::Frame::none().fill(theme::BG_CARD).stroke(Stroke::new(1.0_f32, theme::BORDER)).rounding(Rounding::same(18.0))
                    .shadow(egui::Shadow { offset: Vec2::new(0.0, 10.0), blur: 40.0, spread: 0.0, color: Color32::from_black_alpha(160) })
                    .inner_margin(egui::Margin::same(22.0)).show(ui, |ui| { ui.set_width(520.0); add(ui); });
            });
        };
        if self.show_news {
            let mut close = false;
            let mut open_notes = false;
            modal("news", ctx, &mut |ui| {
                let (ver, title, items) = settings_ui::PATCH_NOTES[0];
                ui.horizontal(|ui| {
                    widgets::icon(ui, Icon::Star, 26.0, theme::ACCENT);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("Novedades de MusicFine {ver}")).strong().size(18.0));
                        ui.label(RichText::new(title).size(12.0).color(theme::TEXT_MUTED));
                    });
                });
                ui.add_space(theme::space::MD);
                egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| settings_ui::patch_notes_list(ui, items, theme::ACCENT));
                ui.add_space(theme::space::MD);
                ui.horizontal(|ui| {
                    if widgets::primary(ui, "¡A escuchar!").clicked() { close = true; }
                    if widgets::chip(ui, false, "Ver todas las notas").clicked() { open_notes = true; }
                });
            });
            if close || open_notes { self.close_news(); }
            if open_notes { self.page = Page::Settings; self.set_cat = SetCat::News; }
        }
        if self.confirm_spotx {
            let mut run = false;
            let mut cancel = false;
            modal("spotx", ctx, &mut |ui| {
                ui.horizontal(|ui| {
                    widgets::icon(ui, Icon::Spotify, 26.0, theme::GREEN);
                    ui.label(RichText::new("¿Aplicar SpotX a Spotify?").strong().size(18.0));
                });
                ui.add_space(theme::space::SM);
                widgets::hint(ui, "Se abrirá una terminal que descarga y ejecuta el script oficial de SpotX-Bash. Modifica los archivos del cliente de Spotify para quitar anuncios. Cierra Spotify antes de seguir. Puede ir contra los términos de Spotify: úsalo bajo tu responsabilidad.");
                ui.add_space(theme::space::SM);
                ui.label(RichText::new(spotify::SPOTX_CMD).monospace().size(12.0));
                ui.add_space(theme::space::MD);
                ui.horizontal(|ui| {
                    if widgets::primary(ui, "Abrir terminal y aplicar").clicked() { run = true; }
                    if widgets::chip(ui, false, "Cancelar").clicked() { cancel = true; }
                });
            });
            if run {
                match spotify::run_in_terminal(spotify::SPOTX_CMD) {
                    Ok(()) => self.toast("SpotX se está aplicando en la terminal", ToastKind::Info),
                    Err(e) => self.toast(e, ToastKind::Error),
                }
            }
            if run || cancel { self.confirm_spotx = false; }
        }
    }

    /// Aviso que entra deslizándose desde arriba y se desvanece al final.
    fn toast_ui(&mut self, ctx: &egui::Context) {
        let Some((msg, kind, at)) = self.toast.clone() else { return };
        let age = at.elapsed().as_secs_f32();
        if age >= TOAST_SECS { self.toast = None; return; }
        let enter = ease_out(age / 0.25);
        let leave = ease_out((TOAST_SECS - age) / 0.3);
        let a = enter.min(leave);
        let col = match kind { ToastKind::Info => theme::ACCENT, ToastKind::Error => theme::DANGER };
        egui::Area::new(Id::new("toast"))
            .anchor(Align2::CENTER_TOP, [0.0, 34.0 + 24.0 * a])
            .order(egui::Order::Tooltip)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_opacity(a);
                egui::Frame::none().fill(theme::BG_CARD).stroke(Stroke::new(1.0_f32, theme::BORDER)).rounding(Rounding::same(theme::radius::LG))
                    .inner_margin(egui::Margin::symmetric(16.0, 10.0)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(4.0, 18.0), egui::Sense::hover());
                            ui.painter().rect_filled(r, Rounding::same(2.0), col);
                            ui.label(RichText::new(msg).size(13.0));
                        });
                    });
            });
        ctx.request_repaint();
    }
}

// ── Componentes de lista ─────────────────────────────────────────────────────

fn empty(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.add_space(80.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).size(16.0).color(theme::TEXT_MUTED));
        ui.label(RichText::new(sub).size(12.0).color(theme::TEXT_MUTED));
    });
}

/// Texto en una sola línea, recortado con «…» para no pisar lo que hay a la derecha.
fn text_trunc(p: &egui::Painter, pos: egui::Pos2, text: &str, size: f32, color: Color32, max_w: f32) {
    if max_w <= 8.0 { return; }
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), egui::FontId::proportional(size), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w);
    let galley = p.layout_job(job);
    p.galley(pos, galley, color);
}

/// Portada (aparece con un fundido al cargarse) o un marcador con una nota si aún no hay.
fn paint_cover(p: &egui::Painter, rect: egui::Rect, tex: Option<&(egui::TextureHandle, f32)>, rounding: f32, note_col: Color32) {
    let fade = tex.map_or(0.0, |(_, a)| ease_out(*a));
    if fade < 1.0 {
        p.rect_filled(rect, Rounding::same(rounding), theme::BG_WIDGET);
        widgets::paint_icon(p, Icon::Note, rect.center(), rect.height() * 0.4, note_col.gamma_multiply(1.0 - fade));
    }
    if let Some((tex, _)) = tex {
        let mut shape = egui::epaint::RectShape::filled(rect, Rounding::same(rounding), Color32::WHITE.gamma_multiply(fade));
        shape.fill_texture_id = tex.id();
        shape.uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        p.add(shape);
        if fade < 1.0 { p.ctx().request_repaint(); }
    }
}

/// Lista de pistas. `since` = segundos desde que se mostró la vista: las filas entran en cascada.
fn track_list(ui: &mut egui::Ui, tracks: &[Track], playing: Option<&Source>, paused: bool, loading: bool, lib: &Library,
              covers: &mut Covers, since: f32) -> Option<Act> {
    let mut act = None;
    let time = ui.input(|i| i.time);
    let mut animating = false;
    ui.scope(|ui| {
        // Sin espacio entre filas: así show_rows calcula bien qué filas se ven y el scroll no se descuadra.
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, ROW_H, tracks.len(), |ui, range| {
            let first = range.start;
            for i in range {
                let t = &tracks[i];
                let (full, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), egui::Sense::click());
                // Entrada escalonada: cada fila visible aparece un poco después que la anterior.
                let k = ease_out((since - (i - first) as f32 * 0.025) / 0.22);
                if k < 1.0 { animating = true; }
                let rect = full.shrink2(Vec2::new(0.0, 2.0)).translate(Vec2::new(18.0 * (1.0 - k), 0.0));
                let mut p = ui.painter_at(full);
                p.set_opacity(k);

                let is_playing = playing == Some(&t.source);
                let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
                // Si el ratón se queda sobre una canción de YouTube, se va resolviendo su enlace: al pulsar suena al instante.
                let dwell = ui.ctx().animate_bool_with_time(resp.id.with("dwell"), resp.hovered(), 0.25);
                if dwell >= 1.0 && act.is_none() && !is_playing { act = Some(Act::Prefetch(i)); }
                let bg = if is_playing { theme::ACCENT.linear_multiply(0.18) } else { theme::BG_WIDGET.gamma_multiply(hov) };
                p.rect_filled(rect, Rounding::same(theme::radius::MD), bg);

                let cover = egui::Rect::from_min_size(rect.left_top() + Vec2::new(6.0, (rect.height() - COVER) / 2.0), Vec2::splat(COVER));
                paint_cover(&p, cover, covers.get(t).as_ref(), theme::radius::SM, theme::TEXT_MUTED);
                if is_playing {
                    p.rect_filled(cover, Rounding::same(theme::radius::SM), Color32::from_black_alpha(140));
                    if loading { widgets::spinner(&p, cover.center(), 9.0, theme::ACCENT, time); }
                    else { widgets::eq_bars(&p, cover.center(), 18.0, theme::ACCENT, time, !paused); }
                } else if hov > 0.0 {
                    p.rect_filled(cover, Rounding::same(theme::radius::SM), Color32::from_black_alpha((120.0 * hov) as u8));
                    widgets::paint_icon(&p, Icon::Play, cover.center(), 14.0, Color32::WHITE.gamma_multiply(hov));
                }

                // Columna derecha: [♥] [Fuente] [Duración] [+]
                let add = egui::Rect::from_center_size(rect.right_center() - Vec2::new(18.0, 0.0), Vec2::splat(26.0));
                let heart = egui::Rect::from_center_size(rect.right_center() - Vec2::new(146.0, 0.0), Vec2::splat(26.0));
                let right_w = 170.0;
                p.text(rect.right_center() - Vec2::new(44.0, 0.0), Align2::RIGHT_CENTER, fmt_time(t.duration), egui::FontId::proportional(12.0), theme::TEXT_MUTED);
                let src_col = match t.source { Source::YouTube(_) => Color32::from_rgb(255, 92, 92), Source::Local(_) => theme::TEXT_MUTED };
                p.text(rect.right_center() - Vec2::new(96.0, 0.0), Align2::RIGHT_CENTER, t.source_label(), egui::FontId::proportional(10.5), src_col);

                let tx = cover.right() + 12.0;
                let max_w = rect.right() - right_w - tx;
                let title_col = if is_playing { theme::ACCENT } else { theme::TEXT };
                text_trunc(&p, egui::pos2(tx, rect.top() + 9.0), &t.title, 14.0, title_col, max_w);
                let sub = match (t.artist.is_empty(), t.album.is_empty()) {
                    (true, true) => String::from("Artista desconocido"),
                    (false, true) => t.artist.clone(),
                    (true, false) => t.album.clone(),
                    (false, false) => format!("{} · {}", t.artist, t.album),
                };
                text_trunc(&p, egui::pos2(tx, rect.top() + 28.0), &sub, 11.5, theme::TEXT_MUTED, max_w);

                // Guardar en la Biblioteca (solo pistas no locales).
                let mut heart_clicked = false;
                if !matches!(t.source, Source::Local(_)) {
                    let saved = lib.is_saved(&t.source);
                    let hr = ui.interact(heart, resp.id.with("heart"), egui::Sense::click())
                        .on_hover_text(if saved { "Quitar de tu Biblioteca" } else { "Guardar en tu Biblioteca" });
                    let s = ui.ctx().animate_bool_with_time(hr.id.with("saved"), saved, 0.25);
                    let hh = ui.ctx().animate_bool_with_time(hr.id.with("hov"), hr.hovered(), 0.12);
                    // Pequeño "pop" al guardar: crece y vuelve.
                    let pop = 1.0 + 0.35 * (s * std::f32::consts::PI).sin() + 0.1 * hh;
                    let col = widgets::lerp_color(theme::TEXT_MUTED.gamma_multiply(0.6), Color32::from_rgb(255, 82, 120), s.max(hh * 0.5));
                    widgets::paint_icon(&p, Icon::Heart, heart.center(), 13.0 * pop, col);
                    heart_clicked = hr.clicked();
                }

                let add_resp = ui.interact(add, resp.id.with("add"), egui::Sense::click()).on_hover_text("Añadir a la cola");
                let ah = ui.ctx().animate_bool_with_time(add_resp.id.with("hov"), add_resp.hovered(), 0.12);
                let show_add = hov.max(ah);
                if show_add > 0.0 {
                    p.circle_filled(add.center(), 12.0, theme::BG_WIDGET_HOVER.gamma_multiply(ah));
                    p.text(add.center(), Align2::CENTER_CENTER, "+", egui::FontId::proportional(18.0 + 2.0 * ah),
                        widgets::lerp_color(theme::TEXT_MUTED, theme::ACCENT, ah).gamma_multiply(show_add));
                }
                resp.context_menu(|ui| {
                    if ui.button("▶  Reproducir").clicked() { act = Some(Act::Play(i)); ui.close_menu(); }
                    if ui.button("⏭  Reproducir a continuación").clicked() { act = Some(Act::PlayNext(i)); ui.close_menu(); }
                    if ui.button("＋  Añadir al final de la cola").clicked() { act = Some(Act::Enqueue(i)); ui.close_menu(); }
                    if !matches!(t.source, Source::Local(_)) {
                        let label = if lib.is_saved(&t.source) { "♥  Quitar de la Biblioteca" } else { "♥  Guardar en la Biblioteca" };
                        if ui.button(label).clicked() { act = Some(Act::ToggleSave(i)); ui.close_menu(); }
                    }
                });
                if heart_clicked { act = Some(Act::ToggleSave(i)); }
                else if add_resp.clicked() { act = Some(Act::Enqueue(i)); }
                else if resp.clicked() { act = Some(Act::Play(i)); }
                else if dwell >= 1.0 && act.is_none() && !is_playing { act = Some(Act::Prefetch(i)); }
            }
        });
    });
    if animating { ui.ctx().request_repaint(); }
    act
}

/// Tarjeta de playlist (miniatura + título), aparece con fundido y se eleva al pasar el ratón.
fn playlist_card(ui: &mut egui::Ui, pl: &youtube::Playlist, w: f32, k: f32, covers: &mut Covers) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, w * 0.56 + 48.0), egui::Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.15);
    let mut p = ui.painter_at(rect.expand(4.0));
    p.set_opacity(k);
    let r = rect.translate(Vec2::new(0.0, -3.0 * hov + 10.0 * (1.0 - k)));
    p.rect_filled(r, Rounding::same(theme::radius::XL), widgets::lerp_color(theme::BG_CARD, theme::BG_WIDGET, hov));
    let img = egui::Rect::from_min_size(r.min, Vec2::new(w, w * 0.56));
    let tex = pl.thumb.as_deref().and_then(|u| covers.get_url(u));
    if tex.is_some() {
        paint_cover(&p, img, tex.as_ref(), theme::radius::XL, theme::TEXT_MUTED);
    } else {
        p.rect_filled(img, Rounding::same(theme::radius::XL), widgets::lerp_color(theme::ACCENT.linear_multiply(0.25), theme::ACCENT.linear_multiply(0.4), hov));
        let ic = match pl.id.as_str() { "LL" => Icon::Heart, "WL" => Icon::List, _ => Icon::Video };
        widgets::paint_icon(&p, ic, img.center(), 28.0, Color32::WHITE);
    }
    text_trunc(&p, egui::pos2(r.left() + 10.0, img.bottom() + 8.0), &pl.title, 13.5, theme::TEXT, w - 20.0);
    let sub = pl.count.map_or("Playlist".to_string(), |n| format!("{n} canciones"));
    text_trunc(&p, egui::pos2(r.left() + 10.0, img.bottom() + 27.0), &sub, 11.5, theme::TEXT_MUTED, w - 20.0);
    if k < 1.0 { ui.ctx().request_repaint(); }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

enum QueueAct { Jump(usize), JumpContext(usize), Remove(usize), Up(usize), Down(usize), Clear }

/// Fila de la cola. `editable`: al pasar el ratón muestra subir / bajar / quitar. Clic = reproducir ahora.
/// (El índice del `QueueAct` devuelto lo rellena quien llama.)
fn queue_row(ui: &mut egui::Ui, t: &Track, editable: bool, can_up: bool, can_down: bool, covers: &mut Covers) -> Option<QueueAct> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    let p = ui.painter_at(rect);
    p.rect_filled(rect, Rounding::same(theme::radius::MD), theme::BG_WIDGET.gamma_multiply(hov));
    let cover = egui::Rect::from_min_size(rect.left_top() + Vec2::new(4.0, 5.0), Vec2::splat(34.0));
    paint_cover(&p, cover, covers.get(t).as_ref(), theme::radius::SM, theme::TEXT_MUTED);
    // Botones de edición (aparecen al pasar el ratón y le quitan sitio al texto).
    let btn = |i: usize| egui::Rect::from_center_size(rect.right_center() - Vec2::new(14.0 + 22.0 * i as f32, 0.0), Vec2::splat(20.0));
    let (rm, dn, up) = (btn(0), btn(1), btn(2));
    let reserve = if editable && hov > 0.0 { 70.0 } else { 6.0 };
    let tx = cover.right() + 8.0;
    let max_w = rect.right() - tx - reserve;
    text_trunc(&p, egui::pos2(tx, rect.top() + 6.0), &t.title, 12.5, theme::TEXT, max_w);
    let sub = if t.artist.is_empty() { t.source_label().to_string() } else { t.artist.clone() };
    text_trunc(&p, egui::pos2(tx, rect.top() + 23.0), &sub, 11.0, theme::TEXT_MUTED, max_w);
    let mut out = None;
    if editable && hov > 0.0 {
        for (r, glyph, enabled, a) in [(rm, "✕", true, QueueAct::Remove(0)), (dn, "▼", can_down, QueueAct::Down(0)), (up, "▲", can_up, QueueAct::Up(0))] {
            if !enabled { continue; }
            let br = ui.interact(r, resp.id.with(glyph), egui::Sense::click());
            let col = if br.hovered() { theme::ACCENT } else { theme::TEXT_MUTED };
            p.text(r.center(), Align2::CENTER_CENTER, glyph, egui::FontId::proportional(11.5), col.gamma_multiply(hov));
            if br.clicked() { out = Some(a); }
        }
    }
    if out.is_none() && resp.clicked() { out = Some(QueueAct::Jump(0)); }
    out
}

/// Fila compacta para "Reproduciendo".
fn mini_row(ui: &mut egui::Ui, t: &Track, highlight: bool, playing: bool, covers: &mut Covers) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    let p = ui.painter_at(rect);
    let bg = if highlight { theme::ACCENT.linear_multiply(0.18) } else { theme::BG_WIDGET.gamma_multiply(hov) };
    p.rect_filled(rect, Rounding::same(theme::radius::MD), bg);
    let cover = egui::Rect::from_min_size(rect.left_top() + Vec2::new(4.0, 5.0), Vec2::splat(34.0));
    paint_cover(&p, cover, covers.get(t).as_ref(), theme::radius::SM, theme::TEXT_MUTED);
    if highlight {
        p.rect_filled(cover, Rounding::same(theme::radius::SM), Color32::from_black_alpha(140));
        widgets::eq_bars(&p, cover.center(), 14.0, theme::ACCENT, ui.input(|i| i.time), playing);
    }
    let tx = cover.right() + 8.0;
    let max_w = rect.right() - tx - 6.0;
    text_trunc(&p, egui::pos2(tx, rect.top() + 6.0), &t.title, 12.5, if highlight { theme::ACCENT } else { theme::TEXT }, max_w);
    let sub = if t.artist.is_empty() { t.source_label().to_string() } else { t.artist.clone() };
    text_trunc(&p, egui::pos2(tx, rect.top() + 23.0), &sub, 11.0, theme::TEXT_MUTED, max_w);
    resp
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        self.covers.poll(ctx);
        // Eco/reverb reconstruyen el grafo: solo al soltar el ratón. Lo demás cambia en vivo.
        let allow_rebuild = !ctx.input(|i| i.pointer.any_down());
        if let Some(p) = &mut self.player { p.apply_fx(&self.fx, allow_rebuild); }
        self.shortcuts(ctx);

        egui::TopBottomPanel::top("top").exact_height(48.0).frame(egui::Frame::none().fill(theme::BG_PANEL).inner_margin(egui::Margin::symmetric(16.0, 8.0))).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new("MusicFine").strong().size(18.0).color(theme::ACCENT));
                ui.add_space(16.0);
                self.tab_bar(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let r = widgets::round_btn(ui, Icon::Gear, 32.0, self.page == Page::Settings).on_hover_text("Ajustes (Ctrl+,)");
                    if matches!(updater::state(), updater::State::Available(_) | updater::State::Installed(_)) {
                        ui.painter().circle_filled(r.rect.right_top() + Vec2::new(-4.0, 4.0), 4.0, theme::AMBER);
                    }
                    if r.clicked() {
                        self.page = if self.page == Page::Settings { Page::Main } else { Page::Settings };
                        self.tab_since = Instant::now();
                    }
                });
            });
        });
        if self.page == Page::Settings {
            egui::CentralPanel::default().frame(egui::Frame::none().fill(theme::BG_DARK)).show(ctx, |ui| self.draw_settings(ui));
            self.island(ctx);
            self.modals(ctx);
            self.toast_ui(ctx);
            ctx.request_repaint_after(Duration::from_millis(if self.now.is_some() && !self.paused { 33 } else { 250 }));
            return;
        }
        egui::SidePanel::right("queue").default_width(260.0).width_range(200.0..=420.0)
            .frame(egui::Frame::none().fill(theme::BG_PANEL).inner_margin(egui::Margin::same(12.0))).show(ctx, |ui| self.view_queue(ui));
        egui::CentralPanel::default().frame(egui::Frame::none().fill(theme::BG_DARK).inner_margin(egui::Margin { left: 16.0, right: 16.0, top: 12.0, bottom: 110.0 }))
            .show(ctx, |ui| {
                // Transición entre pestañas: la vista entra con un fundido y un leve desplazamiento.
                let since = self.anim_since();
                let k = self.anim_k();
                if k < 1.0 { ctx.request_repaint(); }
                ui.set_opacity(k);
                ui.add_space(10.0 * (1.0 - k));
                match self.tab {
                    Tab::All => self.view_all(ui, since),
                    Tab::Local => self.view_local(ui, since),
                    Tab::YouTube => self.view_youtube(ui, since),
                    Tab::Spotify => self.view_spotify(ui),
                }
            });

        self.island(ctx);
        self.modals(ctx);
        self.toast_ui(ctx);
        // Con algo sonando se repinta a ~30 fps para que las barras y el progreso se muevan suaves.
        let busy = self.now.is_some() && !self.paused;
        let ytdlp_busy = matches!(ytdlp::state(), ytdlp::State::Checking | ytdlp::State::Downloading);
        ctx.request_repaint_after(Duration::from_millis(if busy { 33 } else if ytdlp_busy { 300 } else { 250 }));
    }
}
