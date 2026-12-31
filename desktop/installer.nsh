; The programs hold much of the same, further apart than the 8 MB the packer looks back over by default. With 96 the installer is a
; quarter smaller. Setup needs as much memory while it unpacks. makensis warns that this comes too late and is ignored, but it isn't:
; the packer is only started at the end.
SetCompressorDictSize 96

; The app and its server start each other again, so ending one of them is not enough before their files are replaced or removed.
; Without a server beside it, it is a version from before there was one, and knows nothing of this. Neither does InfoPanel Studio 1.4, which
; has the same name and place: it would open. That one is closed by the installer's own part.
; What --quit ends with when the app runs as administrator and the installer doesn't: it can't be asked to quit then.
!define SIDEGRID_OUT_OF_REACH 5
!define SIDEGRID_IS_ADMIN "${PRODUCTNAME} is running as administrator, so Setup can't close it. Right-click its icon in the system tray, choose Quit, then choose Retry."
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
!define INFOPANEL_STUDIO_GOES "Sidegrid replaces InfoPanel Studio 1.4, also called Sidegrid. Your existing files stay on this PC. To go back later, uninstall Sidegrid and reinstall InfoPanel Studio 1.4.$\r$\n$\r$\nYou can skip uninstalling the old app. If you uninstall it first, leave Delete the application data unchecked. Selecting it permanently deletes your previous work."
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

!define SIDEGRID_LINES_STAY "Some ${PRODUCTNAME} entries remain in Claude Code or Codex settings.$\r$\n$\r$\nClose both apps. If InfoPanel Studio is installed, disable its coding agents. Choose Retry.$\r$\n$\r$\nCancel continues uninstalling without removing the entries. Remove lines containing sidegrid-hook from .claude\settings.json and .codex\hooks.json in your user folder."

; The box for the data is below this text, and only says "Delete the application data".
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Uninstall Sidegrid? Screens, widgets, settings and backups stay on this PC unless you select Delete the application data. That option permanently deletes them. InfoPanel Studio files stay on this PC."

; A program that is in use is waited for, or everything stays as it was: half of a version is worse than the old one.
AllowSkipFiles off

; An update that was cut off goes on at the next start, or when the user signs in. Not once somebody has installed or taken away one by
; hand: it would come back, or in the place of the newer one.
!define SIDEGRID_UPDATES "$LOCALAPPDATA\${BUNDLEID}\v2\cache\updates"
!macro SIDEGRID_NO_UPDATE
  ${If} $UpdateMode <> 1
    Delete "${SIDEGRID_UPDATES}\update.json"
    Delete "${SIDEGRID_UPDATES}\update.by-hand.json"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\RunOnce" "${PRODUCTNAME}"
  ${EndIf}
!macroend

; The note of the update that is still open while this one is at work. The file is open for as long, so nobody goes on with it. When this
; one is closed halfway, it is there for the next start (desktop/src/install.rs).
Var SidegridAside

!macro NSIS_HOOK_PREINSTALL
  ; Before the app is closed: what it does last could go on with it.
  StrCpy $SidegridAside ""
  ${If} $UpdateMode <> 1
  ${AndIf} ${FileExists} "${SIDEGRID_UPDATES}\update.json"
    Delete "${SIDEGRID_UPDATES}\update.by-hand.json"
    Rename "${SIDEGRID_UPDATES}\update.json" "${SIDEGRID_UPDATES}\update.by-hand.json"
    ClearErrors
    FileOpen $SidegridAside "${SIDEGRID_UPDATES}\update.by-hand.json" a
    ${If} ${Errors}
      StrCpy $SidegridAside ""
    ${EndIf}
  ${EndIf}
  !insertmacro SIDEGRID_QUIT
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $SidegridAside != ""
    FileClose $SidegridAside
  ${EndIf}
  !insertmacro SIDEGRID_NO_UPDATE
!macroend

