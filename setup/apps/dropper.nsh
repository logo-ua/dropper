; DROPPER, files between the computer and the phone. In versions 2.0 and 2.1 it was called FLIQ
!define NAME "DROPPER"
!define NAME_BEFORE "FLIQ"
!define EXE "dropper.exe"
!define FOLDER "$PROGRAMFILES64\DROPPER"
!define KEY "DROPPER"
!define ID "app.kraplia"
!define DATA "app.kraplia"
!define POLITE "2.1.0"
!define EVERYBODY
!define WEBVIEW
!define DESKTOP
!include "former.nsh"
!macro FORMERS DO
  !insertmacro ${DO} "FLIQ" "fliq.exe" "FLIQ"
  !insertmacro ${DO} "Крапля" "kraplia.exe" "Kraplia"
!macroend

; DROPPER is a small server: the phone comes to it, and Windows turns such guests away unless a rule lets them in. This one covers
; this program alone and only devices of the local network. The program can put the rule back by itself.
!macro DROPPER_RULE WHAT
  ; the installer is a 32-bit program; Sysnative leads it to the real netsh
  StrCpy $1 "$WINDIR\Sysnative\netsh.exe"
  ${IfNot} ${FileExists} "$1"
    StrCpy $1 "$SYSDIR\netsh.exe"
  ${EndIf}
  nsExec::Exec '"$1" advfirewall firewall ${WHAT} dir=in program="$INSTDIR\${EXE}"'
  Pop $0
!macroend

!macro BEFORE
  !insertmacro FORMERS LEAVE_FORMER
!macroend

!macro AFTER
  !insertmacro START_LIKE_FORMER
  !insertmacro DROPPER_RULE 'delete rule name=all'
  !insertmacro DROPPER_RULE 'add rule name="DROPPER" action=allow enable=yes profile=any remoteip=localsubnet'
  ; right click on a file > Send to
  SetShellVarContext current
  gc::link "$SENDTO\${NAME}.lnk" "$INSTDIR\${EXE}" "" "${ID}"
  SetShellVarContext all
!macroend

!macro REMOVE
  !insertmacro FORGET_START "DROPPER"
  !insertmacro DROPPER_RULE 'delete rule name=all'
  SetShellVarContext current
  Delete "$SENDTO\${NAME}.lnk"
  SetShellVarContext all
!macroend
!macro FORGET
!macroend
