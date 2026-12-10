//! Ajustes: navegación a la izquierda y una página por categoría, al estilo de SourceOpenFilm
//! (cabecera con icono, secciones plegables, filas etiqueta → control, avisos atenuados).
//! También contiene las notas de versión y los créditos.
use super::*;
use crate::settings::Settings;
use crate::widgets::{badge, hint, nav_row, page_header, prop_row, section, toggle};
use crate::{spotify, stream, updater};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum SetCat { General, Playback, Library, YouTube, Spotify, Updates, News, Shortcuts, About }

const NAV: [(SetCat, Icon, &str); 9] = [
    (SetCat::General, Icon::Sliders, "General"),
    (SetCat::Playback, Icon::Note, "Reproducción"),
    (SetCat::Library, Icon::Folder, "Biblioteca"),
    (SetCat::YouTube, Icon::Video, "YouTube"),
    (SetCat::Spotify, Icon::Spotify, "Spotify"),
    (SetCat::Updates, Icon::Download, "Actualizaciones"),
    (SetCat::News, Icon::Star, "Novedades"),
    (SetCat::Shortcuts, Icon::Keyboard, "Atajos"),
    (SetCat::About, Icon::Info, "Acerca de"),
];

/// Notas de versión: (versión, título, cambios). La primera es la más reciente.
pub(super) const PATCH_NOTES: &[(&str, &str, &[&str])] = &[(
    "1.0.0",
    "Primera versión",
    &[
        "Biblioteca unificada: tu música local y las canciones guardadas de YouTube en una sola lista, con filtros por fuente.",
        "Pestañas Biblioteca · Local · YouTube · Spotify, con transiciones animadas.",
        "yt-dlp integrado: se descarga solo la primera vez y se actualiza a diario; no hace falta instalar nada.",
        "Inicio de sesión en YouTube con la sesión de tu navegador: tus playlists, «Me gusta» y «Ver más tarde».",
        "Spotify: instalación del cliente, parche sin anuncios con SpotX-Bash y control desde MusicFine (lo que suena, play/pausa, siguiente).",
        "Portadas desde la etiqueta, la carpeta o la miniatura de YouTube, con fundido al cargar.",
        "EQ dinámico (FFmpeg adynamicequalizer) con presets; EQ y efectos cambian en vivo sin cortes de audio.",
        "Cola manual (solo lo que añades con «+») y continuación automática con la lista de origen.",
        "Isla dinámica con ecualizador animado, pulso al cambiar de canción y progreso suave.",
        "YouTube casi instantáneo: los enlaces de audio se preparan por adelantado y se guardan en caché; mientras carga se ve un indicador en la isla y en la lista.",
        "Calidad del audio de YouTube a elegir: Máxima, Alta, Normal o Ahorro de datos, y se muestra el códec y los kbps que suenan.",
        "Letras sincronizadas en la isla con efecto karaoke: .lrc, etiquetas, subtítulos de YouTube (basado en subtitle-grabber) y LRCLIB.",
        "Actualizaciones automáticas desde GitHub Releases con verificación SHA-256.",
        "Menú de ajustes, atajos de teclado, notas de versión y créditos.",
        "Volumen limitado al 100 % para proteger tus altavoces y oídos.",
        "Corregido: no se podía reproducir nada (locale de libmpv y rutas con espacios).",
    ],
)];

