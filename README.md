# MusicFine

MusicFine es una gran biblioteca de música de código abierto: **tu música local, YouTube y Spotify** en un solo reproductor. Trae isla dinámica, ecualizador, **EQ dinámico** y efectos.

**Rust + egui (eframe 0.29) + libmpv.** Versión actual: **1.0.0** ([notas de versión](CHANGELOG.md)).

## Qué hace

- **Biblioteca**: la lista definitiva. Junta tu música local con las canciones de YouTube que guardas con el corazón, y puedes filtrarla por fuente.
- **Local**: carpetas del disco. Lee las etiquetas y portadas con lofty y guarda una caché en `~/.config/MusicFine/`.
- **YouTube**: búsqueda, reproducción y **tus playlists** («Me gusta», «Ver más tarde» y las tuyas). Inicias sesión en una ventana integrada de Google (o con tu navegador / un cookies.txt): MusicFine nunca ve tu contraseña.
- **Spotify**: detecta o instala el cliente oficial, lo parchea sin anuncios con **SpotX-Bash** en una terminal visible, y lo controla desde MusicFine por MPRIS (`playerctl`). El audio de Spotify lo reproduce su propio cliente, porque está cifrado y no se puede extraer.
- **yt-dlp integrado**: se descarga solo en `~/.local/share/MusicFine/bin` y se actualiza a diario.
- **Audio**: EQ de 5 bandas con presets, **EQ dinámico** (FFmpeg `adynamicequalizer`), normalización, reverb, eco y ensanchado. Todo cambia en vivo, sin cortes. El volumen tiene un máximo del 100 %.
- **Letras en la isla dinámica**: con efecto karaoke, sacadas de `.lrc`, de las etiquetas, de los subtítulos de YouTube (basado en subtitle-grabber) o de LRCLIB.
- **Cola manual**, isla dinámica animada, portadas, atajos de teclado.
- **Actualizaciones automáticas** desde GitHub Releases, con verificación SHA-256.
- **Ajustes**, notas de versión y créditos dentro de la app.

## Compilar

```
cargo run --release
```

Necesita `libmpv` (en Arch: `mpv`), `ffmpeg`, `curl` y `webkit2gtk-4.1` (para la ventana de inicio de sesión de YouTube). Para controlar Spotify también hace falta `playerctl`.

## Publicar una versión

1. Sube `version` en `Cargo.toml` y añade su sección en `CHANGELOG.md`.
2. Crea y sube la etiqueta:

   ```
   git tag v1.0.0 && git push origin v1.0.0
   ```

3. El workflow `.github/workflows/release.yml` compila, pasa los tests y publica `musicfine-linux-x86_64` y su `.sha256`. El actualizador de la app los encuentra solo.

## Créditos

MusicFine existe gracias a estos proyectos de código abierto:

| Proyecto | Uso | Licencia |
|---|---|---|
| [egui / eframe](https://github.com/emilk/egui) | Interfaz gráfica | MIT / Apache-2.0 |
| [mpv](https://github.com/mpv-player/mpv) | Motor de reproducción (libmpv) | GPL-2.0+ / LGPL-2.1+ |
| [libmpv-rs (libmpv2)](https://github.com/kohsine/libmpv-rs) | Enlace de Rust con libmpv | LGPL-2.1 |
| [FFmpeg](https://github.com/FFmpeg/FFmpeg) | Filtros de audio: EQ, EQ dinámico, reverb, normalización | LGPL-2.1+ / GPL |
| [wry / tao](https://github.com/tauri-apps/wry) | Ventana de inicio de sesión de YouTube (WebKitGTK) | MIT / Apache-2.0 |
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | Búsqueda, playlists y streaming de YouTube | Unlicense |
| [subtitle-grabber](https://github.com/SudoMeke/subtitle-grabber) | Base para obtener los subtítulos de YouTube (letras) | MIT |
| [LRCLIB](https://lrclib.net) | Letras sincronizadas abiertas | Datos abiertos |
| [SpotX-Bash](https://github.com/SpotX-Official/SpotX-Bash) | Parche sin anuncios del cliente de Spotify (Linux/macOS) | MIT |
| [SpotX](https://github.com/SpotX-Official/SpotX) | Parche sin anuncios del cliente de Spotify (Windows) | MIT |
| [playerctl](https://github.com/altdesktop/playerctl) | Control de Spotify por MPRIS | LGPL-3.0 |
| [lofty-rs](https://github.com/Serial-ATA/lofty-rs) | Etiquetas y portadas | MIT / Apache-2.0 |
| [image](https://github.com/image-rs/image) | Decodificación de portadas | MIT / Apache-2.0 |
| [walkdir](https://github.com/BurntSushi/walkdir) | Escaneo de carpetas | Unlicense / MIT |
| [rfd](https://github.com/PolyMeilex/rfd) | Diálogo de carpetas | MIT |
| [serde / serde_json](https://github.com/serde-rs/json) | Biblioteca y ajustes en JSON | MIT / Apache-2.0 |
| [dirs](https://github.com/soc/dirs-rs) | Carpetas del sistema | MIT / Apache-2.0 |
| [ytmdesktop](https://github.com/ytmdesktop/ytmdesktop) | Inspiración: cliente de escritorio de YouTube Music | GPL-3.0 |

La isla dinámica y los efectos vienen de ProyecThor, y la interfaz sigue el estilo de SourceOpenFilm.

## Aviso

YouTube y Spotify son marcas de sus respectivos dueños, y MusicFine no está afiliado a ellos. Usar yt-dlp para reproducir YouTube o SpotX para modificar el cliente de Spotify puede ir contra sus términos de servicio. Hazlo bajo tu responsabilidad.

## Licencia

GPL-3.0-or-later.
