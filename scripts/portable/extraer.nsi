Unicode true
RequestExecutionLevel user
Name "Radar de Batería ${RADAR_VERSION} portátil"
Icon "${RADAR_ICON}"
OutFile "${RADAR_OUTPUT}"
InstallDir "$LOCALAPPDATA\Radar de Batería Portable"
Page directory
Page instfiles

Section
  SetOutPath "$INSTDIR"
  File /r "${RADAR_STAGE}\*.*"
SectionEnd