/// Créditos: (nombre, para qué se usa, licencia, URL).
const CREDITS: &[(&str, &str, &str, &str)] = &[
    ("egui / eframe", "Interfaz gráfica", "MIT / Apache-2.0", "https://github.com/emilk/egui"),
    ("mpv", "Motor de reproducción (libmpv)", "GPL-2.0+ / LGPL-2.1+", "https://github.com/mpv-player/mpv"),
    ("libmpv-rs (libmpv2)", "Enlace de Rust con libmpv", "LGPL-2.1", "https://github.com/kohsine/libmpv-rs"),
    ("FFmpeg", "Filtros de audio: EQ, EQ dinámico, reverb, normalización", "LGPL-2.1+ / GPL", "https://github.com/FFmpeg/FFmpeg"),
    ("wry / tao", "Ventana de inicio de sesión de YouTube (WebKitGTK)", "MIT / Apache-2.0", "https://github.com/tauri-apps/wry"),
    ("yt-dlp", "Búsqueda, playlists y streaming de YouTube", "Unlicense", "https://github.com/yt-dlp/yt-dlp"),
    ("subtitle-grabber", "Base para obtener subtítulos de YouTube (letras)", "MIT", "https://github.com/SudoMeke/subtitle-grabber"),
    ("LRCLIB", "Letras sincronizadas abiertas", "Datos abiertos", "https://lrclib.net"),
    ("SpotX-Bash", "Parche sin anuncios del cliente de Spotify (Linux/macOS)", "MIT", "https://github.com/SpotX-Official/SpotX-Bash"),
    ("SpotX", "Parche sin anuncios del cliente de Spotify (Windows)", "MIT", "https://github.com/SpotX-Official/SpotX"),
    ("playerctl", "Control de Spotify por MPRIS", "LGPL-3.0", "https://github.com/altdesktop/playerctl"),
    ("lofty-rs", "Etiquetas y portadas de los archivos", "MIT / Apache-2.0", "https://github.com/Serial-ATA/lofty-rs"),
    ("image", "Decodificación de portadas", "MIT / Apache-2.0", "https://github.com/image-rs/image"),
    ("walkdir", "Escaneo de carpetas", "Unlicense / MIT", "https://github.com/BurntSushi/walkdir"),
    ("rfd", "Diálogo para elegir carpetas", "MIT", "https://github.com/PolyMeilex/rfd"),
    ("serde / serde_json", "Biblioteca y ajustes en JSON", "MIT / Apache-2.0", "https://github.com/serde-rs/json"),
    ("dirs", "Carpetas del sistema", "MIT / Apache-2.0", "https://github.com/soc/dirs-rs"),
    ("ytmdesktop", "Inspiración: cliente de escritorio de YouTube Music", "GPL-3.0", "https://github.com/ytmdesktop/ytmdesktop"),
];

const SHORTCUTS: &[(&str, &str)] = &[
    ("Espacio", "Reproducir / pausar"),
    ("Ctrl + →", "Siguiente"),
    ("Ctrl + ←", "Anterior"),
    ("Ctrl + ↑ / ↓", "Subir / bajar volumen"),
    ("Ctrl + ,", "Abrir ajustes"),
    ("Esc", "Cerrar ajustes / ventanas"),
];

fn bullet(ui: &mut egui::Ui, text: &str, col: Color32) {
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 16.0), egui::Sense::hover());
        ui.painter().circle_filled(r.center(), 2.5, col);
        ui.add(egui::Label::new(RichText::new(text).size(13.0)).wrap());
    });
}

/// Lista de notas de una versión (también la usa la ventana de «Novedades»).
pub(super) fn patch_notes_list(ui: &mut egui::Ui, items: &[&str], col: Color32) {
    for it in items {
        bullet(ui, it, col);
    }
}

fn link_row(ui: &mut egui::Ui, name: &str, role: &str, license: &str, url: &str) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), egui::Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    ui.painter().rect_filled(rect, Rounding::same(theme::radius::MD), theme::BG_WIDGET.gamma_multiply(hov));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(10.0, 4.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).strong().size(13.5));
            badge(ui, license, theme::TEXT_MUTED);
        });
        ui.label(RichText::new(role).size(11.5).color(theme::TEXT_MUTED));
    });
    if hov > 0.0 {
        widgets::paint_icon(ui.painter(), Icon::ChevronRight, rect.right_center() - Vec2::new(16.0, 0.0), 12.0, theme::TEXT_MUTED.gamma_multiply(hov));
    }
    if resp.on_hover_text(url).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

