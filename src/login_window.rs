//! Ventana de inicio de sesión de YouTube integrada (como YT Music Desktop).
//!
//! Se ejecuta en un proceso aparte: `musicfine --yt-login <salida.txt>`. Abre una ventana con el
//! inicio de sesión de Google; cuando YouTube ya reconoce la sesión, guarda las cookies en formato
//! Netscape (cookies.txt) en `<salida.txt>` y termina con código 0. La app principal las verifica
//! con yt-dlp y las usa. La contraseña solo se escribe en la página de Google, nunca pasa por MusicFine.
//!
//! La ventana conserva su propio perfil (~/.local/share/MusicFine/webview), así que la próxima vez
//! la cuenta ya aparece iniciada.
use std::path::Path;
use std::time::{Duration, Instant};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::run_return::EventLoopExtRunReturn;
use tao::platform::unix::WindowExtUnix;
use tao::window::WindowBuilder;
use wry::cookie::Cookie;
use wry::{WebContext, WebViewBuilder, WebViewBuilderExtUnix};

/// Google rechaza los navegadores incrustados que se anuncian como tales: la ventana se presenta como Chrome.
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Códigos de salida.
pub const OK: i32 = 0;
pub const CLOSED: i32 = 2;
pub const ERROR: i32 = 3;

/// Cookies que solo existen con una sesión iniciada.
const SESSION_COOKIES: &[&str] = &["SAPISID", "__Secure-3PSID", "LOGIN_INFO"];

fn is_google(c: &Cookie) -> bool {
    c.domain().map_or(false, |d| d.contains("youtube.com") || d.contains("google.com"))
}

/// Cookies → formato Netscape que entiende yt-dlp.
pub fn to_netscape(cookies: &[Cookie<'static>]) -> String {
    let mut out = String::from("# Netscape HTTP Cookie File\n# Generado por MusicFine\n\n");
    for c in cookies.iter().filter(|c| is_google(c)) {
        // La librería de cookies quita el punto inicial del dominio: se vuelve a poner para que valga
        // también en www.youtube.com, music.youtube.com…
        let domain = format!(".{}", c.domain().unwrap_or_default().trim_start_matches('.'));
        let sub = "TRUE";
        let secure = if c.secure().unwrap_or(false) { "TRUE" } else { "FALSE" };
        let exp = c.expires_datetime().map_or(0, |t| t.unix_timestamp().max(0));
        let prefix = if c.http_only().unwrap_or(false) { "#HttpOnly_" } else { "" };
        out.push_str(&format!(
            "{prefix}{domain}\t{sub}\t{}\t{secure}\t{exp}\t{}\t{}\n",
            c.path().unwrap_or("/"), c.name(), c.value()
        ));
    }
    out
}

/// ¿Ya hay una sesión iniciada en YouTube?
pub fn has_session(cookies: &[Cookie<'static>]) -> bool {
    cookies.iter().any(|c| is_google(c) && SESSION_COOKIES.contains(&c.name()))
}

/// Abre la ventana y espera a que inicies sesión. Devuelve el código de salida del proceso.
pub fn run(out: &Path) -> i32 {
    let mut event_loop = EventLoopBuilder::new().build();
    let window = match WindowBuilder::new()
        .with_title("Iniciar sesión en YouTube — MusicFine")
        .with_inner_size(tao::dpi::LogicalSize::new(520.0, 720.0))
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(e) => { eprintln!("No se pudo crear la ventana: {e}"); return ERROR; }
    };
    let profile = crate::library::data_dir().join("webview");
    let _ = std::fs::create_dir_all(&profile);
    let mut ctx = WebContext::new(Some(profile));
    let Some(vbox) = window.default_vbox() else { eprintln!("Sin contenedor GTK"); return ERROR };
    let webview = match WebViewBuilder::new_with_web_context(&mut ctx)
        .with_url(crate::youtube::LOGIN_URL)
        .with_user_agent(USER_AGENT)
        .build_gtk(vbox)
    {
        Ok(w) => w,
        Err(e) => { eprintln!("No se pudo abrir el navegador integrado: {e}"); return ERROR; }
    };

    let out = out.to_path_buf();
    let started = Instant::now();
    let mut exit_code = CLOSED;
    event_loop.run_return(|event, _, flow| {
        *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(800));
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                exit_code = CLOSED;
                *flow = ControlFlow::Exit;
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) | Event::NewEvents(StartCause::Init) => {
                // Con la sesión recién iniciada, Google redirige a youtube.com: ahí ya están todas las cookies.
                let on_youtube = webview.url().map_or(false, |u| u.contains("youtube.com"));
                if on_youtube && started.elapsed() > Duration::from_secs(2) {
                    if let Ok(all) = webview.cookies() {
                        if has_session(&all) {
                            match std::fs::write(&out, to_netscape(&all)) {
                                Ok(()) => exit_code = OK,
                                Err(e) => { eprintln!("No se pudo guardar las cookies: {e}"); exit_code = ERROR; }
                            }
                            *flow = ControlFlow::Exit;
                        }
                    }
                }
            }
            _ => {}
        }
    });
    exit_code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exporta_cookies_en_formato_netscape() {
        let c = Cookie::build(("SAPISID", "abc")).domain(".youtube.com").path("/").secure(true).http_only(true).build();
        let otro = Cookie::build(("x", "y")).domain(".ejemplo.com").build();
        let txt = to_netscape(&[c.clone().into_owned(), otro.into_owned()]);
        assert!(txt.contains("#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t0\tSAPISID\tabc"));
        assert!(!txt.contains("ejemplo"));
        assert!(crate::youtube::looks_like_cookies(&txt));
        assert!(has_session(&[c.into_owned()]));
    }
}
