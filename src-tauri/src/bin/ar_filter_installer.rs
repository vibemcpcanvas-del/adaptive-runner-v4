//! Non-destructive `UpperFilters` installer / uninstaller / restorer for `adaptive-runner-v4`.
//!
//! Design contract:
//! - Uses Win32 SetupAPI (`SetupDiGetClassRegistryPropertyW` / `SetupDiSetClassRegistryPropertyW`,
//!   `SPCRP_UPPERFILTERS = 0x00000011`) on Windows to manipulate `REG_MULTI_SZ` safely.
//! - Keyboard class `{4D36E96B-E325-11CE-BFC1-08002BE10318}`: inserts `ArHidFilter` immediately
//!   BEFORE `kbdclass`.
//! - Mouse class `{4D36E96F-E325-11CE-BFC1-08002BE10318}`: inserts `ArHidFilter` immediately
//!   BEFORE `mouclass`.
//! - Preserves all existing third-party filters (e.g., banking/security/accessibility filters).
//! - Backs up original `REG_MULTI_SZ` arrays to JSON before any write and supports `restore`.
//! - Hard Code 19 guard: aborts immediately before writing if `kbdclass` (or `mouclass`) is
//!   absent from the final array.
//! - Prints an explicit reboot notice after `install`, `uninstall`, or `restore` because PS/2
//!   stacks cannot be stopped/restarted at runtime.
//!
//! One-shot driver lifecycle (what the shipped NSIS setup wizard runs):
//! - `setup <ar_hid_filter.inf>`: validates the signed payload (`ar_hid_filter.sys`/`.inf`/`.cat`
//!   next to the INF), stages + installs the package via `pnputil /add-driver <inf> /install`,
//!   records the published `oemNN.inf` name in the backup JSON, then performs the non-destructive
//!   `UpperFilters` registration.
//! - `teardown`: removes only the `ArHidFilter` `UpperFilters` entries (third-party filters are
//!   preserved) and deletes the published driver package from the driver store. Used by the
//!   NSIS uninstaller hook so removal leaves no orphaned keyboard/mouse filter behind.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const FILTER_SERVICE_NAME: &str = "ArHidFilter";
pub const KBD_CLASS_DRIVER: &str = "kbdclass";
pub const MOU_CLASS_DRIVER: &str = "mouclass";
pub const DEFAULT_BACKUP_FILE: &str = "ar_upperfilters_backup.json";

