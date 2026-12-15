Unicode true
RequestExecutionLevel user
Name "Radar de Batería 1.0.0 portátil"
Icon "${RADAR_ICON}"
OutFile "${RADAR_OUTPUT}"
InstallDir "$LOCALAPPDATA\Radar de Batería Portable"
Page directory
Page instfiles

Section
  SetOutPath "$INSTDIR"
  File /r "${RADAR_STAGE}\*.*"
SectionEnd
