//! `adaptive-runner-v4` — 4-Module Rust Architecture (`[MOD-01]`–`[MOD-04]`).
//!
//! Zero-Bloat / Zero-Ghost Policy (`[FACT-03]`): every module, struct field, and IPC
//! command maps directly to States `S0`–`S9`.

pub mod authority_guard;
pub mod hid_ioctl;
pub mod motor_rt;
pub mod state_machine;

#[cfg(feature = "tauri-app")]
pub mod app {
    use std::sync::Mutex;

    use serde::Serialize;
    use tauri::menu::{MenuBuilder, MenuItemBuilder};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri::{Manager, State as TauriState, WindowEvent};

    use crate::authority_guard::AuthorityGuard;
    use crate::hid_ioctl::{ArHidDriver, HidDriverTransport};
    use crate::state_machine::{
        AbortReason, ActionSequence, Event, FsmEffect, LockedTarget, State, StateMachine,
    };

    pub struct RuntimeState {
        pub fsm: Mutex<StateMachine>,
        pub guard: Mutex<AuthorityGuard>,
        pub driver: Option<ArHidDriver>,
    }

    #[derive(Serialize)]
    pub struct UiSnapshot {
        pub state: State,
        pub is_armed: bool,
        pub kernel_ready: bool,
        pub masked_steps: Vec<String>,
        pub locked_target: Option<LockedTarget>,
        pub last_error: Option<AbortReason>,
    }

    fn snapshot(rt: &RuntimeState) -> UiSnapshot {
        let fsm = rt.fsm.lock().expect("fsm lock poisoned");
        UiSnapshot {
            state: fsm.state(),
            is_armed: fsm.is_armed(),
            kernel_ready: rt.driver.is_some(),
            masked_steps: fsm
                .sequence()
                .map(ActionSequence::masked_preview)
                .unwrap_or_default(),
            locked_target: fsm.locked_target().cloned(),
            last_error: fsm.last_error(),
        }
    }

    fn sync_effect(rt: &RuntimeState, effect: FsmEffect) {
        if let FsmEffect::SetKernelArmed(armed) = effect {
            if let Some(driver) = &rt.driver {
                let _ = driver.set_armed(armed);
            }
        }
    }

    #[tauri::command]
    pub fn get_snapshot(rt: TauriState<'_, RuntimeState>) -> UiSnapshot {
        snapshot(&rt)
    }

    #[tauri::command]
    pub fn request_ai_map(rt: TauriState<'_, RuntimeState>) -> Result<UiSnapshot, String> {
        let eff = rt
            .fsm
            .lock()
            .unwrap()
            .apply(Event::EvRequestAiMap)
            .map_err(|e| e.to_string())?;
        sync_effect(&rt, eff);
        Ok(snapshot(&rt))
    }

    #[tauri::command]
    pub fn submit_ai_draft(
        rt: TauriState<'_, RuntimeState>,
        draft: ActionSequence,
    ) -> Result<UiSnapshot, String> {
        let eff = rt
            .fsm
            .lock()
            .unwrap()
            .apply(Event::EvAiMapSuccess { draft })
            .map_err(|e| e.to_string())?;
        sync_effect(&rt, eff);
        Ok(snapshot(&rt))
    }

    #[tauri::command]
    pub fn reject_draft(rt: TauriState<'_, RuntimeState>) -> Result<UiSnapshot, String> {
        let eff = rt
            .fsm
            .lock()
            .unwrap()
            .apply(Event::EvRejectDraft)
            .map_err(|e| e.to_string())?;
        sync_effect(&rt, eff);
        Ok(snapshot(&rt))
    }

    #[tauri::command]
    pub fn approve_sequence(rt: TauriState<'_, RuntimeState>) -> Result<UiSnapshot, String> {
        let eff = rt
            .fsm
            .lock()
            .unwrap()
            .apply(Event::EvApproveSequence)
            .map_err(|e| e.to_string())?;
        sync_effect(&rt, eff);
        Ok(snapshot(&rt))
    }

    #[tauri::command]
    pub fn save_sequence(
        rt: TauriState<'_, RuntimeState>,
        all_secrets_exist_in_keyring: bool,
    ) -> Result<UiSnapshot, String> {
        let eff = rt
            .fsm
            .lock()
            .unwrap()
            .apply(Event::EvSaveSequence {
                all_secrets_exist_in_keyring,
            })
            .map_err(|e| e.to_string())?;
        sync_effect(&rt, eff);
        Ok(snapshot(&rt))
    }