/// Files that make up the signed driver payload shipped inside the installer
/// (`src-tauri/driver-package/` at bundle time, `$INSTDIR\driver` at runtime).
pub const DRIVER_PAYLOAD_FILES: [&str; 3] = [
    "ar_hid_filter.sys",
    "ar_hid_filter.inf",
    "ar_hid_filter.cat",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceClass {
    Keyboard,
    Mouse,
}

impl DeviceClass {
    pub const fn anchor_driver(self) -> &'static str {
        match self {
            DeviceClass::Keyboard => KBD_CLASS_DRIVER,
            DeviceClass::Mouse => MOU_CLASS_DRIVER,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            DeviceClass::Keyboard => "Keyboard ({4D36E96B-E325-11CE-BFC1-08002BE10318})",
            DeviceClass::Mouse => "Mouse ({4D36E96F-E325-11CE-BFC1-08002BE10318})",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpperFiltersBackup {
    pub keyboard_upper_filters: Vec<String>,
    pub mouse_upper_filters: Vec<String>,
    /// Published `oemNN.inf` name of the staged driver package (`pnputil` output),
    /// recorded by `setup` so `teardown` can remove the package again. `None` for
    /// backups created by the registry-only `install` command or older versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_inf: Option<String>,
}

#[derive(Debug, Error)]
pub enum InstallerError {
    #[error("safety abort (Code 19 protection): required class driver '{anchor}' missing from final {class_name} UpperFilters")]
    MissingAnchorDriver {
        anchor: &'static str,
        class_name: &'static str,
    },
    #[error("I/O error on backup file '{path}': {source}")]
    BackupIo {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid backup JSON: {0}")]
    BackupJson(#[from] serde_json::Error),
    #[error("pre-flight abort (Code 19 protection): service 'HKLM\\SYSTEM\\CurrentControlSet\\Services\\{service}' is not registered; install driver INF first")]
    ServiceNotRegistered { service: &'static str },
    #[error("Windows SetupAPI error ({op}): {detail}")]
    SetupApi { op: &'static str, detail: String },
    #[error("driver package operation failed: {0}")]
    DriverTool(String),
    #[error("incomplete driver payload in '{dir}': missing {missing}")]
    MissingDriverPayload { dir: String, missing: String },
    #[error("{0}")]
    Usage(String),
    #[error("SetupAPI registry operations require Windows (run as Administrator)")]
    UnsupportedPlatform,
}

/// Validates that the anchor class driver (`kbdclass` / `mouclass`) exists in `filters`
/// before any registry write (Code 19 protection).
pub fn guard_anchor_present(class: DeviceClass, filters: &[String]) -> Result<(), InstallerError> {
    let anchor = class.anchor_driver();
    let has_anchor = filters.iter().any(|s| s.eq_ignore_ascii_case(anchor));
    if !has_anchor {
        return Err(InstallerError::MissingAnchorDriver {
            anchor,
            class_name: class.display_name(),
        });
    }
    Ok(())
}

/// Non-destructively computes the updated `REG_MULTI_SZ` list with `filter_name` positioned
/// immediately before `class.anchor_driver()` while preserving all third-party filters.
/// Idempotent when `filter_name` is already directly before the anchor.
pub fn plan_install(
    class: DeviceClass,
    current: &[String],
    filter_name: &str,
) -> Result<Vec<String>, InstallerError> {
    guard_anchor_present(class, current)?;

    // Remove any existing occurrence of our own filter so misordered tail entries are relocated
    // cleanly without touching any third-party filter.
    let mut cleaned: Vec<String> = current
        .iter()
        .filter(|entry| !entry.eq_ignore_ascii_case(filter_name))
        .cloned()
        .collect();

    let anchor = class.anchor_driver();
    let anchor_pos = cleaned
        .iter()
        .position(|entry| entry.eq_ignore_ascii_case(anchor))
        .ok_or(InstallerError::MissingAnchorDriver {
            anchor,
            class_name: class.display_name(),
        })?;

    cleaned.insert(anchor_pos, filter_name.to_string());
    guard_anchor_present(class, &cleaned)?;
    Ok(cleaned)
}

/// Precisely removes only `filter_name` while preserving `kbdclass`/`mouclass` and all
/// third-party filters.
pub fn plan_uninstall(
    class: DeviceClass,
    current: &[String],
    filter_name: &str,
) -> Result<Vec<String>, InstallerError> {
    let updated: Vec<String> = current
        .iter()
        .filter(|entry| !entry.eq_ignore_ascii_case(filter_name))
        .cloned()
        .collect();
    guard_anchor_present(class, &updated)?;
    Ok(updated)
}

/// Encodes a `Vec<String>` as a UTF-16 `REG_MULTI_SZ` buffer (double-NUL terminated).
pub fn encode_multi_sz_utf16(entries: &[String]) -> Vec<u16> {
    let mut out = Vec::new();
    for entry in entries {
        if entry.is_empty() {
            continue;
        }
        out.extend(entry.encode_utf16());
        out.push(0);
    }
    if out.is_empty() {
        out.push(0);
    }
    out.push(0);
    out
}

/// Decodes a UTF-16 `REG_MULTI_SZ` buffer into non-empty strings.
pub fn decode_multi_sz_utf16(raw: &[u16]) -> Vec<String> {
    let mut result = Vec::new();
    let mut start = 0usize;
    while start < raw.len() {
        if raw[start] == 0 {
            break;
        }
        let end = raw[start..]
            .iter()
            .position(|&c| c == 0)
            .map(|rel| start + rel)
            .unwrap_or(raw.len());
        if end > start {
            result.push(String::from_utf16_lossy(&raw[start..end]));
        }
        start = end + 1;
    }
    result
}

pub fn write_backup(path: &Path, backup: &UpperFiltersBackup) -> Result<(), InstallerError> {
    let json = serde_json::to_string_pretty(backup)?;
    fs::write(path, json).map_err(|source| InstallerError::BackupIo {
        path: path.display().to_string(),
        source,
    })
}

pub fn read_backup(path: &Path) -> Result<UpperFiltersBackup, InstallerError> {
    let json = fs::read_to_string(path).map_err(|source| InstallerError::BackupIo {
        path: path.display().to_string(),
        source,
    })?;
    let backup: UpperFiltersBackup = serde_json::from_str(&json)?;
    guard_anchor_present(DeviceClass::Keyboard, &backup.keyboard_upper_filters)?;
    guard_anchor_present(DeviceClass::Mouse, &backup.mouse_upper_filters)?;
    Ok(backup)
}

/// Writes `backup` to `path` exactly once so repeated `install` / `setup` runs (e.g. an
/// upgrade re-run from the NSIS wizard) never overwrite the true pre-install snapshot.
/// If a readable backup already exists it is preserved; only a missing `published_inf`
/// is backfilled so `teardown` can still remove the upgraded driver package.
/// Returns `true` when a fresh backup was written.
pub fn write_backup_once(path: &Path, backup: &UpperFiltersBackup) -> Result<bool, InstallerError> {
    if path.exists() {
        if let Ok(mut existing) = read_backup(path) {
            if existing.published_inf.is_none() && backup.published_inf.is_some() {
                existing.published_inf = backup.published_inf.clone();
                write_backup(path, &existing)?;
            }
            return Ok(false);
        }
    }
    write_backup(path, backup)?;
    Ok(true)
}

/// Lists the payload files missing from `dir`; `setup` refuses to touch the system
/// unless the complete signed payload (`sys` + `inf` + `cat`) is present next to the INF.
pub fn missing_driver_payload_files(dir: &Path) -> Vec<String> {
    DRIVER_PAYLOAD_FILES
        .iter()
        .filter(|name| !dir.join(*name).is_file())
        .map(|name| (*name).to_string())
        .collect()
}

/// Extracts the first `oemNN.inf` token from `line`, ignoring word fragments like
/// `myoemthing.inf` and non-driver-store names like `oemabc.inf`.
fn first_oem_inf(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut idx = 0usize;
    while let Some(rel) = lower[idx..].find("oem") {
        let start = idx + rel;
        let boundary_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
        let mut end = start + 3;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        let digits = end - (start + 3);
        if boundary_ok && digits > 0 && lower[end..].starts_with(".inf") {
            return Some(lower[start..end + 4].to_string());
        }
        idx = start + 3;
    }
    None
}

/// Parses the published driver-store name (`oemNN.inf`) out of `pnputil` output.
/// Prefers the `Published Name:` line and falls back to any `oemNN.inf` token so
/// localized `pnputil` messages still parse.
pub fn parse_published_inf_name(pnputil_output: &str) -> Option<String> {
    for line in pnputil_output.lines() {
        if line.to_ascii_lowercase().contains("published name") {
            if let Some(name) = first_oem_inf(line) {
                return Some(name);
            }
        }
    }
    pnputil_output.lines().find_map(first_oem_inf)
}

/// Maps a `pnputil.exe` exit code to "reboot required". `3010` is
/// `ERROR_SUCCESS_REBOOT_REQUIRED`: staging succeeded but the stack needs a restart.
pub fn pnputil_exit_reboot_required(exit_code: i32) -> Result<bool, InstallerError> {
    match exit_code {
        0 => Ok(false),
        3010 => Ok(true),
        other => Err(InstallerError::DriverTool(format!(
            "pnputil.exe exited with code {other}"
        ))),
    }
}

#[cfg(windows)]
mod win_setupapi {
    use super::*;
    use windows::core::GUID;
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiGetClassRegistryPropertyW, SetupDiSetClassRegistryPropertyW, SPCRP_UPPERFILTERS,
    };
    use windows::Win32::Foundation::{GetLastError, ERROR_INSUFFICIENT_BUFFER};
    use windows::Win32::System::Registry::REG_MULTI_SZ;

    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
    };

    pub fn verify_service_registered(service_name: &'static str) -> Result<(), InstallerError> {
        let subkey: Vec<u16> = format!("SYSTEM\\CurrentControlSet\\Services\\{service_name}\0")
            .encode_utf16()
            .collect();
        let mut hkey = HKEY::default();
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(subkey.as_ptr()),
                Some(0),
                KEY_READ,
                &mut hkey,
            )
        };
        if status.is_err() {
            return Err(InstallerError::ServiceNotRegistered {
                service: service_name,
            });
        }
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        Ok(())
    }

    const GUID_DEVCLASS_KEYBOARD: GUID = GUID::from_u128(0x4D36E96B_E325_11CE_BFC1_08002BE10318);
    const GUID_DEVCLASS_MOUSE: GUID = GUID::from_u128(0x4D36E96F_E325_11CE_BFC1_08002BE10318);

    fn class_guid(class: DeviceClass) -> GUID {
        match class {
            DeviceClass::Keyboard => GUID_DEVCLASS_KEYBOARD,
            DeviceClass::Mouse => GUID_DEVCLASS_MOUSE,
        }
    }

    pub fn read_upper_filters(class: DeviceClass) -> Result<Vec<String>, InstallerError> {
        let guid = class_guid(class);
        let mut required_bytes = 0u32;
        let mut reg_type = 0u32;

        let probe = unsafe {
            SetupDiGetClassRegistryPropertyW(
                &guid,
                SPCRP_UPPERFILTERS,
                Some(&mut reg_type),
                &mut [],
                Some(&mut required_bytes),
                None,
                None,
            )
        };

        if let Err(err) = probe {
            let last = unsafe { GetLastError() };
            if last != ERROR_INSUFFICIENT_BUFFER {
                return Err(InstallerError::SetupApi {
                    op: "SetupDiGetClassRegistryPropertyW(probe)",
                    detail: err.to_string(),
                });
            }
        }

        if required_bytes == 0 {
            return Ok(Vec::new());
        }

        let mut buf = vec![0u8; required_bytes as usize];
        unsafe {
            SetupDiGetClassRegistryPropertyW(
                &guid,
                SPCRP_UPPERFILTERS,
                Some(&mut reg_type),
                &mut buf,
                Some(&mut required_bytes),
                None,
                None,
            )
        }
        .map_err(|e| InstallerError::SetupApi {
            op: "SetupDiGetClassRegistryPropertyW(read)",
            detail: e.to_string(),
        })?;

        if reg_type != REG_MULTI_SZ.0 {
            return Err(InstallerError::SetupApi {
                op: "SetupDiGetClassRegistryPropertyW(type)",
                detail: format!("expected REG_MULTI_SZ ({}), got {reg_type}", REG_MULTI_SZ.0),
            });
        }

        let utf16: Vec<u16> = buf
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        Ok(decode_multi_sz_utf16(&utf16))
    }

    pub fn write_upper_filters(
        class: DeviceClass,
        filters: &[String],
    ) -> Result<(), InstallerError> {
        guard_anchor_present(class, filters)?;

        let guid = class_guid(class);
        let utf16 = encode_multi_sz_utf16(filters);
        let mut bytes = Vec::with_capacity(utf16.len() * 2);
        for word in utf16 {
            bytes.extend_from_slice(&word.to_le_bytes());
        }

        unsafe {
            SetupDiSetClassRegistryPropertyW(
                &guid,
                SPCRP_UPPERFILTERS,
                Some(&bytes),
                None,
                None,
            )
        }
        .map_err(|e| InstallerError::SetupApi {
            op: "SetupDiSetClassRegistryPropertyW",
            detail: e.to_string(),
        })
    }
}

#[cfg(not(windows))]
mod win_setupapi {
    use super::*;

    pub fn verify_service_registered(_service_name: &'static str) -> Result<(), InstallerError> {
        Err(InstallerError::UnsupportedPlatform)
    }

    pub fn read_upper_filters(_class: DeviceClass) -> Result<Vec<String>, InstallerError> {
        Err(InstallerError::UnsupportedPlatform)
    }

    pub fn write_upper_filters(
        _class: DeviceClass,
        _filters: &[String],
    ) -> Result<(), InstallerError> {
        Err(InstallerError::UnsupportedPlatform)
    }
}

#[cfg(windows)]
mod win_driver {
    use super::*;
    use std::process::Command;

    /// Runs `pnputil.exe` and returns its combined stdout+stderr, failing on any exit
    /// code other than `0` (success) / `3010` (success, reboot required).
    fn run_pnputil(args: &[String]) -> Result<String, InstallerError> {
        let output = Command::new("pnputil.exe")
            .args(args)
            .output()
            .map_err(|e| InstallerError::DriverTool(format!("failed to launch pnputil.exe: {e}")))?;
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        let exit_code = output.status.code().ok_or_else(|| {
            InstallerError::DriverTool(
                "pnputil.exe was terminated before returning an exit code".to_string(),
            )
        })?;
        pnputil_exit_reboot_required(exit_code)?;
        Ok(text)
    }

    /// Stages + installs the driver package (`pnputil /add-driver <inf> /install`, which
    /// runs the INF `DefaultInstall` section — `AddService = ArHidFilter` — for primitive
    /// drivers) and returns the published `oemNN.inf` name recorded in the driver store.
    pub fn stage_driver(inf: &Path) -> Result<Option<String>, InstallerError> {
        let args = vec![
            "/add-driver".to_string(),
            inf.to_string_lossy().into_owned(),
            "/install".to_string(),
        ];
        let out = run_pnputil(&args)?;
        Ok(parse_published_inf_name(&out))
    }

    /// Removes a previously published driver package (service + files) from the driver store.
    pub fn delete_driver(published_inf: &str) -> Result<(), InstallerError> {
        let args = vec![
            "/delete-driver".to_string(),
            published_inf.to_string(),
            "/uninstall".to_string(),
            "/force".to_string(),
        ];
        run_pnputil(&args)?;
        Ok(())
    }

    /// Best-effort removal of the orphaned service key. `pnputil /delete-driver`
    /// normally removes the AddService entry, but a never-started kernel service
    /// can be left behind; deleting it again is harmless when already gone.
    pub fn delete_service() -> Result<(), InstallerError> {
        let _ = std::process::Command::new("sc.exe")
            .args(["delete", FILTER_SERVICE_NAME])
            .output();
        Ok(())
    }
}

#[cfg(not(windows))]
mod win_driver {
    use super::*;

    pub fn stage_driver(_inf: &Path) -> Result<Option<String>, InstallerError> {
        Err(InstallerError::UnsupportedPlatform)
    }

    pub fn delete_driver(_published_inf: &str) -> Result<(), InstallerError> {
        Err(InstallerError::UnsupportedPlatform)
    }

    pub fn delete_service() -> Result<(), InstallerError> {
        Err(InstallerError::UnsupportedPlatform)
    }
}

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  ar-filter-installer status");
    eprintln!("  ar-filter-installer install-driver <ar_hid_filter.inf>");
    eprintln!("  ar-filter-installer install [--keyboard-only] [--backup <path>]");
    eprintln!("  ar-filter-installer uninstall [--keyboard-only]");
    eprintln!("  ar-filter-installer restore [--backup <path>]");
    eprintln!("  ar-filter-installer setup <ar_hid_filter.inf> [--keyboard-only] [--backup <path>] [--quiet]");
    eprintln!("  ar-filter-installer teardown [--keep-driver] [--backup <path>] [--quiet]");
    eprintln!("  ar-filter-installer uninstall-driver [--inf <oemNN.inf>] [--backup <path>]");
}

fn print_reboot_notice(quiet: bool) {
    if quiet {
        return;
    }
    println!();
    println!("[REBOOT REQUIRED] PS/2 keyboard/mouse stacks cannot be stopped or restarted at runtime.");
    println!("Please reboot Windows so the updated UpperFilters order takes effect safely.");
}

/// Returns the first non-flag argument after the command (e.g. the INF path),
/// skipping flag names and the values consumed by `--backup` / `--inf`.
fn first_positional(args: &[String]) -> Option<PathBuf> {
    let mut idx = 1usize;
    while idx < args.len() {
        match args[idx].as_str() {
            "--backup" | "--inf" => idx += 2,
            flag if flag.starts_with("--") => idx += 1,
            value => return Some(PathBuf::from(value)),
        }
    }
    None
}

fn flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].as_str())
}

