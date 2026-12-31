; The console program puts its folder on the person's PATH and takes it out (BUG-186); the value is edited there and
; not here, where a string is cut at 1024 characters. An update installs over the old files and passes only through
; the first hook; `--add` writes nothing when the folder is there.

!macro NSIS_HOOK_POSTINSTALL
  nsExec::ExecToLog '"$INSTDIR\bin\sounding.exe" path --add'
  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::ExecToLog '"$INSTDIR\bin\sounding.exe" path --remove'
  Pop $0
!macroend
