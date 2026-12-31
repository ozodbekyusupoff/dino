; makensis -DVERSION=0.1.0 -DEXE=…\dino.exe -DOUT=…\Dino-Setup.exe pack\setup.nsi
Unicode true
!include MUI2.nsh
!include LogicLib.nsh
Name "Dino"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Dino"
InstallDirRegKey HKCU "Software\Dino" "InstallDir"
; For this user only, so Windows does not ask for an administrator.
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "dino.ico"
!define MUI_UNICON "dino.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\dino.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "Uzbek"
!define UN "Software\Microsoft\Windows\CurrentVersion\Uninstall\Dino"
!define WV "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

Section
  ; The web engine is part of Windows 11 and of updated Windows 10. Fetch it from Microsoft only where it is missing.
  SetRegView 32
  ReadRegStr $0 HKLM "${WV}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    DetailPrint "Microsoft WebView2…"
    nsExec::ExecToLog 'curl.exe -fsSL --proto =https -o "$PLUGINSDIR\wv2.exe" "https://go.microsoft.com/fwlink/p/?LinkId=2124703"'
    ExecWait '"$PLUGINSDIR\wv2.exe" /silent /install'
  ${EndIf}
  SetRegView 64
  SetOutPath "$INSTDIR"
  nsExec::Exec 'taskkill /IM dino.exe'
  Sleep 700
  File "/oname=dino.exe" "${EXE}"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Dino.lnk" "$INSTDIR\dino.exe"
  CreateShortcut "$DESKTOP\Dino.lnk" "$INSTDIR\dino.exe"
  WriteRegStr HKCU "Software\Dino" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UN}" "DisplayName" "Dino"
  WriteRegStr HKCU "${UN}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UN}" "Publisher" "Ozodbek Sobirjonovich"
  WriteRegStr HKCU "${UN}" "DisplayIcon" "$INSTDIR\dino.exe"
  WriteRegStr HKCU "${UN}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UN}" "EstimatedSize" 2500
  WriteRegDWORD HKCU "${UN}" "NoModify" 1
  WriteRegDWORD HKCU "${UN}" "NoRepair" 1
  ; Lets Windows offer Dino as the default browser.
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Dino" "" "Dino"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Dino\DefaultIcon" "" "$INSTDIR\dino.exe,0"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Dino\shell\open\command" "" '"$INSTDIR\dino.exe"'
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Dino\Capabilities" "ApplicationName" "Dino"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Dino\Capabilities" "ApplicationDescription" "A tiny web browser that an AI can drive."
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Dino\Capabilities\URLAssociations" "http" "DinoURL"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Dino\Capabilities\URLAssociations" "https" "DinoURL"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Dino\Capabilities\FileAssociations" ".html" "DinoURL"
  WriteRegStr HKCU "Software\RegisteredApplications" "Dino" "Software\Clients\StartMenuInternet\Dino\Capabilities"
  WriteRegStr HKCU "Software\Classes\DinoURL" "" "Dino"
  WriteRegStr HKCU "Software\Classes\DinoURL" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\DinoURL\DefaultIcon" "" "$INSTDIR\dino.exe,0"
  WriteRegStr HKCU "Software\Classes\DinoURL\shell\open\command" "" '"$INSTDIR\dino.exe" "%1"'
SectionEnd

; History and settings stay in %LOCALAPPDATA%\Dino: removing the app does not remove the person's data.
Section Uninstall
  nsExec::Exec 'taskkill /IM dino.exe'
  Sleep 700
  Delete "$INSTDIR\dino.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Dino.lnk"
  Delete "$DESKTOP\Dino.lnk"
  DeleteRegKey HKCU "${UN}"
  DeleteRegKey HKCU "Software\Dino"
  DeleteRegKey HKCU "Software\Clients\StartMenuInternet\Dino"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Dino"
  DeleteRegKey HKCU "Software\Classes\DinoURL"
SectionEnd
