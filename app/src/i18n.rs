//! Español e inglés. La clave es el texto en español; una prueba exige que todos tengan traducción.
use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

const EN: &[(&str, &str)] = &[
    ("Agregar", "Add"),
    ("Vista: Completa", "View: Full"),
    ("Vista: Simple", "View: Simple"),
    ("Cambiar entre la vista completa y la simple", "Switch between the full and the simple view"),
    ("Vista simple", "Simple view"),
    ("Todas las descargas", "All downloads"),
    ("Videos", "Videos"),
    ("Música", "Music"),
    ("Documentos", "Documents"),
    ("Imágenes", "Images"),
    ("Comprimidos", "Archives"),
    ("Programas", "Programs"),
    ("Torrents", "Torrents"),
    ("Sin terminar", "Unfinished"),
    ("Terminadas", "Finished"),
    ("Más recientes", "Newest"),
    ("Nombre", "Name"),
    ("Tamaño", "Size"),
    ("Sin límite de velocidad", "No speed limit"),
    ("Límite {}/s", "Limit {}/s"),
    ("{} a la vez", "{} at once"),
    ("Torrent", "Torrent"),
    ("Privadas", "Private"),
    ("Agentes IA", "AI agents"),
    ("Tareas", "Tasks"),
    ("Ver", "View"),
    ("Ayuda", "Help"),
    ("Agregar varios enlaces", "Add several links"),
    ("Reanudar todas", "Resume all"),
    ("Pausar todas", "Pause all"),
    ("Cómo usar Descárgalo", "How to use Descárgalo"),
    ("Arrastra aquí un archivo para editarlo o un .torrent para descargarlo", "Drop a file here to edit it, or a .torrent to download it"),
    ("{} libres de {}", "{} free of {}"),
    ("Limpiar", "Clear"),
    ("{} de {}", "{} of {}"),
    ("Convertir a {}", "Convert to {}"),
    ("Transcripción", "Transcript"),
    ("Texto", "Text"),
    ("Imagen {}", "Image {}"),
    ("Archivo {}", "File {}"),
    ("Archivo", "File"),
    ("SHA-256 copiado: {}", "SHA-256 copied: {}"),
    ("faltan {}", "{} left"),
    ("{} elementos  ·  {} comprimido  ·  {} al extraer", "{} items  ·  {} compressed  ·  {} extracted"),
    ("{}  ·  cada {} min", "{}  ·  every {} min"),
    ("Video, mejor calidad", "Video, best quality"),
    ("Archivo directo", "Direct file"),
    ("Transcripción (.txt)", "Transcript (.txt)"),
    ("Audio original", "Original audio"),
    ("Automático", "Automatic"),
    ("No hacer nada", "Do nothing"),
    ("Suspender el equipo", "Sleep"),
    ("Apagar el equipo", "Shut down"),
    ("Todas", "All"),
    ("En curso", "Active"),
    ("Completadas", "Completed"),
    ("Con error", "Failed"),
    ("El archivo cambió en el servidor: se empezó de nuevo", "The file changed on the server: started over"),
    ("Automáticas", "Automatic"),
    ("Página de origen", "Source page"),
    ("Vuelve a la página y descarga de nuevo: se conserva lo ya bajado", "Go back to the page and download again: what you already have is kept"),
    ("Este servidor no permite reanudar: si se corta, empezará de nuevo", "This server can't resume: if it drops, it starts over"),
    ("Pausadas", "Paused"),
    ("Canceladas", "Cancelled"),
    ("Todavía no hay descargas", "No downloads yet"),
    ("Nada coincide con este filtro", "Nothing matches this filter"),
    ("Pega un enlace arriba o usa el botón \"Descargar\" sobre cualquier video.", "Paste a link above or use the \"Download\" button over any video."),
    ("La cola empezará el {}. Deja la aplicación abierta y el equipo encendido.", "The queue starts on {}. Keep the app open and the computer on."),
    ("Empezar ya", "Start now"),
    ("Enlace copiado:", "Copied link:"),
    ("Descargar", "Download"),
    ("Ignorar", "Ignore"),
    ("Pega uno o varios enlaces", "Paste one or more links"),
    ("Lote", "Batch"),
    ("Muchos enlaces a la vez, rangos o un archivo .txt", "Many links at once, ranges or a .txt file"),
    ("Cambiar a modo claro", "Switch to light mode"),
    ("Cambiar a modo oscuro", "Switch to dark mode"),
    ("Guardar en", "Save to"),
    ("Abrir la carpeta", "Open the folder"),
    ("Cambiar", "Change"),
    ("Ajustes", "Settings"),
    ("Herramientas", "Tools"),
    ("Comprimir: buena calidad", "Compress: good quality"),
    ("Comprimir: equilibrado", "Compress: balanced"),
    ("Comprimir: el más liviano", "Compress: smallest"),
    ("Comprimir: ", "Compress: "),
    ("Comprimir en ZIP", "Compress to ZIP"),
    ("Comprimir", "Compress"),
    ("Recortar", "Trim"),
    ("Reparar", "Repair"),
    ("Transcribir (Whisper)", "Transcribe (Whisper)"),
    ("Galería", "Gallery"),
    ("Galería de imágenes", "Image gallery"),
    ("Transcribiendo el audio...", "Transcribing the audio..."),
    ("Listo: ya puedes transcribir", "Done: you can transcribe now"),
    ("Extras opcionales", "Optional extras"),
    ("No vienen en el instalador: se descargan solo si los pides.", "They are not in the installer: downloaded only if you ask."),
    ("Transcribir sin subtítulos (Whisper):", "Transcribe without subtitles (Whisper):"),
    ("necesita FFmpeg 8 o posterior", "needs FFmpeg 8 or later"),
    ("modelo de {} MB instalado", "{} MB model installed"),
    ("Entiende mejor el español; tarda más", "Understands Spanish better; takes longer"),
    ("Más rápido; se equivoca más", "Faster; makes more mistakes"),
    ("Descargar modelo de {} MB", "Download {} MB model"),
    ("Galerías de imágenes (gallery-dl):", "Image galleries (gallery-dl):"),
    ("instalado", "installed"),
    ("instálalo con el gestor de paquetes", "install it with your package manager"),
    ("Instalar", "Install"),
    ("Con este archivo no hay nada que hacer", "There is nothing to do with this file"),
    ("Herramientas del archivo", "File tools"),
    ("Reparar y transcribir", "Repair and transcribe"),
    ("Convertir a video", "Convert to video"),
    ("Rehace el índice: sirve si el video no deja adelantar o quedó cortado", "Rebuilds the index: helps if the video can't seek or was cut short"),
    ("Descargar el modelo de voz", "Download the speech model"),
    ("Editar", "Edit"),
    ("Editar un archivo", "Edit a file"),
    ("Recortar, comprimir, convertir, reparar o transcribir", "Trim, compress, convert, repair or transcribe"),
    ("hasta", "to"),
    ("final", "end"),
    ("Convertir un archivo", "Convert a file"),
    ("Elegir un video, audio o imagen y cambiarle el formato", "Pick a video, audio or image and change its format"),
    ("Ese tipo de archivo no se puede convertir", "That kind of file can't be converted"),
    ("Vigilar páginas", "Watch pages"),
    ("Vigilar un hilo de foro y bajar lo nuevo", "Watch a forum thread and download what's new"),
    ("Cola •", "Queue •"),
    ("Cola", "Queue"),
    ("Descargas simultáneas", "Simultaneous downloads"),
    ("Empezar a las", "Start at"),
    ("Programar", "Schedule"),
    ("Código QR para conectar el teléfono", "QR code to connect your phone"),
    ("Contenido del ZIP", "ZIP contents"),
    ("Leyendo el índice, sin bajar el archivo...", "Reading the index without downloading the file..."),
    ("Buscar por nombre", "Search by name"),
    ("  ·  con clave", "  ·  password protected"),
    ("Descargar el ZIP", "Download the ZIP"),
    ("Hilos vigilados", "Watched pages"),
    ("Revisa un hilo de foro o una página y baja las imágenes, videos y archivos que aparezcan. Solo mientras Descárgalo esté abierto.", "Checks a forum thread or page and downloads the images, videos and files that show up. Only while Descárgalo is open."),
    ("Dirección", "Address"),
    ("Nombre de carpeta", "Folder name"),
    ("Revisar cada", "Check every"),
    ("Solo lo que se publique desde ahora", "Only what gets posted from now on"),
    ("Vigilar", "Watch"),
    ("Todavía no vigilas ningún hilo.", "You aren't watching any page yet."),
    ("Activo", "Active"),
    ("Detenido", "Stopped"),
    ("Quitar", "Remove"),
    ("Detener", "Stop"),
    ("Activar", "Enable"),
    ("Convertir", "Convert"),
    ("Se crea un archivo nuevo junto al original, que no se toca.", "A new file is created next to the original, which is left untouched."),
    ("Solo audio", "Audio only"),
    ("Imagen", "Image"),
    ("Controlar desde el teléfono (misma red Wi-Fi)", "Control from your phone (same Wi-Fi)"),
    ("Escanea con la cámara del teléfono. No compartas este código: da control de tus descargas.", "Scan with your phone camera. Don't share this code: it controls your downloads."),
    ("Copiar enlace", "Copy link"),
    ("Generar otro código", "New code"),
    ("Desconecta los teléfonos anteriores", "Disconnects previous phones"),
    (" Si Windows pregunta, permite solo redes privadas.", " If Windows asks, allow private networks only."),
    ("La conexión no va cifrada: úsala solo en tu red, nunca en una pública.{}", "The connection is not encrypted: use it only on your own network, never a public one.{}"),
    ("No encuentro una red local en este equipo.", "I can't find a local network on this computer."),
    ("Volver a buscar", "Search again"),
    ("No se hará la acción final: hubo descargas pausadas, fallidas o canceladas", "The final action was skipped: some downloads were paused, failed or cancelled"),
    ("Descargas terminadas", "Downloads finished"),
    ("{} en {} s", "{} in {} s"),
    ("Cancelar", "Cancel"),
    ("Bienvenido a Descárgalo", "Welcome to Descárgalo"),
    ("1. Componentes", "1. Components"),
    ("Todo listo: yt-dlp, FFmpeg y Deno están instalados.", "All set: yt-dlp, FFmpeg and Deno are installed."),
    ("2. Extensión para Brave o Chrome (una sola vez)", "2. Extension for Brave or Chrome (one time)"),
    ("Abre brave://extensions o chrome://extensions, activa \"Modo de desarrollador\", pulsa \"Cargar descomprimida\" y elige la carpeta de la extensión.", "Open brave://extensions or chrome://extensions, turn on \"Developer mode\", click \"Load unpacked\" and pick the extension folder."),
    ("Copiar ruta de la carpeta", "Copy folder path"),
    ("Abrir carpeta", "Open folder"),
    ("Descargar la extensión", "Download the extension"),
    ("Pega un enlace arriba, o usa el botón \"Descargar\" que aparece sobre los videos. Los archivos quedan en Descargas/Descargalo.", "Paste a link above, or use the \"Download\" button over videos. Files go to Downloads/Descargalo."),
    ("Empezar", "Start"),
    ("Faltan componentes para videos y audio: {}.", "Components missing for video and audio: {}."),
    ("Instalar ahora", "Install now"),
    ("Se instalan con winget, de Microsoft. Al pulsar el botón aceptas las licencias de cada componente.", "Installed with Microsoft's winget. Clicking the button accepts each component's license."),
    ("En macOS se usa Homebrew (brew.sh).", "On macOS Homebrew is used (brew.sh)."),
    ("Seleccionar", "Select"),
    ("Todo", "All"),
    ("Ninguno", "None"),
    ("Pausar{}", "Pause{}"),
    ("Reanudar{}", "Resume{}"),
    (" todo", " all"),
    ("Copiar enlaces", "Copy links"),
    ("Quitar ({})", "Remove ({})"),
    ("Más", "More"),
    ("Limpiar historial", "Clear history"),
    ("Vacía la lista; no borra los archivos", "Empties the list; files are kept"),
    ("Buscar en el historial", "Search history"),
    ("En cola", "Queued"),
    ("Descargando", "Downloading"),
    ("Pausado", "Paused"),
    ("Completado", "Done"),
    ("Error", "Error"),
    ("Cancelado", "Cancelled"),
    ("Recorte", "Trim"),
    ("El archivo ya no está en la carpeta", "The file is no longer in the folder"),
    ("Quita de la lista; no borra el archivo terminado", "Removes it from the list; the finished file is kept"),
    ("Carpeta", "Folder"),
    ("Abrir", "Open"),
    ("Calcula la huella del archivo y la copia", "Computes the file hash and copies it"),
    ("Ver contenido", "View contents"),
    ("Cambiar enlace", "Change link"),
    ("Si el enlace venció, pega el nuevo y continúa", "If the link expired, paste the new one and continue"),
    ("Pausar", "Pause"),
    ("Reanudar", "Resume"),
    ("Reintentar", "Retry"),
    ("Enlace nuevo", "New link"),
    ("Continuar", "Continue"),
    ("Cerrar", "Close"),
    ("Inicio del recorte", "Trim start"),
    ("Final del recorte", "Trim end"),
    ("Español", "Spanish"),
    ("Inglés", "English"),
    ("Portugués", "Portuguese"),
    ("Francés", "French"),
    ("Alemán", "German"),
    ("Italiano", "Italian"),
    ("Japonés", "Japanese"),
    ("Coreano", "Korean"),
    ("Chino", "Chinese"),
    ("Ruso", "Russian"),
    ("Opciones ⏶", "Options ⏶"),
    ("Opciones ⏷", "Options ⏷"),
    ("Calidad, recorte, subtítulos, idioma y más", "Quality, trim, subtitles, language and more"),
    ("Ver lista de reproducción", "Show playlist"),
    ("Ver contenido del ZIP", "View ZIP contents"),
    ("subtítulos {}", "subtitles {}"),
    ("sin patrocinios", "no sponsors"),
    ("Analizar enlace", "Analyze link"),
    ("Lee duración e idiomas sin descargar", "Reads length and languages without downloading"),
    ("Pega un enlace de video y analízalo para recortar con la barra y elegir idiomas.", "Paste a video link and analyze it to trim with the slider and pick languages."),
    ("Leyendo el video...", "Reading the video..."),
    ("Desde", "From"),
    ("Apartar y marcar otro", "Keep and mark another"),
    ("Cada fragmento se descarga como un archivo", "Each fragment downloads as its own file"),
    ("Quitar este fragmento", "Remove this fragment"),
    ("Subtítulos", "Subtitles"),
    ("Idiomas separados por comas, en orden de preferencia. También se usan para la transcripción", "Comma-separated languages in order of preference. Also used for the transcript"),
    ("Dentro del video", "Inside the video"),
    ("Disponibles", "Available"),
    ("Idioma del audio", "Audio language"),
    ("Guardar miniatura", "Save thumbnail"),
    ("Quitar patrocinios (YouTube)", "Remove sponsors (YouTube)"),
    ("Usa la base comunitaria SponsorBlock: se le consulta por el video", "Uses the SponsorBlock community database, which is asked about the video"),
    ("Descargas", "Downloads"),
    ("Agentes de IA", "AI agents"),
    ("Teléfono", "Phone"),
    ("Acerca de", "About"),
    ("Apariencia", "Appearance"),
    ("Como el sistema", "Same as system"),
    ("Claro", "Light"),
    ("Oscuro", "Dark"),
    ("Al cerrar, seguir en la bandeja", "Keep running in the tray on close"),
    ("Al cerrar, minimizar (icono en la barra de menús)", "Minimize on close (menu bar icon)"),
    ("Ofrecer descargar los enlaces que copie", "Offer to download copied links"),
    ("Buscando los archivos...", "Looking for the files..."),
    ("Las demás personas del torrent ven tu dirección IP", "Other people in the torrent can see your IP address"),
    ("Abrir un .torrent", "Open a .torrent"),
    ("Compartir los torrents con otros (vale al reiniciar)", "Share torrents with others (applies after restart)"),
    ("Barra y números", "Slider and numbers"),
    ("Solo barra", "Slider only"),
    ("Solo números", "Numbers only"),
    ("Descargas privadas", "Private downloads"),
    ("Escribe tu PIN", "Enter your PIN"),
    ("Entrar", "Open"),
    ("PIN incorrecto", "Wrong PIN"),
    ("Cambiar carpeta privada", "Change private folder"),
    ("PIN nuevo", "New PIN"),
    ("Guardar PIN", "Save PIN"),
    ("Quitar PIN (solo ocultar)", "Remove PIN (hide only)"),
    ("Entra en las privadas para cambiar el PIN", "Open private downloads to change the PIN"),
    ("Es para que no se vean a simple vista: los archivos no se cifran", "This keeps them out of sight: files are not encrypted"),
    ("Lo que agregues aquí se guarda en privado", "What you add here is saved as private"),
    ("Lo que no quieres en la pantalla principal", "What you don't want on the main screen"),
    ("Sacar de privadas", "Make public"),
    ("Hacer privada", "Make private"),
    ("Al abrir, seguir lo que se quedó a medias", "On startup, resume what was left unfinished"),
    ("Actualizar yt-dlp automáticamente", "Update yt-dlp automatically"),
    ("Actualizar ahora", "Update now"),
    ("Permitir agentes de IA (MCP)", "Allow AI agents (MCP)"),
    ("Solo pueden pedir descargas de Internet, ver las suyas, leer sus transcripciones y cancelarlas. No borran ni abren tus archivos.", "They can only request Internet downloads, see their own, read their transcripts and cancel them. They can't delete or open your files."),
    ("Copiar configuración", "Copy configuration"),
    ("Ejecuta una vez en la terminal:", "Run once in the terminal:"),
    ("Copiar orden", "Copy command"),
    ("Después pide, por ejemplo: \"Baja la transcripción de este video y resúmela\".", "Then ask, for example: \"Get this video's transcript and summarize it\"."),
    ("Guía completa", "Full guide"),
    ("Hecho por Diego Sánchez (Diesan). Software libre con licencia GPL-3.0.", "Made by Diego Sánchez (Diesan). Free software under GPL-3.0."),
    ("Descarga solo contenido propio o con permiso. No descarga contenido protegido con DRM.", "Download only your own content or with permission. DRM-protected content is not downloaded."),
    ("Código fuente", "Source code"),
    ("Ver la guía de inicio", "Show the welcome guide"),
    ("Conexiones por archivo", "Connections per file"),
    ("Límite por descarga", "Limit per download"),
    ("0 ", " sin límite. Se aplica a las que empiecen o se reanuden=0 = no limit. Applies to downloads that start or resume"),
    ("sin proxy", "no proxy"),
    ("Separar en carpetas por tipo", "Sort into folders by type"),
    ("Recordar cifrada la sesión de lo que falta terminar", "Keep the session encrypted for unfinished downloads"),
    ("Permite continuar descargas que piden iniciar sesión después de reiniciar.", "Lets downloads that need a login continue after a restart."),
    ("Idioma", "Language"),
    ("Lista", "List"),
    ("Lista de reproducción", "Playlist"),
    ("Leyendo la lista...", "Reading the playlist..."),
    ("Marcar todo", "Select all"),
    ("Desmarcar todo", "Clear selection"),
    ("Formato: {}. Se guardan en una carpeta con el nombre de la lista.", "Format: {}. They are saved in a folder named after the playlist."),
    ("Descargar {}", "Download {}"),
    ("Descarga por lote", "Batch download"),
    ("Un enlace por línea, o arrastra aquí un archivo .txt.", "One link per line, or drop a .txt file here."),
    ("Rangos: https://sitio/foto[01-20].jpg. Para verificar un archivo, escribe su SHA-256 después del enlace.", "Ranges: https://site/photo[01-20].jpg. To verify a file, write its SHA-256 after the link."),
    ("Máximo {} por lote", "Up to {} per batch"),
    ("Abrir Descárgalo", "Open Descárgalo"),
    ("Pausar todo", "Pause all"),
    ("Reanudar todo", "Resume all"),
    ("Salir", "Quit"),
    ("Instagram no deja leer historias desde la aplicación. Ábrela en tu navegador y usa «Guardar historia».", "Instagram doesn't let the app read stories. Open it in your browser and use “Save story”."),
    ("Video + subtítulos + transcripción", "Video + subtitles + transcript"),
    ("Fotogramas (JPG)", "Frames (JPG)"),
    ("Proporción, con fondo desenfocado", "Aspect ratio, blurred background"),
    ("Proporción, recortando los bordes", "Aspect ratio, cropping edges"),
    ("Imágenes del video", "Images from the video"),
    ("Este video no tiene subtítulos, así que no hay transcripción", "This video has no subtitles, so there is no transcript"),
    ("Funciona con cualquier agente que admita MCP: Claude, Codex, OpenCode, Cursor, Gemini CLI y otros. Descárgalo no pide claves de API.", "Works with any agent that supports MCP: Claude, Codex, OpenCode, Cursor, Gemini CLI and others. Descárgalo asks for no API keys."),
    ("Claude, Cursor, Gemini CLI y otros", "Claude, Cursor, Gemini CLI and others"),
    ("Pega esto en el archivo de servidores MCP del programa (mcpServers) y reinícialo.", "Paste this into the program's MCP servers file (mcpServers) and restart it."),
    ("El formato cambia según la versión: está en la guía.", "The format depends on the version: see the guide."),
];

