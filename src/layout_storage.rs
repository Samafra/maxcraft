//! Platform-specific workspace settings, with no scene or project file access.
#[cfg(not(target_arch = "wasm32"))]
fn path(filename: &str) -> Option<std::path::PathBuf> {
    use std::{env, path::PathBuf};
    #[cfg(target_os = "macos")]
    let directory = PathBuf::from(env::var_os("HOME")?).join("Library").join("Application Support");
    #[cfg(target_os = "windows")]
    let directory = PathBuf::from(env::var_os("APPDATA")?);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let directory = env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|value| value.is_absolute())
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    if !directory.is_absolute() {
        return None;
    }
    Some(directory.join("MaxCraft").join(filename))
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn load() -> Option<String> {
    let Some(profile_path) = path("workspaces-v1.txt") else { return Some(String::new()); };
    match std::fs::read_to_string(profile_path) {
        Ok(value) => Some(value),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let Some(legacy_path) = path("workspace-v1.txt") else { return Some(String::new()); };
            match std::fs::read_to_string(legacy_path) {
                Ok(value) => Some(value),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(_) => Some(String::new()),
            }
        }
        Err(_) => Some(String::new()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn save(value: &str) -> bool {
    use std::io::Write;
    let Some(path) = path("workspaces-v1.txt") else { return false; };
    let Some(parent) = path.parent() else { return false; };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    let temp = parent.join(format!("workspaces-v1.{}.tmp", std::process::id()));
    let Ok(mut file) = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp) else { return false; };
    let written = file.write_all(value.as_bytes()).and_then(|()| file.sync_all()).is_ok();
    drop(file);
    if written && std::fs::rename(&temp, &path).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(temp);
    false
}

#[cfg(target_arch = "wasm32")]
const KEY: &str = "maxcraft.workspaces.v1";
#[cfg(target_arch = "wasm32")]
const LEGACY_KEY: &str = "maxcraft.workspace.v1";

#[cfg(target_arch = "wasm32")]
pub(crate) fn load() -> Option<String> {
    match web_sys::window().and_then(|window| window.local_storage().ok().flatten()) {
        Some(storage) => match storage.get_item(KEY) {
            Ok(Some(value)) => Some(value),
            Ok(None) => storage.get_item(LEGACY_KEY).unwrap_or_else(|_| Some(String::new())),
            Err(_) => Some(String::new()),
        },
        None => Some(String::new()),
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn save(value: &str) -> bool {
    web_sys::window().and_then(|window| window.local_storage().ok().flatten())
        .is_some_and(|storage| storage.set_item(KEY, value).is_ok())
}
