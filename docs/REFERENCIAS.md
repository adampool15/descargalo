# Referencias y licencias

Descárgalo se publica con [GPL-3.0](../LICENSE). Las versiones hasta la 1.6.0 usaron MIT. Esta página no es asesoría legal; la licencia que manda es la del repositorio de cada proyecto.

## Bibliotecas que usa directamente

| Biblioteca | Versión | Para qué | Licencia |
|---|---|---|---|
| [eframe](https://github.com/emilk/egui/tree/master/crates/eframe) | 0.29.1 | Ventana e interfaz (egui) | MIT OR Apache-2.0 |
| [ureq](https://github.com/algesten/ureq) | 2.12.1 | Peticiones HTTP, TLS y proxy SOCKS | MIT OR Apache-2.0 |
| [tiny_http](https://github.com/tiny-http/tiny-http) | 0.12.2 | Servidor local para la extensión y el teléfono | MIT OR Apache-2.0 |
| [zip](https://github.com/zip-rs/zip2) | 2 | Comprimir en ZIP | MIT |
| [serde](https://github.com/serde-rs/serde) | 1.0.230 | Leer y escribir datos | MIT OR Apache-2.0 |
| [serde_json](https://github.com/serde-rs/json) | 1.0.157 | Formato JSON | MIT OR Apache-2.0 |
| [url](https://github.com/servo/rust-url) | 2.5.9 | Analizar direcciones | MIT OR Apache-2.0 |
| [sha2](https://github.com/RustCrypto/hashes) | 0.10.9 | Huellas SHA-256 | MIT OR Apache-2.0 |
| [getrandom](https://github.com/rust-random/getrandom) | 0.2.17 | Números aleatorios seguros | MIT OR Apache-2.0 |
| [chrono](https://github.com/chronotope/chrono) | 0.4.46 | Fechas y horas | MIT OR Apache-2.0 |
| [arboard](https://github.com/1Password/arboard) | 3.7.0 | Portapapeles | MIT OR Apache-2.0 |
| [image](https://github.com/image-rs/image) | 0.25.10 | Imágenes PNG, JPEG, WebP y GIF | MIT OR Apache-2.0 |
| [qrcode](https://github.com/kennytm/qrcode-rust) | 0.14.1 | Código QR para el teléfono | MIT OR Apache-2.0 |
| [librqbit](https://github.com/ikatson/rqbit) | 9.1.0 | Torrents y magnet | Apache-2.0 |
| [tokio](https://github.com/tokio-rs/tokio) | 1.55.0 | Ejecución asíncrona para los torrents | MIT |
| [raw-window-handle](https://github.com/rust-windowing/raw-window-handle) | 0.6.2 | Identificar la ventana (Windows) | MIT OR Apache-2.0 OR Zlib |
| [windows-sys](https://github.com/microsoft/windows-rs) | 0.59.0 | Funciones de Windows, incluido el cifrado DPAPI | MIT OR Apache-2.0 |
| [chacha20poly1305](https://github.com/RustCrypto/AEADs/tree/master/chacha20poly1305) | 0.10.1 | Cifrado fuera de Windows | Apache-2.0 OR MIT |
| [security-framework](https://github.com/kornelski/rust-security-framework) | 3.7.0 | Llavero de macOS | MIT OR Apache-2.0 |
| [tray-icon](https://github.com/tauri-apps/tray-icon) | 0.29.0 | Icono en la bandeja | MIT OR Apache-2.0 |

Las indirectas (607 paquetes en total) están en [DEPENDENCIAS.md](DEPENDENCIAS.md).

## Tipografías incluidas en la interfaz

egui trae sus fuentes dentro del binario: Ubuntu (Ubuntu Font Licence 1.0), Hack (MIT y Bitstream Vera), Noto Emoji (OFL-1.1) y emoji-icon-font (MIT).

## Programas externos

No van dentro del instalador. La aplicación los instala si tú lo pides, con winget en Windows; en macOS se usa Homebrew.

| Programa | Para qué | Licencia |
|---|---|---|
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | Videos, audio, listas y subtítulos de sitios | Unlicense; sus ejecutables incluyen código GPLv3+ |
| [FFmpeg](https://ffmpeg.org) ([gyan.dev](https://www.gyan.dev/ffmpeg/builds/)) | Unir pistas, recortar y convertir | GPL-3.0 en esa compilación |
| [Deno](https://deno.com) | Ejecuta el JavaScript que yt-dlp necesita | MIT |
| [gallery-dl](https://github.com/mikf/gallery-dl) (opcional) | Galerías de imágenes | GPL-2.0 |
| [whisper.cpp](https://github.com/ggml-org/whisper.cpp) (dentro de FFmpeg) | Transcribir en el equipo | MIT |
| [Modelos Whisper](https://huggingface.co/ggerganov/whisper.cpp) (opcional, revisión fijada y SHA-256) | Reconocimiento de voz | MIT |

## Herramientas de construcción y publicación

| Herramienta | Para qué | Licencia |
|---|---|---|
| [Rust](https://www.rust-lang.org) | Lenguaje y compilador | MIT o Apache-2.0 |
| [NSIS](https://nsis.sourceforge.io) | Instalador de Windows | zlib/libpng |
| [mingw-w64](https://www.mingw-w64.org) | Compilar para Windows desde Linux | Varias, permisivas en el entorno de ejecución |
| [GitHub Actions](https://docs.github.com/actions): checkout, upload-artifact, download-artifact, attest-build-provenance | Compilar y publicar | MIT |
| [Sigstore](https://www.sigstore.dev) | Firma de procedencia de cada archivo | Apache-2.0 |
| [shields.io](https://shields.io) | Insignias del README | CC0-1.0 |
| [Playwright](https://playwright.dev) | Pruebas y capturas de la extensión | Apache-2.0 |

## Proyectos consultados

Sirvieron para comparar funciones. Ninguno figura como dependencia.

### Punto de partida

| Proyecto | Qué es | Licencia |
|---|---|---|
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | Descargador de línea de órdenes; este sí se usa como programa externo | Unlicense |
| [OmniGet](https://github.com/tonhowtf/omniget) | Aplicación de escritorio para videos, cursos y libros | GPL-3.0 |
| [VidBee](https://github.com/nexmoe/VidBee) | Descarga, transcripción y resúmenes | MIT |
| [Media Downloader](https://github.com/mhogomchungu/media-downloader) | Interfaz en Qt para yt-dlp y otros | GPL-2.0 o posterior |
| [Captae](https://github.com/sol1560/Captae) | Captura de medios desde el navegador | No verificada; consulta su repositorio |

### Gestores de descargas comparados

| Proyecto | Tecnología | Destaca en | Licencia |
|---|---|---|---|
| [AB Download Manager](https://github.com/amir1376/ab-download-manager) | Kotlin | Colas, programador, apagado al terminar, temas | Apache-2.0 |
| [Ghost Downloader 3](https://github.com/xiaoyouchr/ghost-downloader-3) | Python y Qt | Muchos protocolos, portapapeles, plugins, Android | GPL-3.0 |
| [Mister Download Manager](https://github.com/anefzaoui/misterdownloadmanager) | Rust y egui | El más cercano a IDM: torrents, MCP, CLI, muchos idiomas | GPL-3.0 |
| [Gopeed](https://github.com/GopeedLab/gopeed) | Go y Flutter | Varios protocolos, extensiones propias, servidor MCP | GPL-3.0 |
| [Brisk](https://github.com/AminBhst/brisk) | Flutter | Colas e interfaz multiplataforma | GPL-3.0 |
| [Motrix](https://github.com/agalwood/Motrix) | TypeScript | Torrents y proxy | MIT |
| [Motrix Next](https://github.com/AnInsomniacy/motrix-next) | Tauri | Interfaz moderna y checksum | MIT |
| [Surge](https://github.com/surge-downloader/Surge) | Go | Terminal, reparto dinámico de segmentos, espejos | MIT |
| [XDM](https://github.com/subhra74/xdm) | Kotlin y Java | Checksum, renovar enlaces vencidos | GPL-3.0 |
| [Maglev](https://github.com/Kaos599/Maglev) | React Native, Kotlin, Rust (solo Android) | Torrents, enlaces de Drive y MediaFire, navegador con bloqueo de anuncios, decisiones ante duplicados, reglas de Wi-Fi y carga | GPL-3.0 |
| [Prism](https://github.com/FortoGraphy/prism-download-manager) | Rust | Extensión en la tienda de Chrome y en Firefox, FTP, HLS, DASH, torrents, MCP, CLI, envío por red local, procedencia Sigstore | MIT |

## Aviso de seguridad conocido

`ringbuf` 0.4.8 tiene el aviso [RUSTSEC-2026-0293](https://rustsec.org/advisories/RUSTSEC-2026-0293). Llega a través de librqbit, cuya versión más reciente (9.1.0) todavía lo usa, así que aún no se puede actualizar. Revisando el código, librqbit solo lo usa con bytes, un caso que no dispara el fallo. Además, `cargo audit` marca como sin mantenimiento a chrono, paste, rustls-pemfile y ttf-parser.
