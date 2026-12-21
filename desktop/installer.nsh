; The app and its server start each other again, so ending one of them is not enough before their files are replaced or removed.
; Without a server beside it, it is a version from before there was one, and knows nothing of this.
!macro SIDEGRID_QUIT
  ${If} ${FileExists} "$INSTDIR\sidegrid-server.exe"
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    DetailPrint "Closing ${PRODUCTNAME}"
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --quit'
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro SIDEGRID_QUIT
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro SIDEGRID_QUIT
!macroend
