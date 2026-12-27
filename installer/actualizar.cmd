@echo off
chcp 65001 >nul
echo Actualizando yt-dlp...
winget upgrade --id yt-dlp.yt-dlp -e --source winget
pause
