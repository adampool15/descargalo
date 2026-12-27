<div align="center">

<img src="docs/icono.png" width="96" alt="Icono de Descárgalo">

# Descárgalo

**Descarga video, audio, imágenes y texto desde las páginas que estás viendo.**
Aplicación en Rust para Windows y extensión para Brave y Chrome.

![Versión](https://img.shields.io/badge/versión-1.4.0-2563eb)
![Plataforma](https://img.shields.io/badge/Windows-10%20y%2011-0ea5e9)
![Rust](https://img.shields.io/badge/Rust-egui-dea584)
![Licencia](https://img.shields.io/badge/licencia-MIT-22c55e)

[**Descargar instalador**](https://github.com/adampool15/descargalo/raw/main/descargas/Descargalo-Setup.exe) · [**Descargar extensión**](https://github.com/adampool15/descargalo/raw/main/descargas/Descargalo-Extension.zip) · [Cambios](CHANGELOG.md)

<img src="docs/aplicacion.png" width="760" alt="Ventana principal de Descárgalo">

</div>

## Qué hace

- Botón sobre cada video para elegir calidad o MP3.
- Descargas por partes con 8 conexiones, pausa y reanudación.
- YouTube y streaming HLS o DASH mediante [yt-dlp](https://github.com/yt-dlp/yt-dlp) y FFmpeg.
- Listas de reproducción, subtítulos en `.srt` y recorte de fragmentos.
- Una por una o en grupo: varios enlaces, imágenes marcadas, medios detectados.
- Historial, carpetas por tipo y límite de velocidad.
- Actualización automática de yt-dlp.

## El botón, a tu gusto

<img src="docs/boton.png" width="760" alt="Distintos diseños y posiciones del botón">

Cambia posición, tamaño, estilo y color, déjalo siempre visible, ocúltalo en un sitio o desactívalo.

<img src="docs/configuracion.png" width="420" alt="Página de configuración de la extensión">

| Atajo | Acción |
|---|---|
| `Alt+Shift+D` | Descargar el video de la pestaña |
| `Alt+Shift+M` | Descargar en MP3 |
| `Alt+Shift+H` | Activar o desactivar el botón |

## Instalación

### Aplicación y extensión
1. Ejecuta `Descargalo-Setup.exe`. Si Windows muestra "Windows protegió su PC", pulsa **Más información** y **Ejecutar de todas formas** (el instalador no está firmado).
2. Deja marcada la instalación de componentes (yt-dlp, FFmpeg y Deno).
3. Abre `brave://extensions` o `chrome://extensions`, activa **Modo de desarrollador**, pulsa **Cargar descomprimida** y elige `%LOCALAPPDATA%\Programs\Descargalo\extension`.
4. Recarga las pestañas abiertas.

Si tenías la versión anterior (Bajador), el instalador la quita y conserva la configuración y el historial. En el navegador pulsa **Recargar** en la extensión. Si prefieres cargarla desde la carpeta nueva, quítala y vuelve a cargarla (se pierden sus ajustes).

### Solo la extensión
Descomprime `Descargalo-Extension.zip` y cárgalo igual que en el paso 3.

| Función | Solo extensión | Con la aplicación |
|---|:---:|:---:|
| Archivos, imágenes, texto y videos directos | ✅ | ✅ |
| YouTube y streaming | ❌ | ✅ |
| MP3, recorte, subtítulos y listas | ❌ | ✅ |
| Descarga por partes, carpetas y límite de velocidad | ❌ | ✅ |

## Cómo funciona

```
Página web ──► Extensión (Manifest V3) ──► 127.0.0.1:47800 ──► Aplicación (Rust)
                      │                                             ├─ Descargador propio
                      └─► Descargas del navegador (sin la app)      └─ yt-dlp + FFmpeg
```

La aplicación solo escucha en tu equipo y solo acepta peticiones de esta extensión. No hay telemetría. Las cookies se usan para descargar lo que tú pides y no se guardan en el historial.

## Compilar

En Linux, con `mingw-w64`, `nsis`, `zip` y el destino `x86_64-pc-windows-gnu`:

```sh
./build.sh
```

En Windows, con [Rust](https://rustup.rs): `cd app && cargo build --release` (la compilación del icono necesita `windres` de mingw-w64 en el PATH).

## Estado del proyecto

Probado en Linux con páginas de prueba locales. Falta validar a fondo en Windows, Brave, YouTube y sitios reales. Si algo falla, abre un [issue](https://github.com/adampool15/descargalo/issues).

## Ideas para próximas versiones

- Programar descargas a una hora.
- Icono en la bandeja del sistema y aviso al terminar.
- Transcripción de audio y video a texto.
- Versión para Firefox.
- Servidor MCP para pedir descargas desde un asistente de IA.
- Tema claro e interfaz en inglés.

## Uso responsable

Descarga solo contenido propio, libre o para el que tengas permiso. Respeta los derechos de autor y las condiciones de cada sitio. Descárgalo no descarga contenido protegido con DRM.

## Créditos y licencia

Usa [yt-dlp](https://github.com/yt-dlp/yt-dlp), [FFmpeg](https://ffmpeg.org), [Deno](https://deno.com) y [egui](https://github.com/emilk/egui). Cada uno tiene su propia licencia.

Descárgalo se publica con licencia [MIT](LICENSE).
