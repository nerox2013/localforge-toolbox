; Script NSIS — LocalForge Toolbox (compilable nativement sous Linux avec makensis ou Windows)
!include "MUI2.nsh"

Name "LocalForge Toolbox 1.0.0"
OutFile "..\dist\LocalForge-Setup.exe"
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
!define MUI_FINISHPAGE_RUN "$INSTDIR\localforge.exe"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "French"

Section "LocalForge Toolbox (obligatoire)" SecMain
    SectionIn RO
    SetOutPath "$INSTDIR"
    ; IMPORTANT : Ne PAS inclure portable.flag pour activer le mode INSTALLÉ (%APPDATA%\LocalForge)
    File "..\dist\LocalForge-Portable\localforge.exe"
    File "..\README.md"
    File "..\assets\icon.ico"

    WriteUninstaller "$INSTDIR\Uninstall.exe"

    ; Entrée Ajout/Suppression de programmes Windows (HKCU — sans droits admin requis)
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LocalForgeToolbox" "DisplayName" "LocalForge Toolbox"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LocalForgeToolbox" "DisplayVersion" "1.0.0"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LocalForgeToolbox" "Publisher" "LocalForge"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LocalForgeToolbox" "DisplayIcon" "$INSTDIR\localforge.exe"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LocalForgeToolbox" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LocalForgeToolbox" "NoModify" 1
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LocalForgeToolbox" "NoRepair" 1

    ; Raccourcis Menu Démarrer
    CreateDirectory "$SMPROGRAMS\LocalForge Toolbox"
    CreateShortcut "$SMPROGRAMS\LocalForge Toolbox\LocalForge Toolbox.lnk" "$INSTDIR\localforge.exe" "" "$INSTDIR\icon.ico"
    CreateShortcut "$SMPROGRAMS\LocalForge Toolbox\Désinstaller LocalForge Toolbox.lnk" "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Raccourci sur le Bureau" SecDesktop
    CreateShortcut "$DESKTOP\LocalForge Toolbox.lnk" "$INSTDIR\localforge.exe" "" "$INSTDIR\icon.ico"
SectionEnd

Section "Uninstall"
    Delete "$INSTDIR\localforge.exe"
    Delete "$INSTDIR\README.md"
    Delete "$INSTDIR\icon.ico"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"

    Delete "$DESKTOP\LocalForge Toolbox.lnk"
    Delete "$SMPROGRAMS\LocalForge Toolbox\LocalForge Toolbox.lnk"
    Delete "$SMPROGRAMS\LocalForge Toolbox\Désinstaller LocalForge Toolbox.lnk"
    RMDir "$SMPROGRAMS\LocalForge Toolbox"

    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LocalForgeToolbox"
    DeleteRegKey HKCU "Software\LocalForge"
SectionEnd
