# Notas de versión

Todas las versiones de MusicFine. El workflow de release copia la sección de cada versión en su release de GitHub.

## [1.0.0] - 2026-12-10

Primera versión.

### Novedades
- **Biblioteca unificada**: tu música local y las canciones guardadas de YouTube en una sola lista, con filtros por fuente.
- Pestañas **Biblioteca · Local · YouTube · Spotify**, con transiciones animadas.
- **yt-dlp integrado**: se descarga solo la primera vez en `~/.local/share/MusicFine/bin` y se actualiza a diario. No hace falta instalar nada.
- **Cuenta de YouTube**: ventana de inicio de sesión integrada (como YT Music Desktop), o con la sesión de tu navegador o un cookies.txt (sin pedir contraseña): tus playlists, «Me gusta» y «Ver más tarde».
- **Spotify**: instalación del cliente oficial (Flatpak), parche sin anuncios con **SpotX-Bash** y control desde MusicFine (lo que suena, play/pausa, siguiente, anterior).
- **Portadas** desde la etiqueta del archivo, la carpeta o la miniatura de YouTube, con fundido al cargar.
- **EQ dinámico** (FFmpeg `adynamicequalizer`) con 4 perfiles. El EQ y los efectos cambian en vivo, sin cortes de audio.
- **Cola manual**: solo lo que añades con «+». Al acabar, sigue la lista desde la que elegiste la canción.
- **Cola renovada**: muestra «En cola» (editable: subir, bajar, quitar, vaciar) y «A continuación» con lo que sonará de la lista de origen (clic para saltar). Clic derecho en una canción: «Reproducir a continuación», «Añadir a la cola». Una canción que no se puede reproducir se salta sin perder la cola.
- **YouTube casi instantáneo**: los enlaces de audio se resuelven por adelantado (siguientes de la cola, canción bajo el ratón, primer resultado de una búsqueda) y se guardan en caché. Mientras carga, la isla y la lista muestran un indicador.
- **Calidad del audio de YouTube** a elegir (Máxima, Alta, Normal, Ahorro de datos); la isla muestra el códec y los kbps.
- **Letras sincronizadas en la isla** con efecto karaoke y transición entre líneas, más la pestaña «Letra» con desplazamiento suave. Fuentes: `.lrc`, etiquetas, subtítulos de YouTube (método de [subtitle-grabber](https://github.com/SudoMeke/subtitle-grabber)) y LRCLIB.
- **Isla dinámica** con ecualizador animado, pulso al cambiar de canción y progreso suave.
- **Actualizaciones automáticas** desde GitHub Releases con verificación SHA-256.
- **Ajustes** (General, Reproducción, Biblioteca, YouTube, Spotify, Actualizaciones, Novedades, Atajos, Acerca de), notas de versión y créditos.
- **Atajos de teclado**: Espacio, Ctrl+←/→, Ctrl+↑/↓, Ctrl+, y Esc.
- Volumen limitado al **100 %**.

### Correcciones
- No se podía reproducir nada: libmpv no arrancaba con un locale en español y las rutas con espacios rompían el comando de carga.
- La lista se descuadraba (filas que se pisaban y textos encima de la duración).
- Pulsar una canción llenaba la cola con toda la biblioteca.
- YouTube no reproducía con la sesión iniciada («Requested format is not available»): si falla con la cuenta, se reintenta sin ella; además, si un enlace no arranca en 8 s se pide uno nuevo.
- Mover un slider del EQ cortaba el audio.
