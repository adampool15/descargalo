# Seguridad

## Informar un fallo

No abras una incidencia pública. Usa **Security > Report a vulnerability** en este repositorio. Si el botón no aparece, abre una incidencia sin detalles pidiendo un canal privado.

Incluye la versión, el sistema, los pasos para reproducirlo y qué podría lograr un atacante. No envíes cookies, contraseñas ni archivos personales.

## Versiones con soporte

Solo la última publicada.

## Comprobar una descarga

Cada publicación trae `SHA256SUMS.txt` y una atestación de origen:

```bash
gh attestation verify Descargalo-Setup.exe --repo adampool15/descargalo
```
