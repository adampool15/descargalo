# Auditoría y comparativa (diciembre 2026)

## Alcance
Se clonaron nueve proyectos y se buscaron sus funciones en el código, con lectura dirigida de sus README y archivos clave. No es una revisión línea por línea de esos proyectos ni se ejecutaron. El código de Descárgalo sí se revisó completo en la aplicación y en la lógica de la extensión.

La mayoría usa licencia GPL-3.0. Descárgalo es MIT: se toman ideas, no código.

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

## Lo que sigue pendiente

| Prioridad | Falta | Quién lo tiene | Esfuerzo |
|---|---|---|---|
| 1 | Firma de código en Windows y notarización en Mac | Mister DM firma en Windows | Trámite y, en Apple, cuota anual |
| 1 | Pruebas en equipos reales y con sitios reales | Todos | Bajo |
| 2 | Cola programada y apagar al terminar | AB DM, Brisk, XDM | Medio |
| 2 | Bandeja del sistema y notificación | Casi todos | Medio |
| 2 | Verificación SHA-256 | AB DM, Gopeed, XDM | Bajo |
| 2 | Renovar un enlace vencido sin perder el avance | XDM | Medio |
| 2 | Las cookies no se guardan, así que reanudar tras reiniciar falla en sitios con sesión | | Medio |
| 3 | Reparto dinámico de segmentos y espejos | Surge, Gopeed, Mister DM | Medio |
| 3 | Monitor del portapapeles | Ghost, Motrix Next, Surge | Bajo |
| 3 | Firefox e interfaz en inglés | Varios | Medio |
| No recomendado por ahora | Torrents, FTP y eD2k | Ghost, Mister DM, Motrix | Alto, y cambia el propósito |

## Riesgos aceptados
- Cualquier programa de tu propio equipo puede hablar con el puerto local si imita el origen de la extensión.
- La extensión pide acceso a todos los sitios y a las cookies. Es necesario para detectar video y descargar con tu sesión.
- Los instaladores no están firmados.
