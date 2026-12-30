Unicode True
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
Name "MicFX 0.7.2 Native Preview 9"
OutFile "MicFX-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\MicFXNativePreview"

RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "assets\MicFX.ico"
UninstallIcon "assets\MicFX.ico"
VIProductVersion "0.7.2.9"
VIAddVersionKey "ProductName" "MicFX Native Preview"
VIAddVersionKey "FileDescription" "MicFX for Windows x64"
VIAddVersionKey "FileVersion" "0.7.2"
VIAddVersionKey "LegalCopyright" "Copyright (C) 2026 @newbeeta"
!define MUI_ABORTWARNING
!define MUI_ICON "assets\MicFX.ico"
!define MUI_UNICON "assets\MicFX.ico"
!define MUI_WELCOMEPAGE_TEXT "Install MicFX for this Windows user. Close any open copy of MicFX before upgrading.$\r$\n$\r$\nNative preview with egui. Installs separately from MicFX Beta. Choose the optional VB-CABLE driver for other apps.$\r$\nVB-CABLE by VB-Audio · www.vb-cable.com$\r$\nVB-CABLE is a donationware, all participations are welcome."
!insertmacro MUI_PAGE_WELCOME

!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\MicFX.exe"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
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
 MessageBox MB_OK "Close MicFX using Menu > Exit before installing."
 Abort
${EndIf}
FunctionEnd

Section "MicFX application" main
SectionIn RO
SetOutPath "$INSTDIR"
File "dist\MicFX.exe"
File "dist\README.txt"
File "dist\NOTICE.txt"
File "LICENSE"
WriteUninstaller "$INSTDIR\Uninstall-MicFX.exe"
WriteRegStr HKCU "Software\MicFXNativePreview" "Path" "$INSTDIR"
WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MicFXNativePreview" "DisplayName" "MicFX Native Preview"
WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MicFXNativePreview" "DisplayVersion" "0.7.2 Native Preview 9"
WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MicFXNativePreview" "DisplayIcon" "$INSTDIR\MicFX.exe"
WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MicFXNativePreview" "UninstallString" '"$INSTDIR\Uninstall-MicFX.exe"'
CreateShortcut "$SMPROGRAMS\MicFX Native Preview.lnk" "$INSTDIR\MicFX.exe"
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
CreateShortcut "$DESKTOP\MicFX Native Preview.lnk" "$INSTDIR\MicFX.exe"
SectionEnd
Section "Uninstall"
FindWindow $0 "" "MicFX Native Preview"
${If} $0 != 0
 MessageBox MB_OK "Close MicFX using Menu > Exit before uninstalling."
 Abort
${EndIf}
Delete "$SMPROGRAMS\MicFX Native Preview.lnk"
Delete "$DESKTOP\MicFX Native Preview.lnk"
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

