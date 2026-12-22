//! Exported workspace settings: the saved layouts and keyboard shortcuts.
//!
//! The interface builds the text and reads it back; this only writes the file, and only
//! when the text is a settings document, so it cannot be used as a general way to write
//! files from the interface.
use super::macro_io::replace_json_file;
use crate::error::AppError;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The most an exported settings file may hold: twenty layouts and the shortcuts are
/// a few kilobytes.
pub const MAX_SETTINGS_FILE_BYTES: usize = 1_000_000;

fn invalid(reason: impl Into<String>) -> AppError {
    AppError::SettingsExport(reason.into())
}

pub fn write_settings_file(path: &Path, text: &str) -> Result<PathBuf, AppError> {
    if text.len() > MAX_SETTINGS_FILE_BYTES {
        return Err(invalid(format!(
            "they are larger than the {MAX_SETTINGS_FILE_BYTES}-byte limit"
        )));
    }
    let value: Value =
        serde_json::from_str(text).map_err(|error| invalid(format!("not valid JSON ({error})")))?;
    let is_settings = value.get("schemaVersion").and_then(Value::as_u64) == Some(1)
        && value.get("layouts").is_some_and(Value::is_array)
        && value.get("shortcuts").is_some_and(Value::is_array);
    if !is_settings {
        return Err(invalid("this is not a workspace settings document"));
    }
    replace_json_file(path, text).map_err(invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const SETTINGS: &str = r#"{"schemaVersion":1,"layouts":[],"shortcuts":[]}"#;

    #[test]
    fn settings_are_written_and_a_second_export_replaces_the_first() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        write_settings_file(&path, SETTINGS).unwrap();
        let newer = SETTINGS.replace("[]}", r#"[{"action":"undo"}]}"#);
        write_settings_file(&path, &newer).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), newer);
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn only_a_settings_document_within_the_limit_is_written() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        let oversized = SETTINGS.replace(
            "\"layouts\":[]",
            &format!("\"layouts\":[\"{}\"]", "x".repeat(MAX_SETTINGS_FILE_BYTES)),
        );
        for text in [
            "not json",
            "[]",
            r#"{"password":"hunter2"}"#,
            r#"{"schemaVersion":2,"layouts":[],"shortcuts":[]}"#,
            r#"{"schemaVersion":1,"layouts":{},"shortcuts":[]}"#,
            r#"{"schemaVersion":1,"layouts":[]}"#,
            &oversized,
        ] {
            assert!(write_settings_file(&path, text).is_err());
        }
        assert!(!path.exists());
        assert!(write_settings_file(&directory.path().join("settings.exe"), SETTINGS).is_err());
        assert!(write_settings_file(Path::new("settings.json"), SETTINGS).is_err());
    }
}
