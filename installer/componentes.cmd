@echo off
chcp 65001 >nul
echo Descargalo necesita yt-dlp, FFmpeg y Deno. Se instalan con winget (oficial de Microsoft).
echo Si winget pide aceptar condiciones, lee y responde.
echo.
where winget >nul 2>nul || (echo No se encontro winget. Instala "Instalador de aplicacion" desde Microsoft Store. & pause & exit /b 1)
for %%P in (yt-dlp.yt-dlp Gyan.FFmpeg DenoLand.Deno) do (
  echo ---- %%P
  winget install --id %%P -e --source winget
)
echo.
echo Listo. Cierra y vuelve a abrir Descargalo.
pause
