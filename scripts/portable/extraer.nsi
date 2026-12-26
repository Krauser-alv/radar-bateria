Unicode true
RequestExecutionLevel user
Name "Radar de Batería ${RADAR_VERSION} portátil"
Icon "${RADAR_ICON}"
OutFile "${RADAR_OUTPUT}"
InstallDir "$LOCALAPPDATA\Radar de Batería Portable"
Page directory
Page instfiles

Function .onInit
  ReadEnvStr $0 "RADAR_PORTABLE_UPDATE"
  StrCmp $0 "" done
  IfSilent 0 done
  IfFileExists "$0\app\volt.exe" 0 invalid
  IfFileExists "$0\Radar de Batería.exe" 0 invalid
  StrCpy $INSTDIR "$0"
  StrCpy $1 80
  wait_exit:
    ClearErrors
    FileOpen $2 "$INSTDIR\app\volt.exe" a
    IfErrors busy
    FileClose $2
    Goto done
  busy:
    Sleep 250
    IntOp $1 $1 - 1
    IntCmp $1 0 invalid invalid wait_exit
  invalid:
    Abort
  done:
FunctionEnd

Section
  SetOutPath "$INSTDIR"
  File /r "${RADAR_STAGE}\*.*"
  IfSilent 0 done
  ReadEnvStr $0 "RADAR_PORTABLE_UPDATE"
  StrCmp $0 "" done
  Exec '"$INSTDIR\Radar de Batería.exe"'
  done:
SectionEnd
