; Extra steps of the Windows installer.

!include LogicLib.nsh
!include WinVer.nsh

!macro NSIS_HOOK_PREINSTALL
  ; A worker that is still running would lock its file and leave a half-updated program.
  nsExec::Exec 'taskkill /F /IM zse-worker.exe'
  Pop $0
  ${IfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "ZSE Avatar wymaga systemu Windows 10 lub nowszego." /SD IDOK
    Abort
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /IM zse-worker.exe'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Not during an update: it runs the old uninstaller too. Silent uninstall keeps the data.
  ${If} $UpdateMode <> 1
    ${IfNot} ${Silent}
      MessageBox MB_YESNO|MB_ICONQUESTION "Usunąć także pobrane modele (kilka GB), ustawienia i własne dokumenty?" /SD IDNO IDNO keep
        RMDir /r "$LOCALAPPDATA\ZSE Avatar Data"
        RMDir /r "$APPDATA\ZSE Avatar"
      keep:
    ${EndIf}
  ${EndIf}
!macroend
