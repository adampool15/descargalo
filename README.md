<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/marca/logo-oscuro.svg">
  <img src="docs/marca/logo-claro.svg" width="340" alt="Descárgalo">
</picture>

**Descarga video, audio, imágenes y texto desde las páginas que estás viendo.**
Aplicación en Rust para Windows y macOS, con extensión para Brave y Chrome.
Sin anuncios, sin cuentas y sin telemetría.

![Versión](https://img.shields.io/badge/versión-1.12.0-4f46e5)
![Plataforma](https://img.shields.io/badge/Windows%2010%2F11-·%20macOS%2011%2B-0ea5e9)
[![Compilación](https://github.com/adampool15/descargalo/actions/workflows/compilar.yml/badge.svg)](https://github.com/adampool15/descargalo/actions/workflows/compilar.yml)
![Rust](https://img.shields.io/badge/Rust-egui-dea584)
![Licencia](https://img.shields.io/badge/licencia-GPL--3.0-22c55e)

[**Windows**](https://github.com/adampool15/descargalo/releases/latest/download/Descargalo-Setup.exe) · [**macOS**](https://github.com/adampool15/descargalo/releases/latest/download/Descargalo-macOS.dmg) · [**Extensión**](https://github.com/adampool15/descargalo/releases/latest/download/Descargalo-Extension.zip)

[Capturas](#capturas) · [Instalación](#instalación) · [Cómo funciona](#cómo-funciona) · [Referencias y licencias](docs/REFERENCIAS.md) · [Cambios](CHANGELOG.md) · [Guía MCP](docs/MCP.md) · [Auditoría y hoja de ruta](docs/AUDITORIA.md)

<img src="docs/aplicacion.png" width="760" alt="Ventana principal de Descárgalo">

</div>

## Capturas

| Aplicación | Herramientas |
|:---:|:---:|
| <img src="docs/aplicacion.png" width="420" alt="Lista de descargas en modo oscuro"> | <img src="docs/herramientas.png" width="420" alt="Menú de herramientas: convertir, torrent, privadas y vigilar páginas"> |
| Avance por partes, velocidad y tiempo restante | Convertir, torrents, descargas privadas y páginas vigiladas |

**Vista completa.** El botón «Vista» cambia entre la ventana simple y esta, con menú, iconos y categorías:

<img src="docs/vista-completa.png" width="760" alt="Vista completa con barra de iconos, categorías y tabla de descargas">

| Guardar historia | Panel de la extensión |
|:---:|:---:|
| <img src="docs/historias.png" width="420" alt="Botón Guardar historia en una página de demostración"> | <img src="docs/panel.png" width="240" alt="Panel de la extensión con historial y grabación"> |

Las capturas usan archivos y páginas de demostración.

## Qué hace

- Botón sobre cada video para elegir calidad o MP3.
- Descargas por partes (1 a 16 conexiones), pausa y reanudación verificada.
- Proxy HTTP o SOCKS5.
- YouTube y streaming HLS o DASH mediante [yt-dlp](https://github.com/yt-dlp/yt-dlp) y FFmpeg.
- Listas de reproducción, subtítulos en `.srt` y recorte de fragmentos.
- Una por una o en grupo: varios enlaces, imágenes marcadas, medios detectados.
- Historial, carpetas por tipo y límite de velocidad.
- **Descarga en lote:** pega una lista o arrastra un `.txt`, con rangos como `foto[01-20].jpg` y huella SHA-256 opcional.
- Cola programada a una hora y suspender o apagar al terminar.
- Cambiar un enlace vencido sin perder lo descargado (archivos directos).
- Verificación SHA-256 y aviso de enlaces copiados (desactivado de fábrica).
- **Servidor MCP** para agentes de IA (desactivado de fábrica).
- Actualización automática de yt-dlp.
- **Contenido de un ZIP** antes de bajarlo.
- **Hilos vigilados:** baja lo nuevo de un foro o una página.
- **Conversión** de video, audio e imagen.
- **Control desde el teléfono** y **icono en la bandeja**.

## Novedades de la 1.12

- **Editar**: recortar, comprimir, ZIP, reparar, convertir y transcribir cualquier archivo ya descargado (o uno tuyo, desde Herramientas).
- **Whisper** para videos sin subtítulos, en tu equipo. El modelo se descarga solo si lo pides (Ajustes → Descargas → Extras opcionales).
- **Galerías de imágenes** con [gallery-dl](https://github.com/mikf/gallery-dl) como extra opcional.
- **Botón a tu gusto**: encima, debajo o al costado del video, casi invisible, con tu texto y color.

## Novedades de la 1.10

- **Aguanta cortes.** Si se va internet o se apaga el equipo, continúa desde donde quedó.
- **Historias.** En Instagram, Facebook y TikTok aparece "Guardar historia" para la que estás viendo. Son de otras personas: copia personal, sin republicar.
- **Torrents y magnet.** Eliges qué archivos bajar. Compartir viene apagado; aun así, las demás personas del torrent ven tu dirección IP.
- **Descargas privadas.** En Herramientas, con carpeta propia y PIN opcional. Ocultan, no cifran.
- **Analizar página y grabar.** Imágenes, audio, video, documentos y texto en una lista. Graba la pestaña, la pantalla o la ventana de un programa. El contenido con DRM no se puede grabar.

Usa torrents y grabaciones solo con contenido que tengas derecho a copiar.

## Opciones antes de descargar

**Video + subtítulos + transcripción** baja las tres cosas de una vez, en español o inglés, si el sitio tiene subtítulos.

- **Analizar enlace** muestra la duración y los idiomas disponibles.
- **Recorte** con barra de dos manijas o escribiendo tiempos. **Apartar y marcar otro** baja varios fragmentos.
- Idioma del audio, subtítulos en archivo o dentro del video, quitar patrocinios y guardar la miniatura.
- **Transcripción (.txt)** a partir de los subtítulos del sitio.
- Video de 480p a 4K y audio en MP3, M4A, Opus, FLAC o WAV.

## Guardar la página (extensión)

Página en un solo HTML (con imágenes, estilos y fuentes dentro, sin scripts ni conexión), página en Markdown, captura de lo visible o de la página completa, copia `.mhtml`, impresión a PDF y lista de archivos (PDF, Office, ZIP y otros). La captura completa cubre el desplazamiento principal de la página; las zonas con desplazamiento propio solo salen en la parte visible.

## ZIP, hilos y conversión

- **ZIP:** pega el enlace y pulsa **Ver contenido del ZIP**, o usa el clic derecho sobre el enlace. Solo se lee el índice. El servidor debe permitir descargas por partes.
- **Hilos:** botón **Hilos** o clic derecho **Vigilar este hilo**. Revisa cada 5 minutos como mínimo, sin tus cookies, y guarda en una carpeta por hilo. No sirve para páginas que solo muestran el contenido con JavaScript o tras iniciar sesión.
- **Convertir:** botón **Convertir**, el de una descarga terminada o arrastra un archivo. Video a MP4, MKV, WebM, MOV o GIF; audio a MP3, M4A, Opus, FLAC, WAV u OGG; imagen a JPG, PNG o WebP. Requiere FFmpeg. Pasar de un formato comprimido a otro pierde algo de calidad. En videos cortos también hay GIF (hasta 60 s), fotogramas JPG (uno por segundo) y cambio de proporción a 9:16, 1:1, 4:5 o 16:9 (hasta 10 min).

## Control desde el teléfono

1. En **Ajustes** activa **Controlar desde el teléfono**.
2. Escanea el código QR con un teléfono conectado a la misma red Wi-Fi.
3. Puedes ver el avance, enviar enlaces, pausar, reanudar y cancelar. No se pueden abrir ni borrar archivos.

Cada orden va firmada y no se puede repetir, pero la conexión es HTTP sin cifrar: alguien en tu misma red podría ver nombres y enlaces. No lo actives en redes públicas.

## Recorta mientras miras

<img src="docs/recorte.png" width="420" alt="Menú del botón con los campos de recorte">

Pausa donde empieza tu fragmento y pulsa **Desde aquí**; repite con **Hasta aquí**. Solo se descarga ese tramo.

## El botón, a tu gusto

<img src="docs/boton.png" width="760" alt="Distintos diseños y posiciones del botón">

Cambia posición, tamaño, estilo y color, déjalo siempre visible, ocúltalo en un sitio o desactívalo.

<img src="docs/configuracion.png" width="420" alt="Página de configuración de la extensión">

| Atajo | Acción |
|---|---|
| `Alt+Shift+D` | Descargar el video de la pestaña |
| `Alt+Shift+M` | Descargar en MP3 |
| `Alt+Shift+H` | Activar o desactivar el botón |

## Agentes de IA (MCP)

Funciona con cualquier agente que admita MCP: Claude, Codex, OpenCode, Cursor, Gemini CLI y otros. Actívalo en **Ajustes > Agentes de IA** y sigue la [guía MCP](docs/MCP.md). Viene desactivado y solo permite direcciones públicas.

## Comprobar que el archivo es auténtico

Las versiones desde la 1.6.0 las compila GitHub Actions y llevan firma de procedencia (Sigstore). Con [GitHub CLI](https://cli.github.com):

```sh
gh attestation verify Descargalo-Setup.exe --repo adampool15/descargalo
```

También puedes comparar la huella con `SHA256SUMS.txt` de la [versión publicada](https://github.com/adampool15/descargalo/releases/latest). Esto **no** es una firma Authenticode ni de Apple, así que Windows y macOS siguen mostrando su aviso.

## Instalación

### Aplicación y extensión
1. Ejecuta `Descargalo-Setup.exe`. Si Windows muestra "Windows protegió su PC", pulsa **Más información** y **Ejecutar de todas formas** (el instalador no tiene certificado de Windows).
2. Al abrir la aplicación por primera vez, pulsa **Instalar ahora** para los componentes (yt-dlp, FFmpeg y Deno).
3. Abre `brave://extensions` o `chrome://extensions`, activa **Modo de desarrollador**, pulsa **Cargar descomprimida** y elige `%LOCALAPPDATA%\Programs\Descargalo\extension` (la guía de la aplicación copia la ruta).
4. Recarga las pestañas abiertas.

Si tenías la versión anterior (Bajador), el instalador la quita y conserva la configuración y el historial. En el navegador pulsa **Recargar** en la extensión. Si prefieres cargarla desde la carpeta nueva, quítala y vuelve a cargarla (se pierden sus ajustes).

### macOS
1. Instala los componentes con [Homebrew](https://brew.sh): `brew install yt-dlp ffmpeg deno`
2. Abre `Descargalo-macOS.dmg` y arrastra Descárgalo a Aplicaciones.
3. La primera vez, clic derecho sobre la app y **Abrir**. La app no está notarizada por Apple; si macOS la bloquea, ve a **Ajustes del Sistema > Privacidad y seguridad > Abrir de todos modos**.
4. Carga la extensión desde `Descargalo-Extension.zip` descomprimido.

La versión de Mac se compila y arranca automáticamente en los servidores de GitHub. Todavía nadie la ha usado en un Mac real.

### Solo la extensión
Descomprime `Descargalo-Extension.zip` y cárgalo como en el paso 3 de Windows.

| Función | Solo extensión | Con la aplicación |
|---|:---:|:---:|
| Archivos, imágenes, texto y videos directos | ✅ | ✅ |
| YouTube y streaming | ❌ | ✅ |
| MP3, recorte, subtítulos y listas | ❌ | ✅ |
| Descarga por partes, carpetas y límite de velocidad | ❌ | ✅ |

## Cómo funciona

```mermaid
flowchart LR
  P[Página web] --> E[Extensión Manifest V3]
  E -->|127.0.0.1:47800| A[Aplicación en Rust]
  E -->|sin la app| N[Descargas del navegador]
  A --> D[Descargador propio por partes]
  A --> Y[yt-dlp + FFmpeg + Deno]
  A --> T[Torrents con librqbit]
  M[Agente de IA, MCP] -.opcional.-> A
  F[Teléfono en tu red] -.opcional.-> A
```

La aplicación escucha en tu equipo y acepta peticiones de esta extensión y, si los activas, de agentes de IA o de tu teléfono. No hay telemetría. Las cookies se usan para descargar lo que tú pides. Solo se guardan, cifradas, las de descargas sin terminar (DPAPI en Windows, Llavero en macOS) y se puede desactivar en Ajustes.

## Compilar

En Linux, con `mingw-w64`, `nsis`, `zip` y el destino `x86_64-pc-windows-gnu`:

```sh
./build.sh
```

En macOS: `./mac/build.sh`

En Windows, con [Rust](https://rustup.rs): `cd app && cargo build --release` (la compilación del icono necesita `windres` de mingw-w64 en el PATH).

## Estado del proyecto

Pruebas automáticas en Linux y macOS, y pruebas manuales en Linux con páginas locales. Falta validar a fondo en Windows, Mac, Brave, YouTube y sitios reales. Si algo falla, abre un [issue](https://github.com/adampool15/descargalo/issues).

## Hoja de ruta

1. Probar en equipos, navegadores y redes reales.
2. Versión para Firefox.
3. Certificado de firma para Windows y notarización en Mac.
4. Conexión nativa entre extensión y aplicación (pospuesta).

El detalle y el porqué están en [docs/AUDITORIA.md](docs/AUDITORIA.md).

## Uso responsable

Descarga solo contenido propio, libre o para el que tengas permiso. Respeta los derechos de autor y las condiciones de cada sitio. Descárgalo no descarga contenido protegido con DRM.

## Créditos y licencia

| Componente | Para qué | Licencia | ¿Va en el instalador? |
|---|---|---|---|
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | Videos de sitios | Unlicense (ejecutables: GPLv3+) | No, se instala aparte |
| [FFmpeg](https://ffmpeg.org), [compilación de gyan.dev](https://www.gyan.dev/ffmpeg/builds/) | Unir, recortar y convertir | GPL-3.0 | No, se instala aparte |
| [Deno](https://deno.com) | Motor de JavaScript que usa yt-dlp | MIT | No, se instala aparte |
| [egui / eframe](https://github.com/emilk/egui) | Interfaz | MIT o Apache-2.0 | Sí |
| [librqbit](https://github.com/ikatson/rqbit) | Torrents | Apache-2.0 | Sí |

La lista completa, con cada biblioteca, herramienta y proyecto consultado, está en [docs/REFERENCIAS.md](docs/REFERENCIAS.md).

Creado por **Diego Sánchez (Diesan)** · [diesan.pages.dev](https://diesan.pages.dev). Desde la 1.7.0 se publica con licencia [GPL-3.0](LICENSE): puedes usarlo y modificarlo, y si distribuyes una versión modificada debes publicar su código con la misma licencia. Las versiones hasta la 1.6.0 siguen siendo MIT.

## Documentación técnica

- [Arquitectura, proceso de descarga y modelo entidad relación](docs/ARQUITECTURA.md)
- [Plan de corrección de las auditorías](docs/PLAN-1.9.md)
