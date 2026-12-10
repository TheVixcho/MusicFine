mod app;
mod covers;
mod library;
#[cfg(all(feature = "webview", target_os = "linux"))]
mod login_window;
mod lyrics;
mod model;
mod player;
mod theme;
mod widgets;
mod settings;
mod stream;
mod spotify;
mod updater;
mod youtube;
mod ytdlp;

fn main() -> eframe::Result {
    // `musicfine --version`: lo usa el actualizador para comprobar un binario nuevo antes de instalarlo.
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("musicfine {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    // `musicfine --yt-login <archivo>`: ventana de inicio de sesión de YouTube (proceso aparte).
    #[cfg(all(feature = "webview", target_os = "linux"))]
    {
        let args: Vec<String> = std::env::args().collect();
        if let Some(i) = args.iter().position(|a| a == "--yt-login") {
            let out = args.get(i + 1).map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("musicfine-yt-cookies.txt"));
            std::process::exit(login_window::run(&out));
        }
    }
    ytdlp::init_path(); // antes de crear hilos: el PATH incluye la copia propia de yt-dlp
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("MusicFine")
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("MusicFine", opts, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
