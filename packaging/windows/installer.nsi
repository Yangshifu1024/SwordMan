Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SwordMan"
!define MUI_ICON "SwordMan.ico"
!define MUI_UNICON "SwordMan.ico"

Name "SwordMan ${VERSION}"
OutFile "..\..\target\${OUTPUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\SwordMan"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
SetCompressor /SOLID lzma

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "SwordMan requires 64-bit Windows."
    Abort
  ${EndIf}
FunctionEnd

Section "SwordMan"
  SetOutPath "$INSTDIR"
  File "..\..\target\release\swordman.exe"
  WriteUninstaller "$INSTDIR\Uninstall-SwordMan.exe"
  CreateShortcut "$SMPROGRAMS\SwordMan.lnk" "$INSTDIR\swordman.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "SwordMan"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\swordman.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall-SwordMan.exe"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\SwordMan.lnk"
  Delete "$INSTDIR\swordman.exe"
  Delete "$INSTDIR\Uninstall-SwordMan.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
