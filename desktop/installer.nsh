; The app and its server start each other again, so ending one of them is not enough before their files are replaced or removed.
; Without a server beside it, it is a version from before there was one, and knows nothing of this. Neither does InfoPanel Studio 1.4, which
; has the same name and place: it would open. That one is closed by the installer's own part.
; What --quit ends with when the app runs as administrator and the installer doesn't: it can't be asked to quit then.
!define SIDEGRID_OUT_OF_REACH 5
!define SIDEGRID_IS_ADMIN "${PRODUCTNAME} runs as administrator, so it can't be closed from here: choose Quit at its icon by the clock, and then Retry."
!macro SIDEGRID_QUIT
  ${If} ${FileExists} "$INSTDIR\sidegrid-server.exe"
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    ClearErrors
    GetDLLVersion "$INSTDIR\${MAINBINARYNAME}.exe" $0 $1
    ; The first number of the version. One that can't be read is taken for ours.
    IntOp $0 $0 >> 16
    ${If} ${Errors}
    ${OrIf} $0 <> 1
      DetailPrint "Closing ${PRODUCTNAME}"
      ${Do}
        ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --quit' $0
        ${If} $0 <> ${SIDEGRID_OUT_OF_REACH}
          ${ExitDo}
        ${EndIf}
        MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${SIDEGRID_IS_ADMIN}" /SD IDCANCEL IDRETRY +2
        Abort "${SIDEGRID_IS_ADMIN}"
      ${Loop}
    ${EndIf}
  ${EndIf}
!macroend

; InfoPanel Studio 1.4 is where this one goes, so its program makes room. Its screens don't. The installer's own page then asks whether to
; uninstall it first, and that is its own uninstaller, whose box for the data takes all of it: so what is chosen there is not to.
!define INFOPANEL_STUDIO_GOES "InfoPanel Studio is on this PC (its last version, 1.4, was already called Sidegrid). Sidegrid comes in its place, so its program goes.$\r$\n$\r$\nWhat you made with it stays where it is, and nothing in it is changed. To go back later, uninstall Sidegrid first, and then install InfoPanel Studio 1.4 again.$\r$\n$\r$\nThe installer asks whether to uninstall it first. That isn't needed. If you do, leave its box for the application data empty: with it, everything you made is deleted."
!define MUI_CUSTOMFUNCTION_GUIINIT SidegridTold
; This is put in where everything it needs is there already.
!macro NSIS_HOOK_PREFINISHPAGE
  Function SidegridTold
    ${If} $PassiveMode <> 1
    ${AndIf} ${FileExists} "$INSTDIR\app\*.*"
    ${AndIf} ${FileExists} "$INSTDIR\sidegrid-agent.exe"
    ${AndIfNot} ${FileExists} "$INSTDIR\sidegrid-server.exe"
      StrCpy $ReinstallPageCheck 2
      MessageBox MB_OKCANCEL|MB_ICONINFORMATION "${INFOPANEL_STUDIO_GOES}" IDOK +2
      Quit
    ${EndIf}
  FunctionEnd
!macroend

!define SIDEGRID_LINES_STAY "Lines of ${PRODUCTNAME} are still in the settings of Claude Code or Codex.$\r$\n$\r$\nClose both. If InfoPanel Studio is on this PC, switch the coding agents off there first. Then choose Retry.$\r$\n$\r$\nCancel goes on without that. Then take out the lines that have sidegrid-hook in them yourself: they are in .claude\settings.json and .codex\hooks.json, in your user folder."

; The box for the data is below this text, and only says "Delete the application data".
!define MUI_UNCONFIRMPAGE_TEXT_TOP "This takes Sidegrid off this PC. Your screens, widgets, settings and backups stay, unless you tick the box below: then all of them are deleted too, for good. What you made with InfoPanel Studio stays in any case."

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

; Whether the user ticked that box.
Var SidegridDeletes

!macro NSIS_HOOK_PREUNINSTALL
  ; What the installer's own part does with the box is to empty the whole folder of this name, here and in the roaming one, and all that
  ; InfoPanel Studio 1.4 has is in those. So it never hears of it, whatever comes below.
  StrCpy $SidegridDeletes $DeleteAppDataCheckboxState
  StrCpy $DeleteAppDataCheckboxState 0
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
  ; Our own program takes away what is ours, and nothing beside it. Of a link in there only the link goes.
  ${If} $SidegridDeletes = 1
  ${AndIf} $UpdateMode <> 1
    DetailPrint "Deleting your screens, widgets, settings and backups"
    nsExec::ExecToLog '"$INSTDIR\sidegrid-server.exe" --forget-data'
    Pop $0
    ${If} $0 != 0
      MessageBox MB_OK|MB_ICONEXCLAMATION "Not everything could be deleted. What is left is in $LOCALAPPDATA\${BUNDLEID}\v2.$\r$\n$\r$\nLeave what is beside that folder: it is InfoPanel Studio's." /SD IDOK
    ${EndIf}
  ${EndIf}
!macroend
