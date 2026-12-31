# Usar Descárgalo desde un agente de IA (MCP)

MCP es el estándar para que un asistente de IA use programas como herramientas. Sirve cualquier cliente que admita servidores locales por `stdio`: la app de escritorio de Claude, Claude Code, Codex, OpenCode, Cursor, Gemini CLI y otros. Descárgalo no pide claves de API; la cuenta o la clave que use cada agente es cosa de ese programa.

**DeepSeek y otros modelos:** un modelo no ejecuta herramientas por sí mismo. Úsalo dentro de un cliente con MCP que permita elegirlo (por ejemplo OpenCode).

**No funciona** desde un chat en el navegador o el teléfono, porque no pueden alcanzar un programa de tu equipo.

## 1. Activar

En Descárgalo: **Ajustes > Agentes de IA > Permitir agentes de IA (MCP)**.

## 2. Conectar

El programa es `descargalo` y su argumento es `mcp`. En Windows la ruta es `C:\Users\TU_USUARIO\AppData\Local\Programs\Descargalo\descargalo.exe`.

### Claude (escritorio), Cursor, Gemini CLI
**Copiar configuración** en Descárgalo y pégala en el archivo del cliente:

| Cliente | Archivo |
|---|---|
| Claude de escritorio | `claude_desktop_config.json` (Ajustes > Desarrollador > Editar configuración) |
| Cursor | `~/.cursor/mcp.json` |
| Gemini CLI | `~/.gemini/settings.json` |

```json
{
  "mcpServers": {
    "descargalo": {
      "command": "C:\\Users\\TU_USUARIO\\AppData\\Local\\Programs\\Descargalo\\descargalo.exe",
      "args": ["mcp"]
    }
  }
}
```

### Claude Code
```powershell
claude mcp add --scope user descargalo -- "$env:LOCALAPPDATA\Programs\Descargalo\descargalo.exe" mcp
```

### Codex
```powershell
codex mcp add descargalo -- "$env:LOCALAPPDATA\Programs\Descargalo\descargalo.exe" mcp
```

O en `~/.codex/config.toml`:

```toml
[mcp_servers.descargalo]
command = 'C:\Users\TU_USUARIO\AppData\Local\Programs\Descargalo\descargalo.exe'
args = ["mcp"]
```

### OpenCode
En `opencode.json`. En versiones 1.x:

```json
{ "mcp": { "descargalo": { "type": "local", "command": ["C:\\ruta\\descargalo.exe", "mcp"], "enabled": true } } }
```

En versiones 2.x:

```json
{ "mcp": { "servers": { "descargalo": { "type": "local", "command": ["C:\\ruta\\descargalo.exe", "mcp"] } } } }
```

Las rutas y formatos vienen de la documentación de cada programa y pueden cambiar. El servidor cumple el protocolo, pero no se ha probado con todos estos clientes.

## 3. Herramientas

| Herramienta | Qué hace |
|---|---|
| `descargar` | De 1 a 100 enlaces. Calidad: `auto`, `archivo`, `mejor`, `1080`, `720`, `480`, `mp3`, `transcripcion` o `completo` (video, subtítulos y transcripción) |
| `estado` | Avance de las descargas pedidas por agentes |
| `leer_transcripcion` | Texto de una transcripción terminada (hasta 100 000 bytes) |
| `cancelar` | Cancela una descarga de un agente |

## Ejemplos

- "Descarga estos tres PDF."
- "Baja la transcripción de este video y resúmela en cinco puntos."
- "Guarda el audio de esta charla en MP3 y avísame cuando termine."

## Límites

- Solo direcciones públicas de Internet. No `localhost`, red interna ni archivos del equipo.
- Un agente solo ve, lee y cancela lo que pidieron agentes. No borra ni abre archivos.
- La transcripción sale de los subtítulos del sitio (español o inglés). Si el video no tiene, no hay transcripción.
- El texto de un video es contenido ajeno: puede incluir frases que parezcan órdenes. Revisa lo que el asistente proponga hacer después de leerlo.

## Si no funciona

1. Comprueba que la casilla de agentes está activada.
2. Revisa que la ruta del ejecutable existe.
3. Reinicia el cliente por completo.
