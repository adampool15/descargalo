# Cómo funciona Descárgalo

## Piezas

```mermaid
flowchart LR
  subgraph Navegador
    CT[content.js<br/>botón sobre el video] --> BG[background.js]
    PP[popup / opciones] --> BG
  end
  BG -->|HTTP 127.0.0.1:47800| SV[server.rs]
  BG -->|sin aplicación| ND[Descargas del navegador]
  IA[Cliente de IA] -->|stdio| MCP[mcp.rs] -->|token local| SV
  TEL[Teléfono] -->|red local :47801| RM[remote.rs]
  UI[Interfaz egui] --> MG
  HL[Hilos vigilados<br/>watch.rs] --> MG
  SV --> MG[manager.rs<br/>cola y estados]
  RM --> MG
  MG --> HT[http.rs<br/>archivos por partes]
  MG --> YT[ytdlp.rs<br/>video, audio, transcripción]
  MG --> CV[convert.rs<br/>FFmpeg]
  MG --> HS[(historial.json)]
  HT & YT & CV --> FS[(Carpeta de descargas)]
```

## Proceso de una descarga

```mermaid
sequenceDiagram
  actor P as Persona
  participant E as Extensión o app
  participant M as Gestor
  participant T as Motor (HTTP o yt-dlp)
  participant D as Disco
  P->>E: Elegir enlace y opciones
  E->>M: Solicitud (Request)
  M->>M: Validar y buscar un duplicado (un solo candado)
  alt ya existe igual en cola o bajando
    M-->>E: mismo id
  else nueva
    M->>M: Crear trabajo (En cola)
    M-->>E: id nuevo
  end
  M->>T: Ejecutar si hay cupo y llegó la hora
  T->>D: Escribir parcial
  T->>M: Avance y velocidad
  T->>T: Comprobar rango, versión y SHA-256
  T->>D: Publicar sin pisar archivos
  M-->>E: Completado o Error con motivo
```

### Elección del motor

| Tipo (`kind`) | Motor | Qué hace |
|---|---|---|
| `direct` | `http.rs` | Sondea, reparte en 1 a 16 conexiones, reanuda solo si la versión coincide |
| `video`, `audio` | `ytdlp.rs` | yt-dlp con FFmpeg: calidad, recorte, idioma, subtítulos |
| `transcript` | `ytdlp.rs` y `transcript.rs` | Baja subtítulos y los convierte en texto |
| `text` | `manager.rs` | Guarda el texto de la página como Markdown |
| `convert` | `convert.rs` | Convierte un archivo local (solo desde la ventana) |

### Estados

```mermaid
stateDiagram-v2
  [*] --> EnCola
  EnCola --> Descargando
  EnCola --> Pausado
  EnCola --> Cancelado
  Descargando --> Completado
  Descargando --> Fallido
  Descargando --> Pausado
  Descargando --> Cancelado
  Pausado --> EnCola
  Fallido --> EnCola
  Cancelado --> EnCola
  Completado --> [*]
```

Al cerrar la aplicación, lo que estaba en cola o descargando vuelve como Pausado.

## Modelo entidad relación

No hay base de datos: son estructuras en memoria guardadas como JSON. Las relaciones son lógicas.

```mermaid
erDiagram
  CONFIG ||--|| MANAGER : configura
  MANAGER ||--o{ JOB : coordina
  MANAGER ||--o{ WATCH : vigila
  JOB ||--|| REQUEST : pide
  JOB ||--|| INFO : avanza
  REQUEST ||--o{ COOKIE : usa
  INFO ||--|| META : describe
  INFO ||--o{ CHUNK : reanuda
  WATCH ||--o{ REQUEST : genera
  CONFIG {
    string folder
    int parallel
    int connections
    string proxy
    string theme
    string language
  }
  JOB {
    u64 id PK
    u8 state
    u64 done
    u64 total
    u64 generation
  }
  REQUEST {
    string kind
    string url
    string quality
    string start_end
    string subs
    string sha256
    bool agent
    bool public_only
  }
  INFO {
    string name
    path path
    string message
    string validator
  }
  META {
    string title
    string uploader
    float duration
    int height
  }
  CHUNK {
    u64 pos
    u64 end
  }
  COOKIE {
    string domain
    string path
    bool secure
    float expiration
    string value
  }
  WATCH {
    string url PK
    int minutes
    bool active
    set seen
  }
```

| Archivo | Contenido | Protección |
|---|---|---|
| `config.json` | Preferencias y proxy | Escritura atómica; copia `.corrupto` si no se puede leer |
| `historial.json` | Trabajos, rutas y enlaces | Solo su dueño (Unix); cookies cifradas |
| `hilos.json` | Páginas vigiladas | Solo su dueño (Unix) |
| `agentes.token`, `telefono.clave` | Claves locales | Solo su dueño (Unix) |
