# Especificación 1.7.0

Cada función tiene un resultado observable (ODD), reglas (SDD) y pruebas escritas antes del código (TDD).

## Reglas de privacidad para todo
- Nada sale del equipo salvo las peticiones que la persona pide. Sin telemetría.
- Cookies y claves nunca van al historial en texto plano, a registros ni a la interfaz.
- Todo acceso nuevo desde fuera (teléfono) está apagado de fábrica.

## Ver el contenido de un ZIP
**Resultado:** sé qué hay dentro antes de bajarlo, gastando unos pocos KB.
- Se leen solo el final del archivo y su índice, con peticiones por rango (incluye ZIP64).
- Límites: índice de 8 MB y 10 000 entradas. Los nombres se muestran, nunca se usan como rutas.
- Si el servidor no admite rangos o no es un ZIP, se explica y no se descarga nada.

## Vigilar un hilo
**Resultado:** lo que se publique en un hilo aparece en mi carpeta sin volver a mirar.
- Se revisa cada 5 minutos como mínimo. Solo enlaces a imágenes, video, audio y archivos.
- Cada enlace se baja una vez. Opción de ignorar lo que ya estaba.
- Los enlaces del hilo no son de confianza: solo direcciones públicas de Internet.
- Tres errores 404 seguidos detienen la vigilancia. Máximo 200 archivos por revisión.
- No envía cookies: hilos que exigen sesión no funcionan.

## Cookies que sobreviven a un reinicio
**Resultado:** reanudo tras reiniciar en un sitio con sesión.
- Cifradas: Windows con DPAPI (cuenta del usuario); Mac con una clave en el Llavero; Linux con una clave de permisos 600.
- Solo de descargas sin terminar. Se borran al completar, cancelar o quitar.
- Se puede desactivar. Sin clave disponible no se guardan.

## Convertir formatos
**Resultado:** obtengo una copia en otro formato sin tocar el original.
- Video: mp4, mkv, webm, mov, gif. Audio: mp3, m4a, opus, flac, wav, ogg. Imagen: jpg, png, webp.
- Usa FFmpeg local, sin acceso a red. Nunca sobrescribe.
- Solo se pide desde la ventana de la aplicación.

## Control desde el teléfono
**Resultado:** desde mi Wi-Fi veo el avance, pauso, reanudo, cancelo y envío un enlace.
- Apagado de fábrica. Solo en una dirección IPv4 privada.
- Se vincula con un código QR. La clave va en el fragmento del enlace y no viaja por la red.
- Cada orden va firmada (HMAC-SHA256) con hora y número de un solo uso.
- No abre, borra ni lee archivos. Los enlaces enviados deben ser públicos.
- **Límite:** es HTTP. Quien esté en la misma red puede ver nombres y enlaces. Solo para redes propias.

## Icono en la bandeja (Windows y Mac)
**Resultado:** cierro la ventana y las descargas siguen.
- Menú: Abrir, Pausar todo, Reanudar todo, Salir. Se puede desactivar.
- Abrir la aplicación otra vez muestra la ventana que ya existe.
- Con "suspender o apagar al terminar" activo, cerrar minimiza en lugar de ocultar.

## Licencia
GPL-3.0 desde la 1.7.0. Las versiones anteriores siguen siendo MIT.
