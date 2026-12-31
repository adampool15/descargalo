Unicode true
!include "MUI2.nsh"
Name "Descárgalo"
OutFile "Descargalo-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Descargalo"
BrandingText "Diesan · diesan.pages.dev"
VIProductVersion "1.11.0.0"
VIAddVersionKey /LANG=1034 "ProductName" "Descárgalo"
VIAddVersionKey /LANG=1034 "CompanyName" "Diesan"
VIAddVersionKey /LANG=1034 "LegalCopyright" "© 2026 Diego Sánchez (Diesan)"
VIAddVersionKey /LANG=1034 "FileDescription" "Instalador de Descárgalo"
VIAddVersionKey /LANG=1034 "FileVersion" "1.11.0"
RequestExecutionLevel user
!define MUI_ICON "descargalo.ico"
!define MUI_UNICON "descargalo.ico"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Descargalo"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"

!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\descargalo.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir Descárgalo"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Spanish"

; Versiones anteriores se llamaban Bajador. Se quitan el programa y sus accesos.
; La carpeta de su extensión se actualiza en el sitio para que el navegador conserve los ajustes.
Function QuitarBajador
  StrCpy $0 "$LOCALAPPDATA\Programs\Bajador"
  IfFileExists "$0\*.*" 0 fin
  nsExec::Exec 'taskkill /IM bajador.exe /F'
  DeleteRegValue HKCU "${RUNKEY}" "Bajador"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bajador"
  Delete "$DESKTOP\Bajador.lnk"
  RMDir /r "$SMPROGRAMS\Bajador"
  Delete "$0\bajador.exe"
  Delete "$0\componentes.cmd"
  Delete "$0\actualizar.cmd"
  Delete "$0\LEEME.txt"
  Delete "$0\desinstalar.exe"
  IfFileExists "$0\extension\manifest.json" 0 fin
  SetOutPath "$0\extension"
  File "../extension/*"
  SetOutPath "$TEMP"
fin:
FunctionEnd

Section "Descárgalo" S1
  SectionIn RO
  nsExec::Exec 'taskkill /IM descargalo.exe /F'
  Call QuitarBajador
  SetOutPath "$INSTDIR"
  File "../app/target/x86_64-pc-windows-gnu/release/descargalo.exe"
  File "/oname=LICENCIA.txt" "../LICENSE"
  File "/oname=AVISO.txt" "../NOTICE"
  SetOutPath "$INSTDIR\extension"
  File "../extension/*"
  SetOutPath "$INSTDIR"
  CreateDirectory "$SMPROGRAMS\Descárgalo"
  CreateShortcut "$SMPROGRAMS\Descárgalo\Descárgalo.lnk" "$INSTDIR\descargalo.exe"
  ; Versiones anteriores dejaban scripts y un texto: ahora todo está dentro de la aplicación.
  Delete "$SMPROGRAMS\Descárgalo\Instalar componentes.lnk"
  Delete "$SMPROGRAMS\Descárgalo\Actualizar yt-dlp.lnk"
  Delete "$SMPROGRAMS\Descárgalo\Instrucciones.lnk"
  Delete "$INSTDIR\componentes.cmd"
  Delete "$INSTDIR\actualizar.cmd"
  Delete "$INSTDIR\LEEME.txt"
  CreateShortcut "$DESKTOP\Descárgalo.lnk" "$INSTDIR\descargalo.exe"
  ; Obliga a Windows a releer los iconos (guarda los antiguos en caché).
  System::Call "shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)"
  WriteUninstaller "$INSTDIR\desinstalar.exe"
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "Descárgalo"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "1.11.0"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "Diesan"
  WriteRegStr HKCU "${UNKEY}" "URLInfoAbout" "https://diesan.pages.dev"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\descargalo.exe"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\desinstalar.exe"'
SectionEnd

Section "Iniciar con Windows (minimizado)" S2
  WriteRegStr HKCU "${RUNKEY}" "Descárgalo" '"$INSTDIR\descargalo.exe" --minimized'
SectionEnd

Section "Uninstall"
  nsExec::Exec 'taskkill /IM descargalo.exe /F'
  DeleteRegValue HKCU "${RUNKEY}" "Descárgalo"
  DeleteRegKey HKCU "${UNKEY}"
  Delete "$DESKTOP\Descárgalo.lnk"
  RMDir /r "$SMPROGRAMS\Descárgalo"
  RMDir /r "$INSTDIR\extension"
  Delete "$INSTDIR\descargalo.exe"
  Delete "$INSTDIR\componentes.cmd"
  Delete "$INSTDIR\actualizar.cmd"
  Delete "$INSTDIR\LEEME.txt"
  Delete "$INSTDIR\desinstalar.exe"
  RMDir "$INSTDIR"
  RMDir /r "$LOCALAPPDATA\Programs\Bajador\extension"
  RMDir "$LOCALAPPDATA\Programs\Bajador"
SectionEnd