fn require_inf_path(args: &[String], cmd: &str) -> Result<PathBuf, InstallerError> {
    first_positional(args).ok_or_else(|| {
        InstallerError::Usage(format!(
            "{cmd} requires the path to ar_hid_filter.inf"
        ))
    })
}

/// Verifies the complete signed payload sits next to `inf`, then stages + installs the
/// driver package and returns the published `oemNN.inf` name from the driver store.
fn stage_driver_payload(inf: &Path) -> Result<Option<String>, InstallerError> {
    let dir = inf
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let missing = missing_driver_payload_files(&dir);
    if !missing.is_empty() {
        return Err(InstallerError::MissingDriverPayload {
            dir: dir.display().to_string(),
            missing: missing.join(", "),
        });
    }
    win_driver::stage_driver(inf)
}

fn run_cli() -> Result<(), InstallerError> {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        print_usage();
        return Ok(());
    };

    let quiet = args.iter().any(|a| a == "--quiet");
    let say = |msg: &str| {
        if !quiet {
            println!("{msg}");
        }
    };
    let keyboard_only = args.iter().any(|a| a == "--keyboard-only");
    let backup_path = flag_value(&args, "--backup")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_BACKUP_FILE));

    match cmd {
        "status" => {
            let kbd = win_setupapi::read_upper_filters(DeviceClass::Keyboard)?;
            let mou = win_setupapi::read_upper_filters(DeviceClass::Mouse)?;
            println!("Keyboard UpperFilters: {:?}", kbd);
            println!("Mouse    UpperFilters: {:?}", mou);
            match win_setupapi::verify_service_registered(FILTER_SERVICE_NAME) {
                Ok(()) => println!("Driver service '{FILTER_SERVICE_NAME}': registered"),
                Err(err) => println!("Driver service '{FILTER_SERVICE_NAME}': not registered ({err})"),
            }
            if let Ok(backup) = read_backup(&backup_path) {
                println!(
                    "Published driver INF: {}",
                    backup.published_inf.as_deref().unwrap_or("unknown")
                );
            }
        }
        "install-driver" => {
            let inf = require_inf_path(&args, cmd)?;
            let published = stage_driver_payload(&inf)?;
            win_setupapi::verify_service_registered(FILTER_SERVICE_NAME)?;
            say(&format!(
                "Staged driver package {} (published name: {})",
                inf.display(),
                published.as_deref().unwrap_or("unknown")
            ));
            print_reboot_notice(quiet);
        }
        "install" => {
            win_setupapi::verify_service_registered(FILTER_SERVICE_NAME)?;
            let kbd_orig = win_setupapi::read_upper_filters(DeviceClass::Keyboard)?;
            let mou_orig = win_setupapi::read_upper_filters(DeviceClass::Mouse)?;

            let wrote = write_backup_once(
                &backup_path,
                &UpperFiltersBackup {
                    keyboard_upper_filters: kbd_orig.clone(),
                    mouse_upper_filters: mou_orig.clone(),
                    published_inf: None,
                },
            )?;
            if wrote {
                say(&format!(
                    "Saved original UpperFilters backup to {}",
                    backup_path.display()
                ));
            } else {
                say(&format!(
                    "Preserved existing UpperFilters backup at {}",
                    backup_path.display()
                ));
            }

            let kbd_next = plan_install(DeviceClass::Keyboard, &kbd_orig, FILTER_SERVICE_NAME)?;
            win_setupapi::write_upper_filters(DeviceClass::Keyboard, &kbd_next)?;
            say(&format!("Updated Keyboard UpperFilters: {:?}", kbd_next));

            if !keyboard_only {
                let mou_next = plan_install(DeviceClass::Mouse, &mou_orig, FILTER_SERVICE_NAME)?;
                win_setupapi::write_upper_filters(DeviceClass::Mouse, &mou_next)?;
                say(&format!("Updated Mouse    UpperFilters: {:?}", mou_next));
            }
            print_reboot_notice(quiet);
        }
        "uninstall" => {
            let kbd_orig = win_setupapi::read_upper_filters(DeviceClass::Keyboard)?;
            let kbd_next = plan_uninstall(DeviceClass::Keyboard, &kbd_orig, FILTER_SERVICE_NAME)?;
            win_setupapi::write_upper_filters(DeviceClass::Keyboard, &kbd_next)?;
            say(&format!("Updated Keyboard UpperFilters: {:?}", kbd_next));

            if !keyboard_only {
                let mou_orig = win_setupapi::read_upper_filters(DeviceClass::Mouse)?;
                let mou_next = plan_uninstall(DeviceClass::Mouse, &mou_orig, FILTER_SERVICE_NAME)?;
                win_setupapi::write_upper_filters(DeviceClass::Mouse, &mou_next)?;
                say(&format!("Updated Mouse    UpperFilters: {:?}", mou_next));
            }
            print_reboot_notice(quiet);
        }
        "restore" => {
            let backup = read_backup(&backup_path)?;
            win_setupapi::write_upper_filters(DeviceClass::Keyboard, &backup.keyboard_upper_filters)?;
            win_setupapi::write_upper_filters(DeviceClass::Mouse, &backup.mouse_upper_filters)?;
            say(&format!(
                "Restored Keyboard UpperFilters: {:?}",
                backup.keyboard_upper_filters
            ));
            say(&format!(
                "Restored Mouse    UpperFilters: {:?}",
                backup.mouse_upper_filters
            ));
            print_reboot_notice(quiet);
        }
        "setup" => {
            // One-shot GPU-driver-style install: driver package first (so the
            // pre-flight service check below can pass), then UpperFilters.
            let inf = require_inf_path(&args, cmd)?;
            let published = stage_driver_payload(&inf)?;
            win_setupapi::verify_service_registered(FILTER_SERVICE_NAME)?;
            say(&format!(
                "Staged driver package {} (published name: {})",
                inf.display(),
                published.as_deref().unwrap_or("unknown")
            ));

            let kbd_orig = win_setupapi::read_upper_filters(DeviceClass::Keyboard)?;
            let mou_orig = win_setupapi::read_upper_filters(DeviceClass::Mouse)?;
            let wrote = write_backup_once(
                &backup_path,
                &UpperFiltersBackup {
                    keyboard_upper_filters: kbd_orig.clone(),
                    mouse_upper_filters: mou_orig.clone(),
                    published_inf: published.clone(),
                },
            )?;
            if wrote {
                say(&format!(
                    "Saved original UpperFilters backup to {}",
                    backup_path.display()
                ));
            } else {
                say(&format!(
                    "Preserved existing UpperFilters backup at {}",
                    backup_path.display()
                ));
            }

            let kbd_next = plan_install(DeviceClass::Keyboard, &kbd_orig, FILTER_SERVICE_NAME)?;
            win_setupapi::write_upper_filters(DeviceClass::Keyboard, &kbd_next)?;
            say(&format!("Updated Keyboard UpperFilters: {:?}", kbd_next));

            if !keyboard_only {
                let mou_next = plan_install(DeviceClass::Mouse, &mou_orig, FILTER_SERVICE_NAME)?;
                win_setupapi::write_upper_filters(DeviceClass::Mouse, &mou_next)?;
                say(&format!("Updated Mouse    UpperFilters: {:?}", mou_next));
            }
            print_reboot_notice(quiet);
        }
        "teardown" => {
            // Clean removal used by the NSIS uninstaller: only our own entries are
            // dropped, third-party filters stay untouched (no `restore` needed).
            let keep_driver = args.iter().any(|a| a == "--keep-driver");
            let kbd_orig = win_setupapi::read_upper_filters(DeviceClass::Keyboard)?;
            let kbd_next = plan_uninstall(DeviceClass::Keyboard, &kbd_orig, FILTER_SERVICE_NAME)?;
            win_setupapi::write_upper_filters(DeviceClass::Keyboard, &kbd_next)?;
            say(&format!("Updated Keyboard UpperFilters: {:?}", kbd_next));

            if !keyboard_only {
                let mou_orig = win_setupapi::read_upper_filters(DeviceClass::Mouse)?;
                let mou_next = plan_uninstall(DeviceClass::Mouse, &mou_orig, FILTER_SERVICE_NAME)?;
                win_setupapi::write_upper_filters(DeviceClass::Mouse, &mou_next)?;
                say(&format!("Updated Mouse    UpperFilters: {:?}", mou_next));
            }

            if keep_driver {
                say("Kept the driver package in the driver store (--keep-driver).");
            } else {
                let published = flag_value(&args, "--inf")
                    .map(str::to_string)
                    .or_else(|| read_backup(&backup_path).ok().and_then(|b| b.published_inf));
                match published {
                    Some(oem) => {
                        win_driver::delete_driver(&oem)?;
                        win_driver::delete_service()?;
                        say(&format!("Removed driver package {oem} from the driver store."));
                    }
                    None => say(
                        "Driver package left in the driver store (published INF unknown); \
                         remove it with: pnputil /delete-driver oemNN.inf /uninstall /force",
                    ),
                }
            }
            print_reboot_notice(quiet);
        }
        "uninstall-driver" => {
            let published = flag_value(&args, "--inf")
                .map(str::to_string)
                .or_else(|| read_backup(&backup_path).ok().and_then(|b| b.published_inf))
                .ok_or_else(|| {
                    InstallerError::Usage(
                        "uninstall-driver needs --inf <oemNN.inf> or an existing backup \
                         recording the published INF"
                            .to_string(),
                    )
                })?;
            win_driver::delete_driver(&published)?;
            win_driver::delete_service()?;
            say(&format!("Removed driver package {published} from the driver store."));
            print_reboot_notice(quiet);
        }
        _ => print_usage(),
    }

    Ok(())
}

