# Plan de corrección (auditorías de la 1.8.0)

Fuentes: auditoría técnica (S01 a S13, R01 a R08, C01 a C10) y de experiencia de uso (U01 a U20).

## Entrega 1.9.0

| Orden | Qué | Hallazgos | Cómo se comprueba |
|---|---|---|---|
| 1 | No perder descargas ni apagar de más | R01, R02, R03, R05, U01, U02, U10 | Pruebas automáticas |
| 2 | Coherencia de datos | R04, R06, R07 (parcial), R08 | Pruebas automáticas |
| 3 | Alcance local de seguridad | S01, S06, S10, S11 (parcial), S13 | Pruebas automáticas y navegador |
| 4 | Interfaz menos densa y código dividido | U03, U13, U15, U20, contraste | Capturas |
| 5 | Inglés | Pedido del autor | Prueba de textos sin traducir |

## Estado tras la 1.9.0

| Situación | Hallazgos |
|---|---|
| Corregido | R01, R02, R03, R04, R05, R08, S01, S06, S10, S13, U01, U02, U10 |
| Parcial | R06 (falta validar la huella antes de convertir un recorte), R07 (un hilo vigilado marca como visto antes de saber si bajó), S11 (falta carpeta temporal privada), U03 (la lista de reproducción sigue viniendo marcada), U15 (faltan filtros de pausadas y canceladas) |
| Sin hacer | U09, U13, U20, contraste y foco de la sección 6 |
| Idioma | Los mensajes de error del motor siguen solo en español |

## Siguiente entrega (no entra en la 1.9.0)

| Qué | Hallazgos | Por qué espera |
|---|---|---|
| Permiso de sesión por sitio y canal nativo verificado | S02, U08, C07 | Cambia cómo se instala y requiere probar en Chrome y Brave reales |
| Proteger `main` en GitHub y fijar Actions | S03 | Cambia ajustes de la cuenta: requiere tu autorización |
| Destinos públicos de extremo a extremo | S04 | Requiere controlar la red de yt-dlp |
| Teléfono cifrado y con revocación por equipo | S05 | Rediseño del emparejamiento |
| Secretos del proxy, identidad por agente, cuotas y herramientas externas | S07, S08, S09, S12 | Alcance medio, después de lo anterior |
| «Analizar página» con inventario y selección persistente | C01 a C10, U04 a U07, U16 | Es una función nueva: necesita su propia especificación |
| Teclado en el botón flotante, refresco por fila, control móvil | U11, U12, U17, U19 | Requiere pruebas con navegador y teléfono reales |
