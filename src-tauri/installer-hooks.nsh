!include "x64.nsh"
!define PROMPT_CLI_SOURCE "${__FILEDIR__}\..\target\release\prompt-cli.exe"

!macro NSIS_HOOK_PREINSTALL
  ${DisableX64FSRedirection}
  IfFileExists "$SYSDIR\prompt-cli.exe" 0 cli_available
  IfFileExists "$INSTDIR\prompt-cli.exe" 0 prompt_preinstall_conflict
  nsExec::ExecToStack '"$SYSDIR\fc.exe" /b "$SYSDIR\prompt-cli.exe" "$INSTDIR\prompt-cli.exe"'
  Pop $0
  Pop $1
  StrCmp $0 0 cli_available
prompt_preinstall_conflict:
  MessageBox MB_OK|MB_ICONSTOP "System32\prompt-cli.exe already exists and was not installed by this installation."
  ${EnableX64FSRedirection}
  Abort
  cli_available:
  ${EnableX64FSRedirection}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File /oname=prompt-cli.exe "${PROMPT_CLI_SOURCE}"
  ${DisableX64FSRedirection}
  IfFileExists "$SYSDIR\prompt-cli.exe" 0 prompt_install_cli
  IfFileExists "$INSTDIR\prompt-cli.exe" 0 prompt_cli_collision
  ExecWait '"$SYSDIR\cmd.exe" /C fc /B "$SYSDIR\prompt-cli.exe" "$INSTDIR\prompt-cli.exe" >NUL' $0
  StrCmp $0 0 prompt_install_cli prompt_cli_collision
prompt_install_cli:
  ClearErrors
  CopyFiles /SILENT "$PLUGINSDIR\prompt-cli.exe" "$INSTDIR\prompt-cli.exe"
  IfErrors prompt_cli_failed
  CopyFiles /SILENT "$PLUGINSDIR\prompt-cli.exe" "$SYSDIR\prompt-cli.exe"
  IfErrors prompt_cli_failed
  Goto prompt_cli_done
prompt_cli_collision:
  ${EnableX64FSRedirection}
  MessageBox MB_OK|MB_ICONSTOP "Existing System32 prompt-cli.exe changed during installation."
  Abort
prompt_cli_failed:
  ${EnableX64FSRedirection}
  MessageBox MB_OK|MB_ICONSTOP "Unable to install prompt-cli.exe to System32."
  Abort
prompt_cli_done:
  ${EnableX64FSRedirection}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${DisableX64FSRedirection}
  IfFileExists "$INSTDIR\prompt-cli.exe" 0 prompt_uninstall_done
  IfFileExists "$SYSDIR\prompt-cli.exe" 0 prompt_uninstall_local
  ExecWait '"$SYSDIR\cmd.exe" /C fc /B "$SYSDIR\prompt-cli.exe" "$INSTDIR\prompt-cli.exe" >NUL' $0
  StrCmp $0 0 0 prompt_uninstall_local
  Delete "$SYSDIR\prompt-cli.exe"
prompt_uninstall_local:
  Delete "$INSTDIR\prompt-cli.exe"
prompt_uninstall_done:
  ${EnableX64FSRedirection}
!macroend
