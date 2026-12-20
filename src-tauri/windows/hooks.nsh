; InfoPanel Studio, as Sidegrid was called until 1.4.0-beta.8. Its product name named its install folder, uninstall entry,
; shortcuts and startup entry, so Windows would keep it beside Sidegrid as a second app: the installer takes it away. It is
; found by the folder its installer recorded, and only when that folder still holds infopanel-studio.exe. Its settings and
; data stay where they are: Sidegrid moves them at its first start (src-tauri/src/paths.rs `moves`).
!define OLD_PRODUCT "InfoPanel Studio"
!define OLD_EXE "infopanel-studio.exe"
!define OLD_MANUKEY "Software\F3NN3X\InfoPanel Studio"
!define OLD_UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\InfoPanel Studio"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"

Var OldInstDir
; 1 when InfoPanel Studio had that shortcut: Sidegrid gets one in its place (an update makes none of its own).
Var OldStartMenuLink
Var OldDesktopLink

!macro NSIS_HOOK_PREINSTALL
  ; The files earlier versions shipped and this one doesn't. NSIS only overwrites, so an update would keep the bundled
  ; Node (node\, gone since 1.3.0-beta.19) and old app\ files (hashed web chunks of every earlier version). app\ holds only
  ; what the installer writes; settings and dashboard data live elsewhere. Only over an existing install.
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    RMDir /r "$INSTDIR\node"
    RMDir /r "$INSTDIR\app"
  ${EndIf}

  StrCpy $OldStartMenuLink 0
  StrCpy $OldDesktopLink 0
  ReadRegStr $OldInstDir HKCU "${OLD_MANUKEY}" ""
  ${If} $OldInstDir != ""
  ${AndIf} $OldInstDir != $INSTDIR
  ${AndIf} ${FileExists} "$OldInstDir\${OLD_EXE}"
    DetailPrint "Removing ${OLD_PRODUCT} from $OldInstDir"
    ; An update started from it has quit it already; a hook call may still run its helper.
    nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM ${OLD_EXE}'
    Pop $0
    nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM ips-agent.exe'
    Pop $0
    Sleep 500
    ${If} ${FileExists} "$SMPROGRAMS\${OLD_PRODUCT}.lnk"
      StrCpy $OldStartMenuLink 1
      Delete "$SMPROGRAMS\${OLD_PRODUCT}.lnk"
    ${EndIf}
    ${If} ${FileExists} "$DESKTOP\${OLD_PRODUCT}.lnk"
      StrCpy $OldDesktopLink 1
      Delete "$DESKTOP\${OLD_PRODUCT}.lnk"
    ${EndIf}
    ; The startup entry: Sidegrid makes its own at its first start when the moved settings ask for one.
    DeleteRegValue HKCU "${RUNKEY}" "${OLD_PRODUCT}"
    RMDir /r "$OldInstDir"
    DeleteRegKey HKCU "${OLD_UNINSTKEY}"
    DeleteRegKey HKCU "${OLD_MANUKEY}"
    DeleteRegKey /ifempty HKCU "Software\F3NN3X"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $OldStartMenuLink = 1
    CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  ${EndIf}
  ${If} $OldDesktopLink = 1
    CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "$DESKTOP\${PRODUCTNAME}.lnk"
  ${EndIf}
!macroend

; Removes the coding agent hooks before uninstalling, so none is left pointing at a deleted sidegrid-agent.exe (the ones
; that ran ips-agent.exe or node.exe go too). Only when the app installed them (it keeps the marker file while they are on).
!macro NSIS_HOOK_PREUNINSTALL
  ${If} ${FileExists} "$APPDATA\${BUNDLEID}\agents-installed"
    nsExec::Exec '"$INSTDIR\sidegrid-agent.exe" remove-hooks'
    Pop $0
    Delete "$APPDATA\${BUNDLEID}\agents-installed"
  ${EndIf}
!macroend

; After uninstalling: the folders a version from before 1.3.0-beta.19 left behind.
!macro NSIS_HOOK_POSTUNINSTALL
  RMDir /r "$INSTDIR\node"
  RMDir /r "$INSTDIR\app"
!macroend
