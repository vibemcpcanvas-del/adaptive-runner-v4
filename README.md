# `adaptive-runner-v4`

Clean-start Rust (Tauri v2) desktop application and Windows KMDF Upper Filter Driver (`driver/ar_hid_filter.sys`) implementing the deterministic `S0`–`S9` state machine contract.

## Architecture

- **`src-tauri/src/state_machine.rs` (`[MOD-01]`):** Pure `S0`–`S9` FSM, `Zeroizing<String>` volatile secret lifecycle, and `proptest` invariants (`[INV-01]`–`[INV-05]`).
- **`src-tauri/src/authority_guard.rs` (`[MOD-02]`):** Target `HWND` lock, continuous foreground verification, and atomic emergency abort signaling.
- **`src-tauri/src/motor_rt.rs` (`[MOD-03]`):** Real-time Fitts's Law / Minimum-Jerk solver, bounded chaotic drift, 15% safe-zone clamping, `QPC` closed-loop latency compensation, and best-effort IME pre-check (`SendMessageTimeoutW`).
- **`src-tauri/src/hid_ioctl.rs` (`[MOD-04]`):** `FILE_FLAG_OVERLAPPED` client for `\\.\ArHidFilter` (`IOCTL_AR_SET_ARMED`, `IOCTL_AR_INJECT_KEYBOARD`, `IOCTL_AR_INJECT_MOUSE`, `IOCTL_AR_WAIT_TRIGGER`). Zero `SendInput` fallback.
- **`driver/` (`[IOCTL-01]`–`[IOCTL-04]`):** Windows KMDF Upper Filter Driver (`ar_hid_filter.c`, `ar_filter_ioctl.h`, `ar_hid_filter.inf`) with `kbfiltr` callback swap and `SDDL_DEVOBJ_SYS_ALL_ADM_ALL` control device.
- **`src-tauri/src/bin/ar_filter_installer.rs`:** One-shot driver lifecycle helper (`setup` / `teardown`): `pnputil` driver-store staging plus non-destructive `UpperFilters` registration with backup and Code 19 guards.
- **`src-tauri/windows/installer-hooks.nsh` + `scripts/stage-installer-package.ps1`:** NSIS installer hooks and payload staging that turn release builds into a single GPU-driver-style `*-setup.exe`.
- **`fuzz/`:** `ClusterFuzzLite` + `cargo-fuzz` target mirroring `[INV-01]`–`[INV-05]`.

## Desktop UX

The consumer UI follows one guided flow: **Create → Review → Target → Run**. Internal `S0`–`S9` states remain available under **Diagnostics**, but are not required to operate the app. Saved automations, credential recovery, target focus protection, and the emergency stop are explained at the point where they are needed. The final **Minimize & arm** action performs the same guarded tray transition as closing a target-locked window, without requiring users to know that implementation detail.

## Installer (one-click setup, like a GPU driver)

Releases ship a single signed setup executable — `Adaptive-Runner-v4-<version>-x64-setup.exe` — so users install everything with one wizard instead of hand-assembling app, driver, and registry steps:

1. **App:** installs *Adaptive Runner v4* to `Program Files`, with a Start Menu shortcut and a registered **Settings → Apps** uninstaller.
2. **Driver:** stages and installs the Microsoft-signed `ArHidFilter` KMDF package (`pnputil /add-driver ... /install`) from the payload embedded in the setup executable — the same `.sys` / `.inf` / `.cat` triple that went through EV + Microsoft Hardware Dev Center attestation.
3. **Registration:** inserts `ArHidFilter` immediately **before** `kbdclass` / `mouclass` in the keyboard/mouse `UpperFilters` arrays, preserving third-party filters, backing up the original values, and aborting on any Code 19 precondition.
4. **Restart:** offers the single required reboot (PS/2 stacks cannot restart at runtime).

Uninstalling from **Settings → Apps** first removes the `ArHidFilter` filter entries and deletes the driver package from the driver store, then removes the app files — no orphaned keyboard/mouse filters are left behind.

Unattended / MDM deployment (no UI, no forced reboot):

```
Adaptive-Runner-v4-4.4.3-x64-setup.exe /S
```

The manual recovery CLI remains available for diagnostics (`ar-filter-installer.exe status | install | uninstall | restore | setup | teardown`).

### Building the installer locally

On Windows, after building the app, the helper, and the KMDF driver (see **Verification** below):

```powershell
./scripts/stage-installer-package.ps1      # stages sys/inf/cat + helper into src-tauri/driver-package/
cargo install tauri-cli --locked
Push-Location src-tauri
cargo tauri build --bundles nsis
Pop-Location
# -> src-tauri/target/release/bundle/nsis/Adaptive Runner v4_<version>_x64-setup.exe
```

The bundler embeds exactly the payload staged in `src-tauri/driver-package/` (mapped by `bundle.resources` in `src-tauri/tauri.conf.json`), and `cargo tauri build` fails if staging was skipped — an incomplete installer can never be produced. Release CI additionally stages with `-RequireSigned` (refuses an unsigned kernel driver) and EV-signs the final `*-setup.exe` (see `.github/workflows/release.yml`).

## Auto-hunt (Behavior Tree)

자동 사냥 시작 경로는 Create 뷰 상단의 **Auto-hunt 헌트 카드**입니다: `Turn hunt on`을 누르면 내장 Maple Hunter Live 동작이 승인되고(S1→S5), Target 단계에서 게임 창을 잠근 뒤(S6) 다시 켜면 준비 게이트를 통과해 사냥 루프가 시작되며, 이후 Run 뷰에서 **Minimize & arm**을 누르고 게임 창을 클릭한 뒤 물리 Caps Lock을 눌러 실행합니다(S7→S8, 재누름 일시정지/재개, Esc 정지·S6 무장 해제 복귀). 프로파일/트리 경로 입력 같은 고급 설정은 모든 화면 footer의 **Auto-hunt (Advanced)** 패널에서만 다룹니다. 자세한 흐름·번들 데이터 레이아웃·안전 불변조건은 [`docs/BT-AUTOHUNT.md`](docs/BT-AUTOHUNT.md)를 참고하세요.

## Verification

Run the pure Rust FSM, motor, authority guard, IOCTL, and installer-helper unit + `proptest` suite on Linux or Windows:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --bin ar-filter-installer
```

Build the Windows KMDF driver with WDK (`MSBuild` / Visual Studio WDK environment) from `driver/ar_hid_filter.c` and `driver/ar_hid_filter.inf`, and build the Tauri v2 desktop app plus the `ar-filter-installer` helper on Windows with:

```bash
cargo build --manifest-path src-tauri/Cargo.toml --release
cargo build --manifest-path src-tauri/Cargo.toml --release --bin ar-filter-installer
```

Then package the one-click setup executable as described in **Installer (one-click setup, like a GPU driver)** above.
