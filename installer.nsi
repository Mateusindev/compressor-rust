; Gera o instalador: makensis installer.nsi (após cargo build --release --target x86_64-pc-windows-gnu)
Unicode true
Name "Compressor de PDF"
OutFile "CompressorPDF-Setup.exe"
Icon "assets\icon.ico"
UninstallIcon "assets\icon.ico"
InstallDir "$LOCALAPPDATA\CompressorPDF"
RequestExecutionLevel user

Section
  SetOutPath "$INSTDIR"
  File "target\x86_64-pc-windows-gnu\release\pdfcompress.exe"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\Compressor de PDF.lnk" "$INSTDIR\pdfcompress.exe"
  CreateShortcut "$DESKTOP\Compressor de PDF.lnk" "$INSTDIR\pdfcompress.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CompressorPDF" "DisplayName" "Compressor de PDF"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CompressorPDF" "DisplayIcon" "$INSTDIR\pdfcompress.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CompressorPDF" "UninstallString" "$\"$INSTDIR\Desinstalar.exe$\""
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\pdfcompress.exe"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Compressor de PDF.lnk"
  Delete "$DESKTOP\Compressor de PDF.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CompressorPDF"
SectionEnd
