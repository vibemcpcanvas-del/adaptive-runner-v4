; Adaptive Runner v4 — Tauri NSIS installer hooks (GPU-driver-style one-shot setup).
;
; The wizard installs the desktop app, and these hooks make it also install and
; register the KMDF upper-filter driver exactly like a graphics driver package
; would do with its own kernel component:
;
;   POSTINSTALL    -> `ar-filter-installer.exe setup <inf>`:
;                     pnputil /add-driver <inf> /install  (stage + AddService)
;                     non-destructive UpperFilters registration of `ArHidFilter`
;                     immediately BEFORE `kbdclass` / `mouclass`, with backup and
;                     Code 19 anchor guards (see src/bin/ar_filter_installer.rs),
;                     then the single required reboot prompt.
;   PREUNINSTALL   -> `ar-filter-installer.exe teardown`:
;                     remove the `ArHidFilter` UpperFilters entries and delete the
;                     driver package BEFORE the uninstaller deletes `$INSTDIR`.
;
; Contract: the Tauri NSIS template (bundle.windows.nsis.installerHooks) inserts
; the macros `NSIS_HOOK_PREINSTALL`, `NSIS_HOOK_POSTINSTALL`,
; `NSIS_HOOK_PREUNINSTALL` and `NSIS_HOOK_POSTUNINSTALL`.
;
; Style note: every branch below uses relative jumps (+N) instead of labels so the
; file stays collision-free no matter how the template instantiates the macros.
; `ExecWait` is used for its documented exit-code semantics (`$0`), and the helper
; is invoked with `--quiet` so the wizard stays the only UI the user sees.

!macro NSIS_HOOK_PREINSTALL
  ; Stop a running instance so upgrade installs cannot fail on locked binaries.
  nsExec::ExecToLog "taskkill /IM adaptive-runner-v4.exe /F /T"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Tester mode: trust the bundled ephemeral CI certificate first, otherwise
  ; pnputil rejects the self-signed driver catalog. No-ops when the shipped
  ; ci-ev.cer is an empty placeholder (real EV-signed releases).
  nsExec::ExecToLog 'certutil -addstore -f Root "$INSTDIR\driver\ci-ev.cer"'
  nsExec::ExecToLog 'certutil -addstore -f TrustedPublisher "$INSTDIR\driver\ci-ev.cer"'
  ; Always elevate the desktop app (the driver device is admin-only by SDDL).
  nsExec::ExecToLog 'reg add "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" /v "$INSTDIR\adaptive-runner-v4.exe" /t REG_SZ /d RUNASADMIN /f'
  ; One-shot driver + UpperFilters setup. `$0` receives the helper exit code;
  ; the error flag is set when the helper could not be launched at all.
  ClearErrors
  ExecWait '"$INSTDIR\driver\ar-filter-installer.exe" setup "$INSTDIR\driver\ar_hid_filter.inf" --backup "$INSTDIR\driver\ar_upperfilters_backup.json" --quiet' $0
  IfErrors +2
  StrCmp $0 "0" +2
  MessageBox MB_ICONEXCLAMATION "Adaptive Runner v4 is installed, but driver registration failed (result: $0).$\r$\n$\r$\nYou can retry from an elevated command prompt:$\r$\n$\r$\n  ar-filter-installer.exe setup ar_hid_filter.inf"
  ; PS/2 keyboard/mouse stacks cannot be restarted at runtime, so offer the one
  ; required restart now. `/SD IDNO` keeps unattended (/S) deployments from
  ; rebooting without asking.
  MessageBox MB_YESNO "Adaptive Runner v4 is installed.$\r$\n$\r$\nA restart is required before the keyboard and mouse filter stack takes effect. Restart now?" /SD IDNO IDNO +2
  Reboot
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Stop a running instance so uninstall cannot fail on locked binaries.
  nsExec::ExecToLog "taskkill /IM adaptive-runner-v4.exe /F /T"
  ; Remove only our own UpperFilters entries (third-party filters are preserved)
  ; and delete the staged driver package while the helper payload still exists.
  ClearErrors
  ExecWait '"$INSTDIR\driver\ar-filter-installer.exe" teardown --backup "$INSTDIR\driver\ar_upperfilters_backup.json" --quiet' $0
  IfErrors +2
  StrCmp $0 "0" +2
  MessageBox MB_ICONEXCLAMATION "Adaptive Runner v4 could not fully remove the HID filter driver (result: $0).$\r$\n$\r$\nIf keyboard or mouse input misbehaves, run from an elevated command prompt:$\r$\n$\r$\n  ar-filter-installer.exe teardown"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Everything the uninstaller must clean up (UpperFilters entries and the driver
  ; package) is handled in NSIS_HOOK_PREUNINSTALL before `$INSTDIR` is deleted.
  ; The helper rewrites its backup JSON during teardown after NSIS has already
  ; enumerated files, so remove that runtime artifact and the empty dirs here.
  nsExec::ExecToLog 'reg delete "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" /v "$INSTDIR\adaptive-runner-v4.exe" /f'
  Delete "$INSTDIR\driver\ar_upperfilters_backup.json"
  RMDir "$INSTDIR\driver"
  RMDir "$INSTDIR"
!macroend