fn main() -> ExitCode {
    match run_cli() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_prepends_before_kbdclass_and_preserves_third_party_filters() {
        let current = vec![
            "ThirdPartySecurityFilter".to_string(),
            "kbdclass".to_string(),
            "OtherUpper".to_string(),
        ];
        let next = plan_install(DeviceClass::Keyboard, &current, FILTER_SERVICE_NAME).unwrap();
        assert_eq!(
            next,
            vec![
                "ThirdPartySecurityFilter".to_string(),
                "ArHidFilter".to_string(),
                "kbdclass".to_string(),
                "OtherUpper".to_string(),
            ]
        );
    }

    #[test]
    fn install_is_idempotent_and_fixes_misordered_tail_entry() {
        let already_ok = vec!["ArHidFilter".to_string(), "kbdclass".to_string()];
        assert_eq!(
            plan_install(DeviceClass::Keyboard, &already_ok, FILTER_SERVICE_NAME).unwrap(),
            already_ok
        );

        let wrong_order = vec!["kbdclass".to_string(), "ArHidFilter".to_string()];
        assert_eq!(
            plan_install(DeviceClass::Keyboard, &wrong_order, FILTER_SERVICE_NAME).unwrap(),
            vec!["ArHidFilter".to_string(), "kbdclass".to_string()]
        );
    }

    #[test]
    fn install_and_uninstall_abort_when_anchor_missing_code_19_guard() {
        let broken = vec!["SomeFilter".to_string()];
        assert!(matches!(
            plan_install(DeviceClass::Keyboard, &broken, FILTER_SERVICE_NAME),
            Err(InstallerError::MissingAnchorDriver {
                anchor: "kbdclass",
                ..
            })
        ));
        assert!(matches!(
            plan_uninstall(DeviceClass::Mouse, &broken, FILTER_SERVICE_NAME),
            Err(InstallerError::MissingAnchorDriver {
                anchor: "mouclass",
                ..
            })
        ));
    }

    #[test]
    fn uninstall_removes_only_ar_hid_filter_preserving_others() {
        let current = vec![
            "TouchEnFilter".to_string(),
            "ArHidFilter".to_string(),
            "kbdclass".to_string(),
        ];
        let next = plan_uninstall(DeviceClass::Keyboard, &current, FILTER_SERVICE_NAME).unwrap();
        assert_eq!(
            next,
            vec!["TouchEnFilter".to_string(), "kbdclass".to_string()]
        );
    }

    #[test]
    fn multi_sz_utf16_roundtrip() {
        let entries = vec!["ArHidFilter".to_string(), "kbdclass".to_string()];
        let encoded = encode_multi_sz_utf16(&entries);
        assert!(encoded.ends_with(&[0, 0]));
        let decoded = decode_multi_sz_utf16(&encoded);
        assert_eq!(decoded, entries);
    }

    #[test]
    fn parse_published_inf_name_prefers_the_published_name_line() {
        let output = concat!(
            "Microsoft PnP Utility\r\n\r\n",
            "Driver package added successfully.\r\n",
            "Published Name:     oem42.inf\r\n",
            "Original Name:      ar_hid_filter.inf\r\n",
            "Provider Name:      Adaptive Runner v4\r\n",
        );
        assert_eq!(
            parse_published_inf_name(output),
            Some("oem42.inf".to_string())
        );
    }

    #[test]
    fn parse_published_inf_name_falls_back_to_any_oem_inf_token() {
        // Localized pnputil output has no "Published Name" label; the first oemNN.inf
        // token is still the driver-store name.
        let output = concat!(
            "Microsoft PnP 유틸리티\r\n\r\n",
            "드라이버 패키지를 추가했습니다.\r\n",
            "게시된 이름:        oem7.inf\r\n",
            "원본 이름:          ar_hid_filter.inf\r\n",
        );
        assert_eq!(parse_published_inf_name(output), Some("oem7.inf".to_string()));
    }

    #[test]
    fn parse_published_inf_name_ignores_unrelated_output() {
        assert_eq!(parse_published_inf_name("Microsoft PnP Utility\n\nInvalid argument.\n"), None);
        assert_eq!(parse_published_inf_name("added myoemthing.inf\n"), None);
        assert_eq!(parse_published_inf_name("driver store name oemabc.inf\n"), None);
    }

    #[test]
    fn pnputil_exit_codes_distinguish_reboot_required_from_failure() {
        assert!(!pnputil_exit_reboot_required(0).unwrap());
        assert!(pnputil_exit_reboot_required(3010).unwrap());
        assert!(matches!(
            pnputil_exit_reboot_required(1603),
            Err(InstallerError::DriverTool(_))
        ));
    }

    #[test]
    fn missing_driver_payload_files_lists_every_absent_member() {
        let dir = env::temp_dir().join(format!("ar_payload_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("ar_hid_filter.inf"), "inf").unwrap();
        fs::write(dir.join("ar_hid_filter.sys"), "sys").unwrap();

        let missing = missing_driver_payload_files(&dir);
        assert_eq!(missing, vec!["ar_hid_filter.cat".to_string()]);

        fs::write(dir.join("ar_hid_filter.cat"), "cat").unwrap();
        assert!(missing_driver_payload_files(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_backup_once_keeps_original_snapshot_and_backfills_published_inf() {
        let dir = env::temp_dir().join(format!("ar_backup_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(DEFAULT_BACKUP_FILE);

        let original = UpperFiltersBackup {
            keyboard_upper_filters: vec!["kbdclass".to_string()],
            mouse_upper_filters: vec!["mouclass".to_string()],
            published_inf: None,
        };
        assert!(write_backup_once(&path, &original).unwrap());

        // An upgrade re-run must not replace the pre-install snapshot...
        let upgrade = UpperFiltersBackup {
            keyboard_upper_filters: vec!["ArHidFilter".to_string(), "kbdclass".to_string()],
            mouse_upper_filters: vec!["ArHidFilter".to_string(), "mouclass".to_string()],
            published_inf: Some("oem42.inf".to_string()),
        };
        assert!(!write_backup_once(&path, &upgrade).unwrap());

        // ...but the upgraded package name is still recorded for teardown.
        let kept = read_backup(&path).unwrap();
        assert_eq!(kept.keyboard_upper_filters, original.keyboard_upper_filters);
        assert_eq!(kept.mouse_upper_filters, original.mouse_upper_filters);
        assert_eq!(kept.published_inf, Some("oem42.inf".to_string()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cli_argument_helpers_skip_flags_and_their_values() {
        let args: Vec<String> = [
            "setup",
            "--keyboard-only",
            "--backup",
            "backup.json",
            "--quiet",
            "pkg\\ar_hid_filter.inf",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            first_positional(&args),
            Some(PathBuf::from("pkg\\ar_hid_filter.inf"))
        );
        assert_eq!(flag_value(&args, "--backup"), Some("backup.json"));
        assert_eq!(flag_value(&args, "--inf"), None);
    }
}
