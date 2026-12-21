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

!macro NSIS_HOOK_PREINSTALL
  !insertmacro SIDEGRID_QUIT
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro SIDEGRID_QUIT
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
  ${EndIf}
!macroend
