//! Asistente para conectar la cuenta de YouTube, en tres pasos:
//! 1. Abrir el enlace de inicio de sesión (o copiarlo y pegarlo en el navegador que quieras).
//! 2. «Detectar sesión»: MusicFine prueba los navegadores instalados y comprueba que YouTube reconoce la sesión.
//! 3. Si el navegador no deja leer sus cookies (cifradas con el llavero, base de datos bloqueada…),
//!    se puede importar o pegar un archivo cookies.txt.
//! MusicFine nunca ve ni guarda tu contraseña.
use super::*;
use crate::widgets::{badge, hint};

pub(super) enum LoginMsg {
    Connected(String),
    Failed(Vec<String>),
}

fn step(ui: &mut egui::Ui, n: u8, title: &str, done: bool) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
        let col = if done { theme::GREEN } else { theme::ACCENT };
        ui.painter().circle_filled(r.center(), 11.0, col.linear_multiply(0.25));
        if done {
            widgets::paint_icon(ui.painter(), Icon::Check, r.center(), 12.0, col);
        } else {
            ui.painter().text(r.center(), Align2::CENTER_CENTER, n.to_string(), egui::FontId::proportional(12.0), col);
        }
        ui.label(RichText::new(title).strong().size(13.5));
    });
}

impl App {
    /// ¿Hay una sesión conectada?
    pub(super) fn yt_connected(&self) -> bool {
        !self.settings.yt_browser.is_empty()
    }

    fn set_session(&mut self, session: String) {
        self.settings.yt_verified = !session.is_empty();
        self.settings.yt_browser = session;
        if let Some(p) = &self.player { p.set_youtube_browser(&self.settings.yt_browser); }
        self.yt_playlists.clear();
        self.yt_open = None;
        self.save_settings();
    }

    pub(super) fn logout_youtube(&mut self) {
        youtube::forget_cookies();
        self.set_session(String::new());
        self.login_errors.clear();
        self.toast("Sesión de YouTube cerrada", ToastKind::Info);
    }