fn open_path(p: &std::path::Path) {
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

impl App {
    pub(super) fn save_settings(&self) {
        self.settings.save();
    }

    pub(super) fn draw_settings(&mut self, ui: &mut egui::Ui) {
        let update_ready = matches!(updater::state(), updater::State::Available(_) | updater::State::Installed(_));
        egui::SidePanel::left("settings_nav")
            .resizable(false)
            .exact_width(220.0)
            .frame(egui::Frame::none().fill(theme::BG_PANEL).inner_margin(egui::Margin::same(12.0)).stroke(Stroke::new(1.0_f32, theme::BORDER)))
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    widgets::icon(ui, Icon::Gear, 22.0, theme::ACCENT);
                    ui.label(RichText::new("Ajustes").strong().size(18.0));
                });
                ui.add_space(theme::space::MD);
                ui.spacing_mut().item_spacing.y = 2.0;
                for (cat, ic, label) in NAV {
                    let attention = cat == SetCat::Updates && update_ready;
                    if nav_row(ui, ic, label, self.set_cat == cat, attention).clicked() && self.set_cat != cat {
                        self.set_cat = cat;
                        self.tab_since = Instant::now();
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.label(RichText::new(format!("MusicFine v{}", updater::VERSION)).size(11.5).color(theme::TEXT_MUTED));
                    if widgets::chip(ui, false, "← Volver a la música").clicked() { self.page = Page::Main; }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(theme::BG_DARK))
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("settings_page").auto_shrink([false, false]).show(ui, |ui| {
                    egui::Frame::none().inner_margin(egui::Margin { left: 24.0, right: 24.0, top: 24.0, bottom: 120.0 }).show(ui, |ui| {
                        // Columna centrada con ancho máximo.
                        let avail = ui.available_width();
                        let w = avail.min(760.0);
                        ui.horizontal(|ui| {
                            ui.add_space(((avail - w) / 2.0).max(0.0));
                            ui.vertical(|ui| {
                                ui.set_width(w);
                                let k = self.anim_k();
                                ui.set_opacity(k);
                                ui.add_space(8.0 * (1.0 - k));
                                match self.set_cat {
                                    SetCat::General => self.page_general(ui),
                                    SetCat::Playback => self.page_playback(ui),
                                    SetCat::Library => self.page_library(ui),
                                    SetCat::YouTube => self.page_youtube(ui),
                                    SetCat::Spotify => self.page_spotify(ui),
                                    SetCat::Updates => self.page_updates(ui),
                                    SetCat::News => self.page_news(ui),
                                    SetCat::Shortcuts => self.page_shortcuts(ui),
                                    SetCat::About => self.page_about(ui),
                                }
                            });
                        });
                    });
                });
            });
    }

    fn page_general(&mut self, ui: &mut egui::Ui) {
        let mut reset = false;
        page_header(ui, Icon::Sliders, "General", Some("Cómo arranca y se comporta MusicFine"), |ui| {
            if widgets::chip(ui, false, "Restablecer ajustes").clicked() { reset = true; }
        });
        let before = self.settings.clone();
        section(ui, "gen_start", Icon::List, "Inicio", None, true, |ui| {
            prop_row(ui, "Pestaña al abrir", |ui| {
                for (i, (_, label)) in TABS.iter().enumerate() {
                    if widgets::chip(ui, self.settings.start_tab == i as u8, label).clicked() { self.settings.start_tab = i as u8; }
                }
            });
            prop_row(ui, "Animaciones", |ui| { toggle(ui, &mut self.settings.animations); });
            hint(ui, "Desactívalas si prefieres una interfaz sin movimiento o tu equipo va justo.");
        });
        section(ui, "gen_vol", Icon::Note, "Volumen", None, true, |ui| {
            prop_row(ui, "Volumen", |ui| {
                let r = ui.add(egui::Slider::new(&mut self.volume, 0.0..=VOLUME_MAX).suffix(" %").trailing_fill(true));
                if r.changed() {
                    if let Some(p) = &self.player { p.set_volume(self.volume); }
                    self.settings.volume = self.volume;
                }
            });
            hint(ui, "El máximo es 100 %: MusicFine nunca amplifica por encima del volumen original.");
        });
        if reset {
            let seen = self.settings.last_seen_version.clone();
            self.settings = Settings { last_seen_version: seen, ..Settings::default() };
            self.toast("Ajustes restablecidos", ToastKind::Info);
        }
        if self.settings != before || reset { self.save_settings(); }
    }

    fn page_playback(&mut self, ui: &mut egui::Ui) {
        page_header(ui, Icon::Note, "Reproducción", Some("Cola, efectos y EQ dinámico"), |_| {});
        let before = self.settings.clone();
        section(ui, "pb_queue", Icon::List, "Al terminar una canción", None, true, |ui| {
            prop_row(ui, "Seguir con la lista", |ui| { toggle(ui, &mut self.settings.autoplay); });
            hint(ui, "Primero suena tu cola (lo que añades con «+»); si está vacía y esto está activo, sigue la lista desde la que elegiste la canción.");
        });
        section(ui, "pb_dyn", Icon::Sliders, "EQ dinámico", Some("adynamicequalizer"), true, |ui| {
            prop_row(ui, "Activado", |ui| { toggle(ui, &mut self.fx.dyn_on); });
            prop_row(ui, "Perfil", |ui| {
                for (i, (name, _)) in DYN_PRESETS.iter().enumerate() {
                    if widgets::chip(ui, self.fx.dyn_preset as usize == i, name).clicked() { self.fx.dyn_preset = i as u8; self.fx.dyn_on = true; }
                }
            });
            prop_row(ui, "Intensidad", |ui| { ui.add(egui::Slider::new(&mut self.fx.dyn_amount, 0.0..=100.0).suffix(" %")); });
            hint(ui, "Cada banda (retumbe, barro, dureza, sibilancia) solo recorta cuando esa zona se dispara, así que la mezcla se mantiene natural. Los cambios se aplican en vivo, sin cortes.");
        });
        section(ui, "pb_lyrics", Icon::List, "Letras", None, true, |ui| {
            prop_row(ui, "Mostrar en la isla", |ui| { toggle(ui, &mut self.settings.lyrics); });
            prop_row(ui, "Idioma de subtítulos de YouTube", |ui| {
                for (code, label) in [("es", "Español"), ("en", "Inglés"), ("", "Original")] {
                    if widgets::chip(ui, self.settings.lyrics_lang == code, label).clicked() { self.settings.lyrics_lang = code.into(); }
                }
            });
            prop_row(ui, "Buscar en LRCLIB", |ui| { toggle(ui, &mut self.settings.lyrics_lrclib); });
            hint(ui, "Orden: archivo .lrc junto a la canción → letra incrustada en las etiquetas → subtítulos del vídeo de YouTube (método de subtitle-grabber) → LRCLIB. LRCLIB recibe el título, el artista y la duración de la canción.");
            if widgets::chip(ui, false, "Borrar caché de letras").clicked() {
                let dir = dirs::cache_dir().unwrap_or_default().join("MusicFine").join("lyrics");
                let _ = std::fs::remove_dir_all(&dir);
                self.lyrics_for = None;
                self.toast("Caché de letras borrada", ToastKind::Info);
            }
        });
        section(ui, "pb_norm", Icon::Sliders, "Normalización", None, true, |ui| {
            prop_row(ui, "Normalizar al iniciar", |ui| { toggle(ui, &mut self.settings.normalize_default); });
            hint(ui, "Iguala el volumen entre canciones muy fuertes y muy suaves.");
        });
        if self.settings != before { self.save_settings(); }
    }

    fn page_library(&mut self, ui: &mut egui::Ui) {
        page_header(ui, Icon::Folder, "Biblioteca", Some("Carpetas locales y canciones guardadas"), |_| {});
        let mut remove = None;
        let mut add = false;
        let mut rescan = false;
        section(ui, "lib_folders", Icon::Folder, "Carpetas", Some(&format!("{}", self.lib.folders.len())), true, |ui| {
            if self.lib.folders.is_empty() { hint(ui, "Aún no hay carpetas."); }
            for (i, f) in self.lib.folders.iter().enumerate() {
                ui.horizontal(|ui| {
                    widgets::icon(ui, Icon::Folder, 16.0, theme::TEXT_MUTED);
                    ui.add(egui::Label::new(RichText::new(f.display().to_string()).size(13.0)).truncate());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::chip(ui, false, "Quitar").clicked() { remove = Some(i); }
                    });
                });
            }
            ui.horizontal(|ui| {
                if widgets::primary(ui, "Añadir carpeta…").clicked() { add = true; }
                if widgets::chip(ui, false, "Re-escanear").clicked() { rescan = true; }
            });
        });
        let n_saved = self.lib.saved.len();
        let mut clear_saved = false;
        section(ui, "lib_saved", Icon::Heart, "Guardadas de YouTube", Some(&format!("{n_saved}")), true, |ui| {
            hint(ui, "Las canciones que guardas con el corazón aparecen en «Biblioteca» junto a tu música local.");
            if n_saved > 0 && widgets::chip(ui, false, "Quitar todas").clicked() { clear_saved = true; }
        });
        section(ui, "lib_data", Icon::Info, "Datos", None, false, |ui| {
            let dir = crate::library::data_dir();
            prop_row(ui, "Carpeta de datos", |ui| {
                ui.label(RichText::new(dir.display().to_string()).size(12.0).monospace());
                if widgets::chip(ui, false, "Abrir").clicked() { open_path(&dir); }
            });
        });
        if let Some(i) = remove {
            self.lib.folders.remove(i);
            let folders = self.lib.folders.clone();
            self.lib.tracks.retain(|t| matches!(&t.source, Source::Local(p) if folders.iter().any(|f| p.starts_with(f))));
            self.lib_changed();
        }
        if add {
            let picked = rfd::FileDialog::new().pick_folder();
            crate::player::force_c_numeric_locale();
            if let Some(dir) = picked {
                if !self.lib.folders.contains(&dir) { self.lib.folders.push(dir); }
                self.lib.save();
                rescan = true;
            }
        }
        if rescan { self.start_scan(); }
        if clear_saved { self.lib.saved.clear(); self.lib_changed(); }
    }

    fn page_youtube(&mut self, ui: &mut egui::Ui) {
        page_header(ui, Icon::Video, "YouTube", Some("yt-dlp integrado y tu cuenta"), |_| {});
        let before = self.settings.clone();
        let acc_label = if self.yt_connected() { youtube::browser_label(&self.settings.yt_browser).to_string() } else { "sin conectar".to_string() };
        section(ui, "yt_acc", Icon::Video, "Cuenta", Some(&acc_label), true, |ui| {
            self.youtube_login_ui(ui);
            if self.yt_connected() && widgets::chip(ui, false, "Ver mis playlists").clicked() {
                self.load_my_playlists();
                self.page = Page::Main;
                self.set_tab(Tab::YouTube);
                self.yt_mode = 1;
            }
        });
        section(ui, "yt_quality", Icon::Note, "Calidad de audio", Some(stream::QUALITIES[self.settings.yt_quality as usize % 4].1), true, |ui| {
            for (q, name, desc) in stream::QUALITIES {
                ui.horizontal(|ui| {
                    if widgets::chip(ui, self.settings.yt_quality == q.index(), name).clicked() { self.settings.yt_quality = q.index(); }
                    ui.label(RichText::new(desc).size(12.0).color(theme::TEXT_MUTED));
                });
            }
            prop_row(ui, "Adelantar las siguientes", |ui| { toggle(ui, &mut self.settings.prefetch); });
            hint(ui, "Con esto activo, MusicFine prepara en segundo plano las próximas canciones de la cola (y la que tienes bajo el ratón), así que suenan casi al instante. Una canción ya cargada no cambia de calidad hasta la siguiente. Con la sesión de YouTube Premium conectada, «Máxima» puede llegar a 256 kbps.");
        });
        section(ui, "yt_dlp", Icon::Download, "yt-dlp", None, true, |ui| {
            let (txt, col) = match ytdlp::state() {
                ytdlp::State::Checking => ("Comprobando…".to_string(), theme::TEXT_MUTED),
                ytdlp::State::Downloading => ("Descargando…".to_string(), theme::AMBER),
                ytdlp::State::Ready { version, bundled } => (format!("{version} · {}", if bundled { "integrado" } else { "del sistema" }), theme::GREEN),
                ytdlp::State::Failed(e) => (e, theme::DANGER),
            };
            prop_row(ui, "Estado", |ui| {
                badge(ui, &txt, col);
                if widgets::chip(ui, false, "Actualizar ahora").clicked() { ytdlp::update_now(); }
            });
            prop_row(ui, "Actualizar solo (1 vez al día)", |ui| { toggle(ui, &mut self.settings.ytdlp_auto_update); });
            prop_row(ui, "Resultados por búsqueda", |ui| {
                for n in [10u32, 20, 50] {
                    if widgets::chip(ui, self.settings.yt_results == n, &n.to_string()).clicked() { self.settings.yt_results = n; }
                }
            });
            hint(ui, &format!("Se guarda en {}", ytdlp::bin_dir().display()));
        });
        if self.settings != before {
            self.save_settings();
        }
    }

    fn page_spotify(&mut self, ui: &mut egui::Ui) {
        page_header(ui, Icon::Spotify, "Spotify", Some("Cliente oficial + SpotX"), |_| {});
        self.spotify_setup(ui);
    }

    /// Bloque de instalación / parche / control de Spotify (lo comparten la pestaña y los Ajustes).
    pub(super) fn spotify_setup(&mut self, ui: &mut egui::Ui) {
        let client = *self.spotify_client.get_or_insert_with(spotify::detect);
        section(ui, "sp_client", Icon::Spotify, "Cliente de Spotify", Some(client.map_or("no instalado", |c| c.label())), true, |ui| {
            match client {
                Some(c) => {
                    prop_row(ui, "Estado", |ui| {
                        badge(ui, &format!("Instalado ({})", c.label()), theme::GREEN);
                        if widgets::chip(ui, false, "Abrir Spotify").clicked() { spotify::launch(c); }
                        if widgets::chip(ui, false, "Volver a detectar").clicked() { self.spotify_client = None; }
                    });
                }
                None => {
                    prop_row(ui, "Estado", |ui| {
                        badge(ui, "No instalado", theme::AMBER);
                        if widgets::primary(ui, "Instalar (Flatpak)").clicked() {
                            match spotify::run_in_terminal(spotify::FLATPAK_INSTALL) {
                                Ok(()) => { self.toast("Instalando Spotify en una terminal…", ToastKind::Info); self.spotify_client = None; }
                                Err(e) => self.toast(e, ToastKind::Error),
                            }
                        }
                        if widgets::chip(ui, false, "Volver a detectar").clicked() { self.spotify_client = None; }
                    });
                    hint(ui, "Se instala el cliente oficial desde Flathub. También puedes instalarlo con tu gestor de paquetes (en Arch: spotify-launcher).");
                }
            }
        });
        section(ui, "sp_spotx", Icon::Check, "SpotX (sin anuncios)", Some("SpotX-Bash"), true, |ui| {
            hint(ui, "SpotX modifica el cliente oficial de Spotify para quitar anuncios de audio, banners y vídeo. Se ejecuta el script oficial de SpotX-Bash en una terminal para que veas todo lo que hace. Vuelve a aplicarlo tras cada actualización de Spotify. Úsalo bajo tu responsabilidad: puede ir contra los términos de Spotify.");
            ui.horizontal(|ui| {
                let enabled = client.is_some() && client != Some(spotify::Client::Snap);
                if ui.add_enabled(enabled, egui::Button::new(RichText::new("Aplicar SpotX…").color(Color32::WHITE).strong()).fill(theme::ACCENT).rounding(Rounding::same(theme::radius::MD))).clicked() {
                    self.confirm_spotx = true;
                }
                if widgets::chip(ui, false, "Copiar comando").clicked() {
                    ui.ctx().copy_text(spotify::SPOTX_CMD.to_string());
                    self.toast("Comando copiado", ToastKind::Info);
                }
            });
            ui.label(RichText::new(spotify::SPOTX_CMD).monospace().size(11.5).color(theme::TEXT_MUTED));
            if client == Some(spotify::Client::Snap) {
                hint(ui, "Con Spotify en Snap hay que usar spotx-snap.sh del repositorio de SpotX-Bash (no el comando de una línea).");
            }
        });
        section(ui, "sp_ctl", Icon::Sliders, "Control desde MusicFine", None, true, |ui| {
            let ok = *self.playerctl.get_or_insert_with(spotify::has_playerctl);
            prop_row(ui, "playerctl", |ui| {
                if ok { badge(ui, "Disponible", theme::GREEN); } else { badge(ui, "No instalado", theme::AMBER); }
            });
            hint(ui, "MusicFine muestra qué suena en Spotify y lo controla (play/pausa, siguiente, anterior) con MPRIS. El audio de Spotify lo reproduce el propio cliente: está cifrado y no se puede pasar por el motor de MusicFine.");
        });
    }

    fn page_updates(&mut self, ui: &mut egui::Ui) {
        page_header(ui, Icon::Download, "Actualizaciones", Some(&format!("Releases de github.com/{}", updater::REPO)), |ui| {
            if widgets::chip(ui, false, "Buscar ahora").clicked() { updater::check(); }
        });
        let before = self.settings.clone();
        section(ui, "upd_state", Icon::Download, "Estado", None, true, |ui| {
            prop_row(ui, "Versión instalada", |ui| badge(ui, &format!("v{}", updater::VERSION), theme::ACCENT));
            match updater::state() {
                updater::State::Idle => hint(ui, "Aún no se ha comprobado."),
                updater::State::Checking => { ui.horizontal(|ui| { ui.spinner(); ui.label("Buscando…"); }); }
                updater::State::UpToDate => { prop_row(ui, "Estado", |ui| badge(ui, "Estás al día", theme::GREEN)); }
                updater::State::Available(rel) => {
                    prop_row(ui, "Disponible", |ui| {
                        badge(ui, &format!("v{}", rel.version), theme::AMBER);
                        if widgets::primary(ui, "Descargar e instalar").clicked() { updater::install(rel.clone()); }
                        if !rel.page.is_empty() && widgets::chip(ui, false, "Ver en GitHub").clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(&rel.page)); }
                    });
                    if !rel.notes.trim().is_empty() {
                        ui.add_space(4.0);
                        egui::Frame::none().fill(theme::BG_PANEL).rounding(Rounding::same(theme::radius::LG)).inner_margin(egui::Margin::same(12.0)).show(ui, |ui| {
                            ui.label(RichText::new(&rel.name).strong());
                            ui.add(egui::Label::new(RichText::new(&rel.notes).size(12.5)).wrap());
                        });
                    }
                }
                updater::State::Downloading(rel) => { ui.horizontal(|ui| { ui.spinner(); ui.label(format!("Descargando v{}…", rel.version)); }); }
                updater::State::Installed(v) => {
                    prop_row(ui, "Instalada", |ui| {
                        badge(ui, &format!("v{v} lista"), theme::GREEN);
                        if widgets::primary(ui, "Reiniciar ahora").clicked() { updater::restart(ui.ctx()); }
                    });
                }
                updater::State::Failed(e) => {
                    prop_row(ui, "Error", |ui| badge(ui, "No se pudo", theme::DANGER));
                    hint(ui, e);
                }
            }
        });
        section(ui, "upd_opts", Icon::Sliders, "Opciones", None, true, |ui| {
            prop_row(ui, "Buscar al iniciar", |ui| { toggle(ui, &mut self.settings.check_updates); });
            hint(ui, "Antes de instalar se verifica la suma SHA-256 del release y que el binario nuevo arranque. Nunca se instala nada sin que pulses el botón.");
        });
        if self.settings != before { self.save_settings(); }
    }

    fn page_news(&mut self, ui: &mut egui::Ui) {
        page_header(ui, Icon::Star, "Novedades", Some("Notas de cada versión"), |_| {});
        for (idx, (ver, title, items)) in PATCH_NOTES.iter().enumerate() {
            let latest = idx == 0;
            let heading = format!("{ver}  ·  {title}");
            section(ui, ("pn", *ver), Icon::Star, &heading, latest.then_some("actual"), latest, |ui| {
                patch_notes_list(ui, items, if latest { theme::ACCENT } else { theme::TEXT_MUTED });
            });
        }
    }

    fn page_shortcuts(&mut self, ui: &mut egui::Ui) {
        page_header(ui, Icon::Keyboard, "Atajos de teclado", Some("Funcionan cuando no estás escribiendo en un buscador"), |_| {});
        egui::Grid::new("shortcuts").num_columns(2).spacing([24.0, 10.0]).striped(true).show(ui, |ui| {
            for (k, what) in SHORTCUTS {
                badge(ui, k, theme::ACCENT);
                ui.label(*what);
                ui.end_row();
            }
        });
    }

    fn page_about(&mut self, ui: &mut egui::Ui) {
        page_header(ui, Icon::Info, "Acerca de", None, |_| {});
        egui::Frame::none().fill(theme::BG_CARD).stroke(Stroke::new(1.0_f32, theme::BORDER)).rounding(Rounding::same(theme::radius::XL))
            .inner_margin(egui::Margin::same(18.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(52.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, Rounding::same(14.0), theme::ACCENT.linear_multiply(0.25));
                    widgets::eq_bars(ui.painter(), r.center(), 26.0, theme::ACCENT, ui.input(|i| i.time), true);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("MusicFine").strong().size(22.0));
                        ui.horizontal(|ui| { badge(ui, &format!("v{}", updater::VERSION), theme::ACCENT); badge(ui, "GPL-3.0-or-later", theme::TEXT_MUTED); });
                    });
                });
                ui.add_space(theme::space::MD);
                ui.add(egui::Label::new(RichText::new(
                    "Una mega biblioteca de música de código abierto: tu música local, YouTube y Spotify en un solo reproductor, con isla dinámica, ecualizador, EQ dinámico y efectos.").size(13.5)).wrap());
                ui.add_space(theme::space::MD);
                ui.horizontal_wrapped(|ui| {
                    let repo = format!("https://github.com/{}", updater::REPO);
                    if widgets::primary(ui, "Código fuente").clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(&repo)); }
                    if widgets::chip(ui, false, "Releases").clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(format!("{repo}/releases"))); }
                    if widgets::chip(ui, false, "Novedades").clicked() { self.set_cat = SetCat::News; }
                });
            });
        ui.add_space(theme::space::LG);
        section(ui, "about_credits", Icon::Heart, "Créditos", Some("proyectos de código abierto que usa MusicFine"), true, |ui| {
            for (name, role, license, url) in CREDITS {
                link_row(ui, name, role, license, url);
            }
            ui.add_space(theme::space::SM);
            hint(ui, "YouTube y Spotify son marcas de sus respectivos dueños. MusicFine no está afiliado a ellos.");
        });
    }
}
