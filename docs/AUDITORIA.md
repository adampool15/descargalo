# Auditoría y comparativa (diciembre 2026)

## Alcance
Se clonaron diez proyectos y se buscaron sus funciones en el código, con lectura dirigida de sus README y archivos clave. No es una revisión línea por línea de esos proyectos ni se ejecutaron. El código de Descárgalo sí se revisó completo en la aplicación y en la lógica de la extensión.

**Licencias.** GPL-3.0 es copyleft: quien distribuya una versión modificada debe publicar su código con la misma licencia. MIT es permisiva: cualquiera puede reutilizar el código, incluso en un producto cerrado, si conserva el aviso de autoría. Descárgalo usa MIT por ser la opción más simple y abierta al reutilizarlo; el autor puede cambiarla en versiones futuras. Por eso de los proyectos GPL se toman ideas, nunca código.

## Alternativas

| Proyecto | Tecnología | Licencia | Destaca en |
|---|---|---|---|
| [AB Download Manager](https://github.com/amir1376/ab-download-manager) | Kotlin | Apache-2.0 | Colas, programador, apagado al terminar, temas |
| [Ghost Downloader 3](https://github.com/xiaoyouchr/ghost-downloader-3) | Python y Qt | GPL-3.0 | Muchos protocolos, portapapeles, plugins, Android |
| [Mister Download Manager](https://github.com/anefzaoui/misterdownloadmanager) | Rust y egui | GPL-3.0 | El más cercano a IDM: torrents, MCP, CLI, muchos idiomas |
| [Gopeed](https://github.com/GopeedLab/gopeed) | Go y Flutter | GPL-3.0 | Varios protocolos, extensiones propias, servidor MCP |
| [Brisk](https://github.com/AminBhst/brisk) | Flutter | GPL-3.0 | Colas e interfaz multiplataforma |
| [Motrix](https://github.com/agalwood/Motrix) | TypeScript | MIT | Torrents y proxy |
| [Motrix Next](https://github.com/AnInsomniacy/motrix-next) | Tauri | MIT | Interfaz moderna y checksum |
| [Surge](https://github.com/surge-downloader/Surge) | Go | MIT | Terminal, reparto dinámico de segmentos, espejos |
| [XDM](https://github.com/subhra74/xdm) | Kotlin y Java | GPL-3.0 | Checksum, renovar enlaces vencidos |
| [Prism](https://github.com/FortoGraphy/prism-download-manager) | Rust | MIT | Extensión en la tienda de Chrome y en Firefox, FTP, HLS, DASH, torrents, MCP, CLI, envío por red local, procedencia Sigstore |

## Lo que se corrigió en 1.5.0

| Gravedad | Problema | Efecto |
|---|---|---|
| Alta | Reanudar no comprobaba si el archivo del servidor había cambiado | Archivo corrupto sin aviso |
| Alta | Los ejecutables descargados no llevaban la marca de Internet | Windows no advertía al abrirlos |
| Alta | La captura cancelaba la descarga del navegador antes de saber si la app podía bajarla | Se perdían enlaces de un solo uso |
| Media | El avance por segmentos solo se guardaba al terminar o pausar | Tras un apagón se empezaba de cero |
| Media | Dos descargas simultáneas podían elegir el mismo nombre | Una pisaba a la otra |
| Baja | Cancelar un video con carpetas por tipo dejaba temporales | Basura en disco |
| Baja | En macOS y Linux, cancelar no cerraba FFmpeg | Proceso huérfano |
| Baja | Un cierre brusco podía dejar el archivo temporal de cookies | Sesión en la carpeta temporal |

## Lo que piden los usuarios

Fuentes: blogs comparativos, AlternativeTo, incidencias de GitHub, reseñas de extensiones y Lemmy. Las búsquedas devolvieron muy poco contenido directo de Reddit y 4chan, así que esta lista es orientativa y no mide cuántos piden cada cosa.

| Pedido | Estado en Descárgalo |
|---|---|
| Colas y programador | Hecho en 1.6.0 (una hora de inicio) |
| Lote y captura de enlaces | Hecho en 1.6.0 |
| Reanudar de forma fiable y renovar enlaces vencidos | Hecho; renovar solo en archivos directos |
| Portapapeles y verificación de huella | Hecho en 1.6.0 |
| Botón sobre el video como IDM | Ya existía |
| Firefox | Pendiente |
| Vigilar un hilo de foro y bajar lo nuevo | Pendiente |
| Ver el contenido de un ZIP antes de bajarlo | Pendiente |
| Control desde el teléfono | No previsto |

## Implementado en 1.6.0
Lote, programador, acción al terminar, aviso, verificación SHA-256, cambio de enlace, portapapeles, MCP, autoría y firma de procedencia.

## Lo que sigue pendiente

| Prioridad | Falta | Motivo |
|---|---|---|
| 1 | Pruebas en Windows, Mac, Brave, YouTube y sitios reales | Solo se probó en Linux |
| 1 | Certificado de Windows y notarización en Mac | Cuestan dinero o requieren solicitud y verificación de identidad |
| 2 | Icono en la bandeja | Sin un Windows real para probar, hay riesgo de dejar la ventana inaccesible |
| 2 | Cookies que sobrevivan a un reinicio | Exige guardarlas cifradas |
| 3 | Firefox e interfaz en inglés | No se pudo probar en Firefox |
| 3 | Reparto dinámico de segmentos y espejos | Esfuerzo medio, beneficio según el servidor |
| No recomendado | Torrents, FTP y eD2k | Alto esfuerzo y cambia el propósito |

## Riesgos aceptados
- Cualquier programa de tu propio equipo puede hablar con el puerto local si imita el origen de la extensión.
- La extensión pide acceso a todos los sitios y a las cookies. Es necesario para detectar video y descargar con tu sesión.
- Con MCP activado, la comprobación de dirección pública no cubre las redirecciones de videos (yt-dlp) ni un DNS que cambie entre la comprobación y la conexión.
- Los instaladores tienen firma de procedencia, no certificado de Windows ni de Apple.
