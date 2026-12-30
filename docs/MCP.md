# Usar Descárgalo desde Claude (MCP)

MCP permite que un asistente de IA use Descárgalo como herramienta. Funciona con tu cuenta y tu plan de Claude, sin clave de API: el asistente corre en tu equipo y habla con la aplicación, también local.

**Dónde funciona:** la app de escritorio de Claude, Claude Code y otros clientes MCP locales. **No funciona** desde claude.ai en el navegador ni desde el teléfono, porque no pueden alcanzar un programa de tu equipo.

## 1. Activar

En Descárgalo: **Ajustes > Agentes de IA > Permitir agentes de IA (MCP)**.

## 2. Conectar

### App de escritorio de Claude
1. En Claude abre **Ajustes > Desarrollador > Editar configuración**.
2. En Descárgalo pulsa **Copiar configuración** y pégala en `claude_desktop_config.json`. Si ya tienes otros servidores, añade solo la entrada `descargalo` dentro de `mcpServers`.
3. Cierra Claude del todo y ábrelo de nuevo.

En Windows se ve así (cambia `TU_USUARIO`):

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
En Descárgalo pulsa **Copiar orden** y ejecútala en la terminal. En PowerShell:

```powershell
claude mcp add --scope user descargalo -- "$env:LOCALAPPDATA\Programs\Descargalo\descargalo.exe" mcp
```

Comprueba con `claude mcp list`.

## 3. Herramientas

| Herramienta | Qué hace |
|---|---|
| `descargar` | De 1 a 100 enlaces. Calidad: `auto`, `archivo`, `mejor`, `1080`, `720`, `480`, `mp3` o `transcripcion` |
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
