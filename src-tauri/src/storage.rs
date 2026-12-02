//! Small file store in the app's data folder (e.g. `~/.local/share/<id>/`
//! on Linux, `%APPDATA%\<id>\` on Windows). Used for the saved page list,
//! the rule library, snippets and Lua plugins.
//!
//! Only plain relative names are accepted (`list.json`,
//! `rulesets/typos.json`, `plugins/fix.lua`), so the webview can never reach
//! files outside this folder.

use crate::commands::CommandError;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

const ALLOWED_EXTENSIONS: &[&str] = &["json", "lua"];

fn valid_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg.len() <= 120
        && !seg.starts_with('.')
        && seg.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
}

/// Validate `name` and resolve it inside the data folder.
pub fn resolve(app: &AppHandle, name: &str) -> Result<PathBuf, CommandError> {
    let segments: Vec<&str> = name.split('/').collect();
    let file_ok = segments.last().is_some_and(|f| {
        f.rsplit_once('.').is_some_and(|(stem, ext)| !stem.is_empty() && ALLOWED_EXTENSIONS.contains(&ext))
    });
    if segments.len() > 2 || !file_ok || !segments.iter().all(|s| valid_segment(s)) {
        return Err(CommandError::msg("io", format!("invalid storage name: {name}")));
    }
    Ok(data_dir(app)?.join(segments.join(std::path::MAIN_SEPARATOR_STR)))
}

fn resolve_dir(app: &AppHandle, dir: &str) -> Result<PathBuf, CommandError> {
    if !valid_segment(dir) || dir.contains('.') {
        return Err(CommandError::msg("io", format!("invalid storage folder: {dir}")));
    }
    Ok(data_dir(app)?.join(dir))
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, CommandError> {
    app.path().app_data_dir().map_err(|e| CommandError::msg("io", e.to_string()))
}

fn io(e: std::io::Error) -> CommandError {
    CommandError::msg("io", e.to_string())
}

/// Contents of `name`, or `None` if it doesn't exist.
#[tauri::command]
pub async fn store_read(app: AppHandle, name: String) -> Result<Option<String>, CommandError> {
    let path = resolve(&app, &name)?;
    match tokio::fs::read_to_string(&path).await {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io(e)),
    }
}

/// Write `contents` to `name` atomically (temporary file + rename).
#[tauri::command]
pub async fn store_write(app: AppHandle, name: String, contents: String) -> Result<(), CommandError> {
    let path = resolve(&app, &name)?;
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(io)?;
    }
    let tmp = path.with_extension("tmp");
    tokio::fs::write(&tmp, contents).await.map_err(io)?;
    tokio::fs::rename(&tmp, &path).await.map_err(io)
}

#[tauri::command]
pub async fn store_delete(app: AppHandle, name: String) -> Result<(), CommandError> {
    let path = resolve(&app, &name)?;
    match tokio::fs::remove_file(&path).await {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io(e)),
    }
}

/// File names (not paths) in folder `dir`, sorted.
#[tauri::command]
pub async fn store_list(app: AppHandle, dir: String) -> Result<Vec<String>, CommandError> {
    let path = resolve_dir(&app, &dir)?;
    let mut out = Vec::new();
    let mut entries = match tokio::fs::read_dir(&path).await {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(io(e)),
    };
    while let Some(entry) = entries.next_entry().await.map_err(io)? {
        if let Some(name) = entry.file_name().to_str()
            && entry.file_type().await.map_err(io)?.is_file()
            && name.rsplit_once('.').is_some_and(|(_, ext)| ALLOWED_EXTENSIONS.contains(&ext))
        {
            out.push(name.to_owned());
        }
    }
    out.sort();
    Ok(out)
}

/// Absolute path of the data folder (shown in Settings).
#[tauri::command]
pub fn store_location(app: AppHandle) -> Result<String, CommandError> {
    Ok(data_dir(&app)?.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::valid_segment;

    #[test]
    fn segment_validation() {
        assert!(valid_segment("list.json"));
        assert!(valid_segment("Correções ortográficas.json"));
        assert!(!valid_segment(".."));
        assert!(!valid_segment(".hidden"));
        assert!(!valid_segment("a\\b"));
        assert!(!valid_segment("a:b"));
        assert!(!valid_segment(""));
    }
}