; A driver isn't Sidegrid's: it stays, and only the app can take it back. So the user hears it while the app is still there.
!define SIDEGRID_DISPLAYS "$LOCALAPPDATA\${BUNDLEID}\v2\state\displays.json"
; There as long as a touchscreen has the driver, also one that no display has any more (displays/known.rs).
!define SIDEGRID_DRIVERS "$LOCALAPPDATA\${BUNDLEID}\v2\cache\touch-drivers.json"
!define SIDEGRID_DRIVER_STAYS "A touchscreen that was set up in Sidegrid keeps its WinUSB driver after uninstalling, so Windows won't receive its touches.$\r$\n$\r$\nTo use it in Windows, choose Cancel. In Sidegrid, open Settings › Touch and select Restore Windows driver. Then uninstall Sidegrid.$\r$\n$\r$\nOK uninstalls Sidegrid now."
!macro SIDEGRID_TOUCH
  ${If} $UpdateMode <> 1
    StrCpy $0 1
    ${If} ${FileExists} "${SIDEGRID_DRIVERS}"
      StrCpy $0 0
    ${ElseIf} ${FileExists} "${SIDEGRID_DISPLAYS}"
      nsExec::Exec '"$SYSDIR\findstr.exe" /m /c:"\"panel\":" "${SIDEGRID_DISPLAYS}"'
      Pop $0
    ${EndIf}
    ${If} $0 == 0
      MessageBox MB_OKCANCEL|MB_ICONINFORMATION "${SIDEGRID_DRIVER_STAYS}" /SD IDOK IDOK +2
      Quit
    ${EndIf}
  ${EndIf}
!macroend

; Whether the user ticked that box.
Var SidegridDeletes

!macro NSIS_HOOK_PREUNINSTALL
  ; What the installer's own part does with the box is to empty the whole folder of this name, here and in the roaming one, and all that
  ; InfoPanel Studio 1.4 has is in those. So it never hears of it, whatever comes below.
  StrCpy $SidegridDeletes $DeleteAppDataCheckboxState
  StrCpy $DeleteAppDataCheckboxState 0
  !insertmacro SIDEGRID_TOUCH
  !insertmacro SIDEGRID_QUIT
  !insertmacro SIDEGRID_NO_UPDATE
  ; What Sidegrid wrote into the settings of the coding agents goes with it. An update keeps it: the program they start is only replaced.
  ; When a line stays, it starts a program that is gone, and what the user had in its place isn't shown. So they hear it before that.
  ${If} $UpdateMode <> 1
  ${AndIf} ${FileExists} "$INSTDIR\sidegrid-server.exe"
    ${Do}
      DetailPrint "Removing Sidegrid entries from coding agent settings"
      nsExec::ExecToLog '"$INSTDIR\sidegrid-server.exe" --forget-agents'
      Pop $0
      ${If} $0 == 0
        ${ExitDo}
      ${EndIf}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${SIDEGRID_LINES_STAY}" /SD IDCANCEL IDRETRY +2
      ${ExitDo}
    ${Loop}
    DetailPrint "Removing Windows data for package scripts"
    nsExec::ExecToLog '"$INSTDIR\sidegrid-server.exe" --forget-scripts'
    Pop $0
    DetailPrint "Removing the sidegrid command from PATH"
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --forget-terminal'
  ${EndIf}
  ; Our own program takes away what is ours, and nothing beside it. Of a link in there only the link goes.
  ${If} $SidegridDeletes = 1
  ${AndIf} $UpdateMode <> 1
    DetailPrint "Deleting your screens, widgets, settings and backups"
    nsExec::ExecToLog '"$INSTDIR\sidegrid-server.exe" --forget-data'
    Pop $0
    ${If} $0 != 0
      MessageBox MB_OK|MB_ICONEXCLAMATION "Some files remain in $LOCALAPPDATA\${BUNDLEID}\v2.$\r$\n$\r$\nCheck this folder. The surrounding files belong to InfoPanel Studio. Leave them in place." /SD IDOK
    ${EndIf}
  ${EndIf}
!macroend
