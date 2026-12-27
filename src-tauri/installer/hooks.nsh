; /UPDATE is passed by Radar, including 1.2.3. A silent first installation
; may not have recorded an installer language. In that case NSIS already
; selected a supported language from Windows. Never edit Radar's settings.
!macro RADAR_INSTALLER_LANGUAGE
  Push $0
  ReadRegStr $0 HKCU "${MANUPRODUCTKEY}" ""
  ${If} $UpdateMode = 1
  ${OrIf} ${FileExists} "$0\${MAINBINARYNAME}.exe"
    ReadRegStr $0 HKCU "${MANUPRODUCTKEY}" "Installer Language"
    ${If} $0 == ${LANG_SPANISH}
    ${OrIf} $0 == ${LANG_ENGLISH}
      StrCpy $LANGUAGE $0
    ${EndIf}
  ${Else}
    !insertmacro MUI_LANGDLL_DISPLAY
  ${EndIf}
  Pop $0
  ClearErrors
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Volt"
  ${EndIf}
!macroend
