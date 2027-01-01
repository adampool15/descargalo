# Cambios

Numeración: 1.X.0 para entregas con funciones nuevas y 1.X.Y para correcciones pequeñas.

## 1.12.0

- **Dos vistas**: la Simple de siempre y una Completa, con menú, barra de iconos, categorías por tipo con contador, tabla ordenable, espacio libre en disco y zona para arrastrar archivos. Se cambia con el botón «Vista».
- **Extensión**: también Simple (un botón grande de descarga) o Completa (pestañas Video, Página, Grabar y Lote).
- **Historias de Instagram**: ya se descargan aunque la dirección no tenga número (la primera que abres desde el inicio). La extensión toma la dirección que la propia página está reproduciendo, sin pedir nada más a Instagram.
- **Editar cualquier archivo**: recortar video o audio, comprimir (video, audio e imagen en tres niveles), comprimir en ZIP, reparar un video que no deja adelantar, convertir y cambiar proporción, en una sola ventana. El original no se toca.
- **Transcribir videos sin subtítulos** con Whisper, en tu equipo. Usa el FFmpeg que ya tienes; solo se descarga el modelo de voz, si lo pides (148 o 488 MB).
- **Galerías de imágenes** con gallery-dl, un extra opcional.
- Botón sobre los videos: debajo o al costado del video, casi invisible, con tu propio texto y colores rápidos.
- El instalador no incluye ningún componente nuevo pesado.

## 1.11.0

- **Video + subtítulos + transcripción** en una sola descarga, desde la aplicación, la extensión, el botón sobre el video y los agentes.
- Videos cortos: GIF con mejor color, fotogramas en JPG y cambio de proporción (9:16, 1:1, 4:5, 16:9) con fondo desenfocado o recortando.
- Extensión: guardar la página en un solo HTML o en Markdown. El HTML no ejecuta código ni se conecta a internet, y no guarda lo escrito en formularios.
- MCP para cualquier agente de IA (Claude, Codex, OpenCode, Cursor, Gemini CLI), no solo Claude.

## 1.10.2

- Historias y destacadas de Instagram: ya no fallan con «You need to log in». La extensión pide el archivo a Instagram desde tu pestaña, sin copiar cookies ni pasar por yt-dlp.
- Los demás botones y la aplicación explican qué hacer con una historia de Instagram.
- El ejecutable de Windows muestra la versión correcta (decía 1.8.0).

## 1.10.1
- El panel de la extensión ya no se queda en "Buscando datos del video" en páginas internas del navegador.
- Espaciado corregido en la sección de apariencia de la configuración.
- README con capturas nuevas y página de referencias con las licencias.

## 1.10.0
- Descargas a prueba de cortes: los datos se fuerzan a disco, se espera a que vuelva la red, se reanuda al abrir y las partes se reparten sobre la marcha.
- Descargas privadas con carpeta propia, con PIN o solo ocultas, dentro de Herramientas. No salen en la pantalla principal, la extensión, el teléfono ni los agentes. Los archivos no se cifran.
- Torrents y magnet: elegir archivos, reanudar y compartir apagado de fábrica. No trae buscador de torrents.
- Extensión: botón también en imágenes y en videos dentro de componentes cerrados, barra de recorte, "Analizar página" y grabación de la pestaña, la pantalla o una ventana.
- Historias: botón "Guardar historia" en Instagram, Facebook y TikTok, con tu sesión y de una en una. Los videos de historias de Facebook se graban con "Grabar esta pestaña". LinkedIn y Reddit no tienen historias. Probado con páginas simuladas, falta confirmarlo en las redes reales.
- Modo oscuro por defecto y filtros de pausadas y canceladas.
- Conexiones automáticas: empieza con 4 y suma hasta 16 mientras la velocidad suba.
- Avisos cuando un servidor no permite reanudar o el archivo cambió, y botón "Página de origen" para renovar un enlace vencido.
- Una grabación que un apagón dejó abierta se repara al volver a abrir.
- Seguridad: el navegador no puede abrir torrents del disco y las acciones de GitHub quedan fijadas por versión exacta.

