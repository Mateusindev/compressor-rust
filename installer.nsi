; Gera o instalador: makensis installer.nsi (após cargo build --release --target x86_64-pc-windows-gnu)
Unicode true
Name "Συμπιεστής"
OutFile "CompressorPDF-Setup.exe"
Icon "assets\icon.ico"
UninstallIcon "assets\icon.ico"
InstallDir "$LOCALAPPDATA\CompressorPDF"
RequestExecutionLevel user

Section
  SetOutPath "$INSTDIR"
  File "target\x86_64-pc-windows-gnu\release\pdfcompress.exe"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  ; Atalhos com o nome antigo (v0.1.0)
  Delete "$SMPROGRAMS\Compressor de PDF.lnk"
  Delete "$DESKTOP\Compressor de PDF.lnk"
  CreateShortcut "$SMPROGRAMS\Συμπιεστής.lnk" "$INSTDIR\pdfcompress.exe"
  CreateShortcut "$DESKTOP\Συμπιεστής.lnk" "$INSTDIR\pdfcompress.exe"
  ; Mesmo caminho do .exe: sem isso o Windows mantém o ícone antigo em cache.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CompressorPDF" "DisplayName" "Συμπιεστής"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CompressorPDF" "DisplayIcon" "$INSTDIR\pdfcompress.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CompressorPDF" "UninstallString" "$\"$INSTDIR\Desinstalar.exe$\""
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\pdfcompress.exe"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Συμπιεστής.lnk"
  Delete "$DESKTOP\Συμπιεστής.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CompressorPDF"
SectionEnd
