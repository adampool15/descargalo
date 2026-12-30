# Auditoría y comparativa (diciembre 2026)

## Alcance
Se clonaron diez proyectos y se buscaron sus funciones en el código, con lectura dirigida de sus README y archivos clave. No es una revisión línea por línea de esos proyectos ni se ejecutaron. El código de Descárgalo sí se revisó completo en la aplicación y en la lógica de la extensión.

**Licencias.** GPL-3.0 es copyleft: quien distribuya una versión modificada debe publicar su código con la misma licencia. MIT es permisiva: cualquiera puede reutilizar el código, incluso en un producto cerrado, si conserva el aviso de autoría. Muchos gestores de descargas usan GPL-3.0 para que las mejoras de terceros sigan siendo públicas. Desde la 1.7.0 Descárgalo usa GPL-3.0; las versiones hasta la 1.6.0 conservan la licencia MIT. Hasta ahora solo se han tomado ideas de otros proyectos, no código.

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
| [Maglev](https://github.com/Kaos599/Maglev) | React Native, Kotlin, Rust (solo Android) | GPL-3.0 | Torrents, enlaces de Drive y MediaFire, navegador con bloqueo de anuncios, decisiones ante duplicados, reglas de Wi-Fi y carga |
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
| Vigilar un hilo de foro y bajar lo nuevo | Hecho en 1.7.0 |
| Ver el contenido de un ZIP antes de bajarlo | Hecho en 1.7.0 |
| Control desde el teléfono | Hecho en 1.7.0, solo en la red local |
| Convertir formatos | Hecho en 1.7.0 |

## Implementado en 1.6.0
Lote, programador, acción al terminar, aviso, verificación SHA-256, cambio de enlace, portapapeles, MCP, autoría y firma de procedencia.

## Implementado en 1.7.0
Vista de ZIP, hilos vigilados, conversión de formatos, control desde el teléfono, icono en la bandeja, cookies cifradas y cambio a GPL-3.0.

## Implementado en 1.8.0
Instalación sin ventanas de comandos, marca nueva, tema claro y oscuro, panel de opciones con recorte visual, más formatos, transcripciones, capturas y archivos en la extensión, guía MCP.

## Revisión de 1.8.0
Revisión propia del código, sin auditor independiente.

### Seguridad
| Hallazgo | Estado |
|---|---|
| `tiny_http` 0.12.0: contrabando de peticiones e inyección de cabeceras (RUSTSEC-2026-0730 y 0729) | Corregido con 0.12.2 |
| `chrono`, `paste`, `rustls-pemfile` y `ttf-parser` marcados sin mantenimiento | Sin vulnerabilidad conocida; vigilar |
| Los agentes podían necesitar leer transcripciones | Solo las terminadas que pidió un agente, con tope de tamaño |
| Capturas desde la extensión | Solo las puede pedir el panel, no una página web; se cancelan si cambias de pestaña |
| Permiso nuevo `pageCapture` | Necesario para guardar la página |

### Arquitectura y robustez
- La interfaz se separó en `theme`, `options`, `settings`, `help` y `extra`. `ui.rs` sigue rondando las 1000 líneas: falta separar la lista de descargas y las ventanas de lote y listas.
- Añadir lo mismo dos veces devuelve la descarga existente. Instalar componentes y capturar la página no se ejecutan en paralelo.
- Los candados (`lock().unwrap()`) propagan un fallo previo: si un hilo entra en pánico con un candado tomado, otros pueden fallar.

### Experiencia de uso
| Hallazgo | Estado |
|---|---|
| Las casillas sin marcar casi no se veían | Corregido |
| El panel de opciones quedaba con muy poca altura | Corregido |
| Instalar abría una consola y un archivo de texto | Corregido |
| La barra inferior y el panel de la extensión están densos | Pendiente |
| Sin prueba con lector de pantalla ni interfaz en inglés | Pendiente |

## Lo que sigue pendiente

| Prioridad | Falta | Motivo |
|---|---|---|
| 1 | Pruebas en Windows, Mac, Brave, YouTube y sitios reales | La interfaz y la extensión solo se probaron en Linux |
| 1 | Certificado de Windows y notarización en Mac | Cuestan dinero o requieren solicitud y verificación de identidad |
| 2 | Ideas de Maglev: enlaces de nubes, qué hacer con duplicados, seguir archivos ya empezados, revisar espacio libre, copia de seguridad de ajustes | Útiles en escritorio, sin código reutilizable |
| 3 | Buscar subtítulos, carpetas favoritas, fuentes RSS | Beneficio menor |
| 3 | Firefox e interfaz en inglés | No se pudo probar en Firefox |
| 3 | Reparto dinámico de segmentos y espejos | Esfuerzo medio, beneficio según el servidor |
| No recomendado | Torrents, FTP y eD2k | Alto esfuerzo y cambia el propósito |

## Riesgos aceptados
- Cualquier programa de tu propio equipo puede hablar con el puerto local si imita el origen de la extensión.
- La extensión pide acceso a todos los sitios y a las cookies. Es necesario para detectar video y descargar con tu sesión.
- Con MCP activado, la comprobación de dirección pública no cubre las redirecciones de videos (yt-dlp) ni un DNS que cambie entre la comprobación y la conexión.
- El control desde el teléfono usa HTTP sin cifrar. Las órdenes van firmadas y no se repiten, pero quien espíe tu red puede ver nombres y enlaces, y quien pueda alterar el tráfico podría cambiar la página. Viene desactivado.
- La clave que cifra las cookies protege frente a copias del archivo, no frente a programas que ya se ejecutan con tu usuario.
- Los instaladores tienen firma de procedencia, no certificado de Windows ni de Apple.