/// `choice` es "es", "en" o vacío para usar el idioma del sistema.
pub fn set(choice: &str) {
    let english = match choice {
        "es" => false,
        "en" => true,
        _ => !system_is_spanish(),
    };
    ENGLISH.store(english, Ordering::Relaxed);
}

pub fn t(es: &str) -> &str {
    if !ENGLISH.load(Ordering::Relaxed) {
        return es;
    }
    EN.iter().find(|(k, _)| *k == es).map_or(es, |(_, en)| en)
}

/// Traduce una plantilla y rellena sus `{}` en orden.
pub fn tf(es: &str, values: &[&dyn std::fmt::Display]) -> String {
    let mut parts = t(es).split("{}");
    let mut out = parts.next().unwrap_or_default().to_string();
    for (part, value) in parts.zip(values) {
        out.push_str(&value.to_string());
        out.push_str(part);
    }
    out
}

#[cfg(windows)]
fn system_is_spanish() -> bool {
    // Los diez bits bajos del identificador son el idioma; 0x0A es español.
    unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == 0x0a }
}

#[cfg(target_os = "macos")]
fn system_is_spanish() -> bool {
    std::process::Command::new("/usr/bin/defaults").args(["read", "-g", "AppleLocale"]).output().map_or(true, |o| o.stdout.starts_with(b"es"))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn system_is_spanish() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).is_none_or(|v| v.starts_with("es") || v.starts_with('C'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_texto_de_la_ventana_tiene_ingles() {
        let sources = [
            include_str!("ui.rs"), include_str!("tray.rs"), include_str!("ui/bars.rs"), include_str!("ui/extra.rs"), include_str!("ui/finish.rs"), include_str!("ui/help.rs"),
            include_str!("ui/list.rs"), include_str!("ui/options.rs"), include_str!("ui/settings.rs"), include_str!("ui/windows.rs"),
        ];
        let known: std::collections::HashSet<String> = EN.iter().map(|(k, _)| k.to_string()).collect();
        let mut missing = Vec::new();
        for source in sources {
            for call in ["t(\"", "tf(\""] {
                for (at, _) in source.match_indices(call) {
                    if at > 0 && source[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let rest = &source[at + call.len()..];
                    let mut end = 0;
                    while rest.as_bytes()[end] != b'"' {
                        end += if rest.as_bytes()[end] == b'\\' { 2 } else { 1 };
                    }
                    let key = rest[..end].replace("\\\"", "\"");
                    if !known.contains(&key) {
                        missing.push(key);
                    }
                }
            }
        }
        assert!(missing.is_empty(), "faltan traducciones: {missing:#?}");
    }

    #[test]
    fn las_plantillas_conservan_sus_huecos() {
        for (es, en) in EN {
            assert_eq!(es.matches("{}").count(), en.matches("{}").count(), "{es}");
        }
    }
}