    /// Prueba los navegadores (empezando por `first`) en un hilo.
    fn start_detect(&mut self, first: Option<&str>) {
        if self.login_rx.is_some() { return; }
        if !youtube::available() {
            self.toast("yt-dlp se está preparando, inténtalo en unos segundos", ToastKind::Error);
            return;
        }
        let mut order: Vec<String> = self.browsers.iter().map(|s| s.to_string()).collect();
        if let Some(f) = first {
            order.retain(|b| b != f);
            order.insert(0, f.to_string());
        }
        self.login_errors.clear();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let refs: Vec<&str> = order.iter().map(|s| s.as_str()).collect();
            let _ = tx.send(match youtube::detect_session(&refs) {
                Ok(s) => LoginMsg::Connected(s),
                Err(e) => LoginMsg::Failed(e),
            });
        });
        self.login_rx = Some(rx);
    }

    /// Abre la ventana de inicio de sesión integrada (proceso aparte) y, al terminar, verifica las cookies.
    #[cfg(all(feature = "webview", target_os = "linux"))]
    fn start_window_login(&mut self) {
        if self.login_rx.is_some() { return; }
        if !youtube::available() {
            self.toast("yt-dlp se está preparando, inténtalo en unos segundos", ToastKind::Error);
            return;
        }
        let Ok(exe) = std::env::current_exe() else { return };
        self.login_errors.clear();
        let out = std::env::temp_dir().join(format!("musicfine-login-{}.txt", std::process::id()));
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let status = std::process::Command::new(exe).arg("--yt-login").arg(&out).status();
            let msg = match status.map(|s| s.code()) {
                Ok(Some(c)) if c == crate::login_window::OK => {
                    let text = std::fs::read_to_string(&out).unwrap_or_default();
                    let _ = std::fs::remove_file(&out);
                    match youtube::import_cookies(&text) {
                        Ok(s) => LoginMsg::Connected(s),
                        Err(e) => LoginMsg::Failed(vec![e]),
                    }
                }
                Ok(Some(c)) if c == crate::login_window::CLOSED => LoginMsg::Failed(vec!["Cerraste la ventana antes de terminar el inicio de sesión.".into()]),
                _ => LoginMsg::Failed(vec!["No se pudo abrir la ventana de inicio de sesión (¿falta webkit2gtk-4.1?). Usa el enlace del paso siguiente.".into()]),
            };
            let _ = std::fs::remove_file(&out);
            let _ = tx.send(msg);
        });
        self.login_rx = Some(rx);
    }

    fn start_import(&mut self, text: String) {
        if self.login_rx.is_some() { return; }
        self.login_errors.clear();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(match youtube::import_cookies(&text) {
                Ok(s) => LoginMsg::Connected(s),
                Err(e) => LoginMsg::Failed(vec![e]),
            });
        });
        self.login_rx = Some(rx);
    }

    /// Recoge el resultado del hilo de inicio de sesión (se llama desde `poll`).
    pub(super) fn poll_login(&mut self) {
        let Some(rx) = &self.login_rx else { return };
        let Ok(msg) = rx.try_recv() else { return };
        self.login_rx = None;
        match msg {
            LoginMsg::Connected(s) => {
                self.set_session(s);
                self.show_paste = false;
                self.paste_text.clear();
                self.toast("¡Sesión de YouTube conectada!", ToastKind::Info);
                self.load_my_playlists();
            }
            LoginMsg::Failed(e) => self.login_errors = e,
        }
    }

    /// El asistente completo. `compact` lo usa la pestaña YouTube; Ajustes lo muestra tal cual.
    pub(super) fn youtube_login_ui(&mut self, ui: &mut egui::Ui) {
        let busy = self.login_rx.is_some();

        if self.yt_connected() {
            ui.horizontal(|ui| {
                badge(ui, &format!("Conectado · {}", youtube::browser_label(&self.settings.yt_browser)), theme::GREEN);
                if widgets::chip(ui, false, "Cerrar sesión").clicked() { self.logout_youtube(); }
            });
            return;
        }

        // Opción principal: ventana integrada, como YT Music Desktop.
        #[cfg(all(feature = "webview", target_os = "linux"))]
        {
            ui.horizontal(|ui| {
                let label = if busy { "Esperando el inicio de sesión…" } else { "Iniciar sesión con Google" };
                if ui.add_enabled(!busy, egui::Button::new(RichText::new(label).color(Color32::WHITE).strong()).fill(theme::ACCENT).rounding(Rounding::same(theme::radius::MD)).min_size(Vec2::new(0.0, 38.0))).clicked() {
                    self.start_window_login();
                }
                if busy { ui.spinner(); }
            });
            hint(ui, "Se abre una ventana de MusicFine con el inicio de sesión de Google; al terminar se cierra sola y tu cuenta queda conectada.");
            if !self.login_errors.is_empty() && !busy {
                for e in &self.login_errors { ui.label(RichText::new(format!("• {e}")).size(12.0).color(theme::DANGER)); }
            }
            ui.add_space(theme::space::MD);
            ui.label(RichText::new("¿Prefieres usar tu navegador?").size(12.0).color(theme::TEXT_MUTED));
            ui.add_space(4.0);
        }

        // Paso 1: el enlace.
        step(ui, 1, "Inicia sesión en YouTube", false);
        hint(ui, "Abre el enlace en tu navegador e inicia sesión con tu cuenta de Google. Después vuelve aquí.");
        ui.horizontal(|ui| {
            let mut url = youtube::LOGIN_URL.to_string();
            ui.add(egui::TextEdit::singleline(&mut url).desired_width(ui.available_width() - 90.0).font(egui::TextStyle::Monospace));
            if widgets::primary(ui, "Copiar").clicked() {
                ui.ctx().copy_text(youtube::LOGIN_URL.to_string());
                self.toast("Enlace copiado: pégalo en tu navegador", ToastKind::Info);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Abrir en:").size(12.0).color(theme::TEXT_MUTED));
            let mut open = None;
            for id in self.browsers.clone() {
                if widgets::chip(ui, false, youtube::browser_label(id)).clicked() { open = Some(id); }
            }
            if widgets::chip(ui, false, "Navegador predeterminado").clicked() { open = Some(""); }
            if let Some(id) = open {
                match youtube::open_login(id) {
                    Ok(()) => self.login_opened = Some(id.to_string()),
                    Err(e) => self.toast(e, ToastKind::Error),
                }
            }
        });
        ui.add_space(theme::space::MD);

        // Paso 2: detectar.
        step(ui, 2, "Detecta la sesión", false);
        hint(ui, "Cuando hayas iniciado sesión, pulsa el botón. MusicFine comprueba qué navegador tiene la sesión y que YouTube la reconoce.");
        ui.horizontal(|ui| {
            let first = self.login_opened.clone().filter(|s| !s.is_empty());
            let label = if busy { "Comprobando…" } else { "Ya inicié sesión → Detectar" };
            if ui.add_enabled(!busy, egui::Button::new(RichText::new(label).color(Color32::WHITE).strong()).fill(theme::ACCENT).rounding(Rounding::same(theme::radius::MD)).min_size(Vec2::new(0.0, theme::size::CONTROL))).clicked() {
                self.start_detect(first.as_deref());
            }
            if busy { ui.spinner(); }
        });
        if !self.login_errors.is_empty() && !busy {
            ui.add_space(4.0);
            egui::Frame::none().fill(theme::DANGER.linear_multiply(0.12)).stroke(Stroke::new(1.0_f32, theme::DANGER.linear_multiply(0.5)))
                .rounding(Rounding::same(theme::radius::LG)).inner_margin(egui::Margin::same(10.0)).show(ui, |ui| {
                    ui.label(RichText::new("No pude conectar la sesión").strong().color(theme::DANGER));
                    for e in &self.login_errors {
                        ui.add(egui::Label::new(RichText::new(format!("• {e}")).size(12.0)).wrap());
                    }
                    ui.add_space(4.0);
                    hint(ui, "Consejos: cierra el navegador por completo y vuelve a probar (si está abierto puede bloquear sus cookies); comprueba que iniciaste sesión en YouTube; o usa el paso 3.");
                });
        }
        ui.add_space(theme::space::MD);

        // Paso 3: cookies.txt.
        step(ui, 3, "Alternativa: importar cookies.txt", false);
        hint(ui, "Si el paso 2 falla, exporta las cookies de youtube.com con una extensión como «Get cookies.txt LOCALLY» y elige el archivo o pega su contenido.");
        ui.horizontal(|ui| {
            if widgets::chip(ui, false, "Elegir archivo…").clicked() && !busy {
                let picked = rfd::FileDialog::new().add_filter("cookies", &["txt"]).pick_file();
                crate::player::force_c_numeric_locale();
                if let Some(path) = picked {
                    match std::fs::read_to_string(&path) {
                        Ok(t) => self.start_import(t),
                        Err(e) => self.toast(format!("No pude leer el archivo: {e}"), ToastKind::Error),
                    }
                }
            }
            if widgets::chip(ui, self.show_paste, "Pegar contenido").clicked() { self.show_paste = !self.show_paste; }
        });
        if self.show_paste {
            ui.add(egui::TextEdit::multiline(&mut self.paste_text).desired_rows(4).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace).hint_text("# Netscape HTTP Cookie File …"));
            ui.horizontal(|ui| {
                if widgets::primary(ui, "Importar").clicked() && !busy && !self.paste_text.trim().is_empty() {
                    let t = self.paste_text.clone();
                    self.start_import(t);
                }
                if busy { ui.spinner(); }
            });
        }
        ui.add_space(4.0);
        hint(ui, "Privacidad: MusicFine no te pide la contraseña. Las cookies se quedan en tu equipo (archivo con permisos solo para ti) y solo se las das a yt-dlp para hablar con YouTube.");
    }
}