    #[tauri::command]
    pub fn confirm_target_checkbox(
        rt: TauriState<'_, RuntimeState>,
        target_hwnd: u64,
        exe_path: String,
    ) -> Result<UiSnapshot, String> {
        let eff = rt
            .fsm
            .lock()
            .unwrap()
            .apply(Event::EvConfirmTargetCheckbox {
                target_hwnd,
                exe_path: exe_path.clone(),
            })
            .map_err(|e| e.to_string())?;
        rt.guard.lock().unwrap().bind_target(LockedTarget {
            hwnd: target_hwnd,
            exe_path,
        });
        sync_effect(&rt, eff);
        Ok(snapshot(&rt))
    }

    #[tauri::command]
    pub fn unlock_reset(rt: TauriState<'_, RuntimeState>) -> Result<UiSnapshot, String> {
        let driver_handle_valid = rt.driver.is_some();
        let eff = rt
            .fsm
            .lock()
            .unwrap()
            .apply(Event::EvUnlockReset {
                driver_handle_valid,
            })
            .map_err(|e| e.to_string())?;
        rt.guard.lock().unwrap().clear_target();
        sync_effect(&rt, eff);
        Ok(snapshot(&rt))
    }

    pub fn run() {
        let driver = ArHidDriver::open().ok();
        let mut fsm = StateMachine::new();
        let _ = fsm.apply(Event::EvBootCheck {
            driver_ready: driver.is_some(),
            failure_reason: if driver.is_some() {
                None
            } else {
                Some(AbortReason::DriverConnectFailed)
            },
        });

        let runtime = RuntimeState {
            fsm: Mutex::new(fsm),
            guard: Mutex::new(AuthorityGuard::new()),
            driver,
        };

        tauri::Builder::default()
            .manage(runtime)
            .setup(|app| {
                let show_item = MenuItemBuilder::with_id("show", "Show Window (Disarm)").build(app)?;
                let quit_item = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
                let menu = MenuBuilder::new(app)
                    .items(&[&show_item, &quit_item])
                    .build()?;

                let _tray = TrayIconBuilder::new()
                    .tooltip("Adaptive Runner v4")
                    .menu(&menu)
                    .on_menu_event(|app_handle, event| match event.id().as_ref() {
                        "show" => {
                            let rt = app_handle.state::<RuntimeState>();
                            let maybe_eff = rt.fsm.lock().unwrap().apply(Event::EvTrayRestore);
                            if let Ok(eff) = maybe_eff {
                                sync_effect(&rt, eff);
                                if let Some(win) = app_handle.get_webview_window("main") {
                                    let _ = win.show();
                                    let _ = win.set_focus();
                                }
                            }
                        }
                        "quit" => {
                            let rt = app_handle.state::<RuntimeState>();
                            if let Some(driver) = &rt.driver {
                                let _ = driver.set_armed(false);
                                driver.cancel_pending_io();
                            }
                            app_handle.exit(0);
                        }
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        }
                        | TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            let app_handle = tray.app_handle();
                            let rt = app_handle.state::<RuntimeState>();
                            let maybe_eff = rt.fsm.lock().unwrap().apply(Event::EvTrayRestore);
                            if let Ok(eff) = maybe_eff {
                                sync_effect(&rt, eff);
                                if let Some(win) = app_handle.get_webview_window("main") {
                                    let _ = win.show();
                                    let _ = win.set_focus();
                                }
                            }
                        }
                    })
                    .build(app)?;
                Ok(())
            })
            .on_window_event(|window, event| {
                // [STEP-06] Rust-only CloseRequested interception (never duplicated in JS).
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let rt = window.state::<RuntimeState>();
                    let maybe_eff = rt.fsm.lock().unwrap().apply(Event::EvMinimizeToTray);
                    if let Ok(eff) = maybe_eff {
                        api.prevent_close();
                        let _ = window.hide();
                        sync_effect(&rt, eff);
                    }
                }
            })
            .invoke_handler(tauri::generate_handler![
                get_snapshot,
                request_ai_map,
                submit_ai_draft,
                reject_draft,
                approve_sequence,
                save_sequence,
                confirm_target_checkbox,
                unlock_reset,
            ])
            .run(tauri::generate_context!())
            .expect("error while running adaptive-runner-v4");
    }
}
