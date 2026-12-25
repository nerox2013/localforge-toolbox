; NSIS Installer Script — Silo (compilable on Linux with makensis or Windows)
!include "MUI2.nsh"

Name "Silo 1.0.0"
OutFile "..\dist\Silo-Setup.exe"
Unicode True
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\LocalForge"
InstallDirRegKey HKCU "Software\LocalForge" "Install_Dir"

!define MUI_ABORTWARNING
!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\silo.exe"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Silo (required)" SecMain
    SectionIn RO
    SetOutPath "$INSTDIR"
    ; IMPORTANT: Do NOT include portable.flag here so the installed version uses %APPDATA%\LocalForge
    File "..\dist\Silo-Portable\silo.exe"
    File "..\README.md"
    File "..\assets\icon.ico"

    WriteUninstaller "$INSTDIR\Uninstall.exe"

    ; Add/Remove Programs registry entry (HKCU — no admin privileges required)
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Silo" "DisplayName" "Silo"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Silo" "DisplayVersion" "1.0.0"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Silo" "Publisher" "Silo"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Silo" "DisplayIcon" "$INSTDIR\silo.exe"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Silo" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Silo" "NoModify" 1
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Silo" "NoRepair" 1

    ; Start Menu shortcuts
    CreateDirectory "$SMPROGRAMS\Silo"
    CreateShortcut "$SMPROGRAMS\Silo\Silo.lnk" "$INSTDIR\silo.exe" "" "$INSTDIR\icon.ico"
    CreateShortcut "$SMPROGRAMS\Silo\Uninstall Silo.lnk" "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Desktop shortcut" SecDesktop
    CreateShortcut "$DESKTOP\Silo.lnk" "$INSTDIR\silo.exe" "" "$INSTDIR\icon.ico"
SectionEnd

Section "Uninstall"
    Delete "$INSTDIR\silo.exe"
    Delete "$INSTDIR\README.md"
    Delete "$INSTDIR\icon.ico"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"

    Delete "$DESKTOP\Silo.lnk"
    Delete "$SMPROGRAMS\Silo\Silo.lnk"
    Delete "$SMPROGRAMS\Silo\Uninstall Silo.lnk"
    RMDir "$SMPROGRAMS\Silo"

    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Silo"
    DeleteRegKey HKCU "Software\LocalForge"
SectionEnd
