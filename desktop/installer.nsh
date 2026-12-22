; The app and its server start each other again, so ending one of them is not enough before their files are replaced or removed.
; Without a server beside it, it is a version from before there was one, and knows nothing of this.
!macro SIDEGRID_QUIT
  ${If} ${FileExists} "$INSTDIR\sidegrid-server.exe"
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    DetailPrint "Closing ${PRODUCTNAME}"
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --quit'
  ${EndIf}
!macroend

!define SIDEGRID_LINES_STAY "Lines of ${PRODUCTNAME} are still in the settings of Claude Code or Codex.$\r$\n$\r$\nClose both. If Sidegrid 1 is on this PC, switch the coding agents off there first. Then choose Retry.$\r$\n$\r$\nCancel goes on without that. Then take out the lines that have sidegrid-hook in them yourself: they are in .claude\settings.json and .codex\hooks.json, in your user folder."

; The box for the data is below this text, and only says "Delete the application data".
!define MUI_UNCONFIRMPAGE_TEXT_TOP "This takes Sidegrid off this PC. Your screens, widgets, settings and backups stay, unless you tick the box below: then all of them are deleted too, for good."

; A program that is in use is waited for, or everything stays as it was: half of a version is worse than the old one.
AllowSkipFiles off

; An update that was cut off goes on at the next start, or when the user signs in. Not once somebody has installed or taken away one by
; hand: it would come back, or in the place of the newer one.
!macro SIDEGRID_NO_UPDATE
  ${If} $UpdateMode <> 1
    Delete "$LOCALAPPDATA\${BUNDLEID}\v2\cache\updates\update.json"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\RunOnce" "${PRODUCTNAME}"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro SIDEGRID_QUIT
  !insertmacro SIDEGRID_NO_UPDATE
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro SIDEGRID_QUIT
  !insertmacro SIDEGRID_NO_UPDATE
  ; What Sidegrid wrote into the settings of the coding agents goes with it. An update keeps it: the program they start is only replaced.
  ; When a line stays, it starts a program that is gone, and what the user had in its place isn't shown. So they hear it before that.
  ${If} $UpdateMode <> 1
  ${AndIf} ${FileExists} "$INSTDIR\sidegrid-server.exe"
    ${Do}
      DetailPrint "Taking Sidegrid out of the settings of the coding agents"
      nsExec::ExecToLog '"$INSTDIR\sidegrid-server.exe" --forget-agents'
      Pop $0
      ${If} $0 == 0
        ${ExitDo}
      ${EndIf}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${SIDEGRID_LINES_STAY}" /SD IDCANCEL IDRETRY +2
      ${ExitDo}
    ${Loop}
    DetailPrint "Removing what Windows keeps for the scripts of packages"
    nsExec::ExecToLog '"$INSTDIR\sidegrid-server.exe" --forget-scripts'
    Pop $0
    DetailPrint "Taking the sidegrid command out of the terminal"
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --forget-terminal'
  ${EndIf}
  ; The user ticked that box. What comes after this goes into a folder that a link in it leads to, and empties that too. This only takes
  ; the link.
  ${If} $UpdateMode <> 1
  ${AndIf} $DeleteAppDataCheckboxState = 1
    DetailPrint "Deleting your screens, widgets, settings and backups"
    nsExec::ExecToLog '"$SYSDIR\cmd.exe" /d /c rd /s /q "$APPDATA\${BUNDLEID}"'
    Pop $0
    nsExec::ExecToLog '"$SYSDIR\cmd.exe" /d /c rd /s /q "$LOCALAPPDATA\${BUNDLEID}"'
    Pop $0
  ${EndIf}
!macroend