## 1.9.0
- Inglés en la aplicación, la extensión y la página del teléfono. Sigue el idioma del sistema o se elige en los ajustes.
- Menos controles a la vista: la cola, las herramientas y las acciones masivas van en menús, y el panel de la extensión pliega lo ocasional.
- Las descargas del navegador solo se traspasan cuando la aplicación ya está recibiendo datos.
- El apagado o la suspensión programados se anulan si algo queda pausado, fallido o cancelado.
- Windows: corregidos los selectores de archivo y de carpeta.
- Reanudar exige la misma versión del archivo; si el servidor no la identifica, se empieza de nuevo.
- Dos descargas con el mismo nombre ya no se pisan.
- Seguridad: la dirección completa de la página ya no se envía a otros sitios, cada elemento de un lote recibe solo sus cookies y la captura se detiene si cambia la página.
- Un historial o una configuración dañados se guardan como `.corrupto` en lugar de sobrescribirse.

## 1.8.0
- Instalar ya no abre una ventana de comandos ni el Bloc de notas. La guía y los componentes están dentro de la aplicación.
- Nuevo icono y logo.
- Modo claro, oscuro o como el sistema.
- Panel de opciones: analizar el enlace, recortar con una barra o escribiendo tiempos, varios fragmentos, idioma del audio, subtítulos dentro del video, quitar patrocinios y guardar miniatura.
- Calidad 1440p y audio en M4A, Opus, FLAC y WAV.
- Transcripción a texto desde los subtítulos, también para agentes de IA.
- Extensión: capturar lo visible o la página completa, guardar la página (.mhtml), imprimir a PDF y listar los archivos de la página.
- Ajustes por pestañas y guía MCP.
- Pedir dos veces lo mismo ya no duplica la descarga.
- Seguridad: se actualiza la biblioteca del servidor local (dos avisos RustSec de gravedad media).

## 1.7.0
- Ver el contenido de un ZIP antes de bajarlo (desde la aplicación o el clic derecho).
- Vigilar un hilo de foro y bajar los archivos nuevos.
- Convertir video, audio e imagen a otros formatos sin tocar el original.
- Control desde el teléfono con código QR en la red local (desactivado de fábrica).
- Icono en la bandeja de Windows y en la barra de menús de macOS.
- Las cookies de las descargas sin terminar se guardan cifradas y sobreviven a un reinicio (se puede desactivar).
- La licencia pasa de MIT a GPL-3.0. Las versiones anteriores siguen siendo MIT.

## 1.6.0
- Descarga en lote con rangos `[01-20]`, huella SHA-256 y archivos `.txt` arrastrados.
- Servidor MCP para agentes de IA, desactivado de fábrica y limitado a direcciones públicas.
- Cola programada, suspender o apagar al terminar y aviso en la barra de tareas.
- Cambiar el enlace vencido de un archivo sin perder el avance.
- Verificación SHA-256 antes de entregar el archivo y botón para calcular la huella.
- Aviso de enlaces copiados en el portapapeles (opcional, nunca descarga solo).
- Ventana de Ajustes y botón para copiar los enlaces seleccionados.
- La extensión acepta rangos al pegar varios enlaces.
- Autoría de Diesan en la aplicación, el instalador y la extensión.
- Los instaladores los compila GitHub y llevan firma de procedencia; se publican en Releases.

## 1.5.0
- Versión para macOS 11 o superior (Apple Silicon e Intel).
- Recorte sin escribir tiempos: botones "Desde aquí" y "Hasta aquí" sobre el video.
- Conexiones por archivo (1 a 16) y proxy HTTP o SOCKS5.
- Al reanudar se comprueba que el archivo del servidor no haya cambiado.
- El avance se guarda durante la descarga, así un apagón no obliga a empezar de cero.
- Dos descargas con el mismo nombre ya no se pisan.
- Los archivos descargados quedan marcados como provenientes de Internet, para que el sistema avise antes de ejecutarlos.
- La captura de descargas del navegador solo lo cancela cuando la aplicación ya está recibiendo el archivo.
- Correcciones al cancelar videos con carpetas por tipo y al cerrar FFmpeg en macOS y Linux.

## 1.4.0
- La aplicación pasa a llamarse Descárgalo (antes Bajador).
- El instalador quita la versión anterior y conserva configuración e historial.

## 1.3.0
- Botón sobre los videos configurable: activar o desactivar, posición, tamaño, estilo, color, siempre visible, acción al hacer clic y sitios ocultos.
- Página de configuración con vista previa.
- Atajos de teclado para video, MP3 y botón.
- Límite de velocidad y carpetas por tipo en la aplicación.

## 1.2.0
- Historial, actualización automática de yt-dlp, listas de reproducción, subtítulos, recorte y descargas en grupo.
- La extensión funciona sin la aplicación con archivos directos.

## 1.1.0
- Interfaz renovada, detección de datos del video, elección de calidad y MP3.

## 1.0.0
- Primera versión.
