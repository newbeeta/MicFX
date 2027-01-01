Target amd64-unicode
Unicode True
CRCCheck force
ShowInstDetails show
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
Name "MicFX"
!define VERSION "0.7.2.27"
OutFile "MicFX-Installer.exe"
InstallDir "$LOCALAPPDATA\Programs\MicFXNativePreview"

RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "assets\MicFX.ico"
UninstallIcon "assets\MicFX.ico"
VIProductVersion "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "ProductName" "MicFX"
VIAddVersionKey "FileDescription" "MicFX for Windows x64"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright (C) 2026 MicFX"
!define MUI_ABORTWARNING
!define MUI_ICON "assets\MicFX.ico"
!define MUI_UNICON "assets\MicFX.ico"
!define MUI_WELCOMEPAGE_TITLE "MicFX Setup"
!define MUI_WELCOMEPAGE_TEXT "Version ${VERSION} $\r$\n$\r$\nInstall MicFX for this Windows user. Close any open copy of MicFX before upgrading.$\r$\n$\r$\nMicFX installs separately from MicFX Beta. Choose the optional VB-CABLE driver for other apps.$\r$\nVB-CABLE by VB-Audio · www.vb-cable.com$\r$\nVB-CABLE is a donationware, all participations are welcome."
!insertmacro MUI_PAGE_WELCOME

!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\MicFX.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch MicFX"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro SetupLog line
 FileOpen $9 "$TEMP\MicFX-Setup.log" a
 FileSeek $9 0 END
 FileWrite $9 "MicFX ${VERSION} x64 - ${line}$\r$\n"
 FileClose $9
!macroend

Function .onInstFailed
 !insertmacro SetupLog "Installation failed"
 MessageBox MB_OK|MB_ICONSTOP "MicFX installation failed. Close MicFX in the system tray and check the setup details." /SD IDOK
FunctionEnd

Function .onInstSuccess
 !insertmacro SetupLog "Installation completed"
FunctionEnd

Function .onInit
!insertmacro SetupLog "Setup started"
${IfNot} ${RunningX64}
 MessageBox MB_OK "MicFX requires 64-bit Windows."
 Abort
${EndIf}
${GetParameters} $1
${If} $1 == "/MICFXUPDATE"
 StrCpy $2 100
 ${Do}
  FindWindow $0 "" "MicFX Native Preview"
  ${If} $0 == 0
   ${ExitDo}
  ${EndIf}
  Sleep 100
  IntOp $2 $2 - 1
 ${LoopUntil} $2 == 0
${EndIf}
FindWindow $0 "" "MicFX Native Preview"
${If} $0 != 0
 !insertmacro SetupLog "MicFX still running"
 MessageBox MB_OK|MB_TOPMOST "Close MicFX using Menu > Exit before installing." /SD IDOK
 Abort
${EndIf}
FunctionEnd

Section "MicFX application" main
SectionIn RO
!insertmacro SetupLog "Installing application"
SetOutPath "$INSTDIR"
File "dist\MicFX.exe"
File "dist\README.txt"
File "dist\NOTICE.txt"
File "LICENSE"
WriteUninstaller "$INSTDIR\Uninstall-MicFX.exe"
WriteRegStr HKCU "Software\MicFXNativePreview" "Path" "$INSTDIR"
WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MicFXNativePreview" "DisplayName" "MicFX"
WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MicFXNativePreview" "DisplayVersion" "${VERSION}"
WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MicFXNativePreview" "DisplayIcon" "$INSTDIR\MicFX.exe"
WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MicFXNativePreview" "UninstallString" '"$INSTDIR\Uninstall-MicFX.exe"'
Delete "$SMPROGRAMS\MicFX Native Preview.lnk"
Rename "$DESKTOP\MicFX Native Preview.lnk" "$DESKTOP\MicFX (x64).lnk"
CreateShortcut "$SMPROGRAMS\MicFX (x64).lnk" "$INSTDIR\MicFX.exe"
SectionEnd
Section /o "Virtual Microphone Driver - VB-CABLE by VB-Audio"
ReadRegStr $0 HKLM "SYSTEM\CurrentControlSet\Services\VBAudioVACMME" "ImagePath"
StrCmp $0 "" launch_vb
MessageBox MB_OK "VB-CABLE is already registered. Driver setup skipped."
Goto end_vb
launch_vb:
InitPluginsDir
SetOutPath "$PLUGINSDIR\VB"
File "vendor\VBCABLE\*.*"
ClearErrors
ExecShellWait "runas" "$PLUGINSDIR\VB\VBCABLE_Setup_x64.exe" "" SW_SHOWNORMAL
IfErrors vb_failed
MessageBox MB_OK "If you installed VB-CABLE, restart Windows before using Virtual Mic."
Goto end_vb
vb_failed:
MessageBox MB_OK "VB-CABLE setup did not launch. See README.txt to install it manually."
end_vb:
SetOutPath "$INSTDIR"
SectionEnd
Section /o "Desktop shortcut"
CreateShortcut "$DESKTOP\MicFX (x64).lnk" "$INSTDIR\MicFX.exe"
SectionEnd
Section "Uninstall"
FindWindow $0 "" "MicFX Native Preview"
${If} $0 != 0
 MessageBox MB_OK "Close MicFX using Menu > Exit before uninstalling."
 Abort
${EndIf}
Delete "$SMPROGRAMS\MicFX Native Preview.lnk"
Delete "$DESKTOP\MicFX Native Preview.lnk"
Delete "$SMPROGRAMS\MicFX (x64).lnk"
Delete "$DESKTOP\MicFX (x64).lnk"
DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MicFXNativePreview"
DeleteRegValue HKCU "Software\MicFXNativePreview" "Path"
ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "MicFX Native Preview"
StrCmp $0 '"$INSTDIR\MicFX.exe"' 0 +2
DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "MicFX Native Preview"
Delete "$INSTDIR\MicFX.exe"
Delete "$INSTDIR\README.txt"
Delete "$INSTDIR\NOTICE.txt"
Delete "$INSTDIR\LICENSE"
Delete "$INSTDIR\Uninstall-MicFX.exe"
RMDir "$INSTDIR"
SectionEnd

