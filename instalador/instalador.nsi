; Uso: makensis /DVERSION=0.1.0 instalador\instalador.nsi
Unicode true
!include "MUI2.nsh"
!ifndef VERSION
  !define VERSION "0.1.0"
!endif
!define NOMBRE "Theme Descargador"
!define CLAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\ThemeDescargador"

Name "${NOMBRE}"
OutFile "..\dist\ThemeDescargador-${VERSION}-instalador.exe"
InstallDir "$LOCALAPPDATA\Programs\ThemeDescargador"
InstallDirRegKey HKCU "${CLAVE}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NOMBRE}"
VIAddVersionKey "FileDescription" "Instalador de ${NOMBRE}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Licencia MIT"

!define MUI_ICON "..\assets\icono.ico"
!define MUI_UNICON "..\assets\icono.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\theme-descargador.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Spanish"

Section "Programa"
  SetOutPath "$INSTDIR"
  ClearErrors
  File "..\target\release\theme-descargador.exe"
  IfErrors 0 +3
    MessageBox MB_ICONSTOP "Cierra ${NOMBRE} y vuelve a ejecutar el instalador." /SD IDOK
    Abort
  File "..\LICENSE"
  WriteUninstaller "$INSTDIR\desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\${NOMBRE}.lnk" "$INSTDIR\theme-descargador.exe"
  CreateShortcut "$DESKTOP\${NOMBRE}.lnk" "$INSTDIR\theme-descargador.exe"
  WriteRegStr HKCU "${CLAVE}" "DisplayName" "${NOMBRE}"
  WriteRegStr HKCU "${CLAVE}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${CLAVE}" "DisplayIcon" "$INSTDIR\theme-descargador.exe"
  WriteRegStr HKCU "${CLAVE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${CLAVE}" "UninstallString" '"$INSTDIR\desinstalar.exe"'
  WriteRegStr HKCU "${CLAVE}" "QuietUninstallString" '"$INSTDIR\desinstalar.exe" /S'
  WriteRegDWORD HKCU "${CLAVE}" "NoModify" 1
  WriteRegDWORD HKCU "${CLAVE}" "NoRepair" 1
SectionEnd

; Solo borra lo que instaló. Los theme.mp3 y los ajustes se conservan.
Section "Uninstall"
  Delete "$INSTDIR\theme-descargador.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NOMBRE}.lnk"
  Delete "$DESKTOP\${NOMBRE}.lnk"
  Delete "$LOCALAPPDATA\ThemeDescargador\herramientas\yt-dlp.exe"
  Delete "$LOCALAPPDATA\ThemeDescargador\herramientas\ffmpeg.exe"
  Delete "$LOCALAPPDATA\ThemeDescargador\herramientas\deno.exe"
  RMDir "$LOCALAPPDATA\ThemeDescargador\herramientas"
  Delete "$LOCALAPPDATA\ThemeDescargador\indice.json"
  RMDir "$LOCALAPPDATA\ThemeDescargador"
  DeleteRegKey HKCU "${CLAVE}"
SectionEnd
