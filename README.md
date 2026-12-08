# `adaptive-runner-v4`

Clean-start Rust (Tauri v2) desktop application and Windows KMDF Upper Filter Driver (`driver/ar_hid_filter.sys`) implementing the deterministic `S0`–`S9` state machine contract.

## Architecture

- **`src-tauri/src/state_machine.rs` (`[MOD-01]`):** Pure `S0`–`S9` FSM, `Zeroizing<String>` volatile secret lifecycle, and `proptest` invariants (`[INV-01]`–`[INV-05]`).
- **`src-tauri/src/authority_guard.rs` (`[MOD-02]`):** Target `HWND` lock, continuous foreground verification, and atomic emergency abort signaling.
- **`src-tauri/src/motor_rt.rs` (`[MOD-03]`):** Real-time Fitts's Law / Minimum-Jerk solver, bounded chaotic drift, 15% safe-zone clamping, `QPC` closed-loop latency compensation, and best-effort IME pre-check (`SendMessageTimeoutW`).
- **`src-tauri/src/hid_ioctl.rs` (`[MOD-04]`):** `FILE_FLAG_OVERLAPPED` client for `\\.\ArHidFilter` (`IOCTL_AR_SET_ARMED`, `IOCTL_AR_INJECT_KEYBOARD`, `IOCTL_AR_INJECT_MOUSE`, `IOCTL_AR_WAIT_TRIGGER`). Zero `SendInput` fallback.
- **`driver/` (`[IOCTL-01]`–`[IOCTL-04]`):** Windows KMDF Upper Filter Driver (`ar_hid_filter.c`, `ar_filter_ioctl.h`, `ar_hid_filter.inf`) with `kbfiltr` callback swap and `SDDL_DEVOBJ_SYS_ALL_ADM_ALL` control device.
- **`fuzz/`:** `ClusterFuzzLite` + `cargo-fuzz` target mirroring `[INV-01]`–`[INV-05]`.

## Desktop UX

The consumer UI follows one guided flow: **Create → Review → Target → Run**. Internal `S0`–`S9` states remain available under **Diagnostics**, but are not required to operate the app. Saved automations, credential recovery, target focus protection, and the emergency stop are explained at the point where they are needed. The final **Minimize & arm** action performs the same guarded tray transition as closing a target-locked window, without requiring users to know that implementation detail.

## Verification

Run the pure Rust FSM, motor, authority guard, and IOCTL unit + `proptest` suite on Linux or Windows:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib
```

Build the Windows KMDF driver with WDK (`MSBuild` / Visual Studio WDK environment) from `driver/ar_hid_filter.c` and `driver/ar_hid_filter.inf`, and build the Tauri v2 desktop app on Windows with:

```bash
cargo build --manifest-path src-tauri/Cargo.toml --release
```
