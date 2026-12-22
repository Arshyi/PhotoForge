use super::model::LayerDocument;
use super::project::{encode_project, encode_project_typed, load_project, LoadedProject};
use crate::domain::EditOperation;
use crate::error::AppError;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};
use tempfile::Builder as TempFileBuilder;

/// Extension for a recovery snapshot. It is deliberately different from
/// `.photoforge` so a recovery file can never be mistaken for, or silently
/// overwrite, a project the user saved themselves.
pub const RECOVERY_EXTENSION: &str = "photoforge-recovery";
/// Most snapshots one running copy keeps of its own work. Older ones are pruned oldest-first.
pub const MAX_RECOVERY_SNAPSHOTS: usize = 3;
/// Most other sessions (a crashed one, a second window) whose newest snapshot is kept as well.
pub const MAX_OTHER_RECOVERY_SESSIONS: usize = 2;

/// What a recovery snapshot records besides the document itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryRecord {
    /// Absolute path of the project this snapshot belongs to, when the document
    /// has been saved at least once.
    pub project_path: Option<String>,
    /// Display name for the recovery prompt.
    pub document_name: String,
    pub saved_at: String,
    pub snapshot_path: String,
    pub bytes: u64,
}

fn recovery_directory() -> Result<PathBuf, AppError> {
    let base = std::env::var_os("LOCALAPPDATA").ok_or_else(|| {
        AppError::ProjectIo("the local application-data folder is unavailable".into())
    })?;
    let base = PathBuf::from(base);
    if !base.is_absolute()
        || base
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return Err(AppError::ProjectIo(
            "the local application-data folder is not an absolute local path".into(),
        ));
    }
    Ok(base.join("PhotoForge").join("recovery"))
}

/// Names the running copy in each snapshot's file name, so that its autosaves can be told
/// from work another copy left behind.
fn session_token() -> &'static str {
    static TOKEN: OnceLock<String> = OnceLock::new();
    TOKEN.get_or_init(|| {
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        format!("{:x}-{started:x}", std::process::id())
    })
}

/// One `~`-separated part of a snapshot's name: `session-{time}~{session}~{document}`.
fn name_part(snapshot: &Path, index: usize) -> Option<&str> {
    snapshot
        .file_stem()
        .and_then(|name| name.to_str())
        .and_then(|name| name.split('~').nth(index))
}

/// The session part of a snapshot's name. Snapshots written before 0.15.3 carry none and
/// count together as one earlier session.
fn session_of(snapshot: &Path) -> &str {
    name_part(snapshot, 1).unwrap_or("")
}

/// Which of its session's documents a snapshot holds, where its name says.
fn document_of(snapshot: &Path) -> Option<&str> {
    name_part(snapshot, 2)
}

fn map_io(error: std::io::Error) -> AppError {
    if error.kind() == std::io::ErrorKind::PermissionDenied {
        AppError::Permission
    } else {
        AppError::ProjectIo(error.to_string())
    }
}

/// A recovery snapshot is an ordinary project container plus a small sidecar
/// describing where it came from, so recovery reuses the same validated,
/// checksummed reader rather than a second parallel format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoverySidecar {
    project_path: Option<String>,
    document_name: String,
    saved_at: String,
}

fn sidecar_path(snapshot: &Path) -> PathBuf {
    snapshot.with_extension(format!("{RECOVERY_EXTENSION}.json"))
}

/// Writes a snapshot of the working document into the local recovery folder.
///
/// This never touches the user's own project file. Writing is atomic, and the
/// folder is pruned afterwards (see `prune`).
#[allow(clippy::too_many_arguments)]
pub fn write_snapshot(
    document: &LayerDocument,
    operations: &[EditOperation],
    pixels: &[(String, &RgbaImage)],
    project_path: Option<&str>,
    document_name: &str,
    application_version: &str,
    saved_at: &str,
    directory: Option<&Path>,
) -> Result<RecoveryRecord, AppError> {
    let bytes = encode_project(
        document,
        operations,
        pixels,
        application_version,
        saved_at,
        saved_at,
    )?;
    write_snapshot_bytes(
        bytes,
        project_path,
        document_name,
        saved_at,
        directory,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn write_snapshot_typed(
    document: &LayerDocument,
    operations: &[EditOperation],
    pixels: &[(String, crate::pixel::PixelBuffer)],
    project_path: Option<&str>,
    document_name: &str,
    application_version: &str,
    saved_at: &str,
    directory: Option<&Path>,
) -> Result<RecoveryRecord, AppError> {
    let bytes = encode_project_typed(
        document,
        operations,
        pixels,
        application_version,
        saved_at,
        saved_at,
    )?;
    write_snapshot_bytes(
        bytes,
        project_path,
        document_name,
        saved_at,
        directory,
        None,
    )
}

/// As [`write_snapshot_typed`], with the source's metadata kept in the snapshot, and the
/// snapshot marked with which document of this session it holds.
#[allow(clippy::too_many_arguments)]
pub fn write_snapshot_typed_with_metadata(
    document: &LayerDocument,
    operations: &[EditOperation],
    pixels: &[(String, crate::pixel::PixelBuffer)],
    project_path: Option<&str>,
    document_name: &str,
    application_version: &str,
    saved_at: &str,
    directory: Option<&Path>,
    metadata: Option<&crate::metadata::SourceMetadata>,
    document_key: Option<u64>,
) -> Result<RecoveryRecord, AppError> {
    let mut bytes = encode_project_typed(
        document,
        operations,
        pixels,
        application_version,
        saved_at,
        saved_at,
    )?;
    if let Some(metadata) = metadata {
        bytes = super::project::attach_source_metadata(bytes, metadata)?;
    }
    write_snapshot_bytes(
        bytes,
        project_path,
        document_name,
        saved_at,
        directory,
        document_key,
    )
}

fn write_snapshot_bytes(
    bytes: Vec<u8>,
    project_path: Option<&str>,
    document_name: &str,
    saved_at: &str,
    directory: Option<&Path>,
    document_key: Option<u64>,
) -> Result<RecoveryRecord, AppError> {
    let folder = match directory {
        Some(directory) => directory.to_path_buf(),
        None => recovery_directory()?,
    };
    fs::create_dir_all(&folder).map_err(map_io)?;

    // The stem starts with the timestamp so snapshots sort chronologically, and ends
    // with the session so two running copies never write the same file.
    let stem: String = saved_at
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '-'
            }
        })
        .collect();
    let session = session_token();
    let document = document_key.map_or_else(String::new, |key| format!("~{key}"));
    let snapshot = folder.join(format!(
        "session-{stem}~{session}{document}.{RECOVERY_EXTENSION}"
    ));

    let temporary = TempFileBuilder::new()
        .prefix(".photoforge-recovery-")
        .suffix(".tmp")
        .tempfile_in(&folder)
        .map_err(map_io)?;
    fs::write(temporary.path(), &bytes).map_err(map_io)?;
    temporary.as_file().sync_all().map_err(map_io)?;
    temporary
        .persist(&snapshot)
        .map_err(|error| map_io(error.error))?;

    let sidecar = RecoverySidecar {
        project_path: project_path.map(str::to_string),
        document_name: document_name.to_string(),
        saved_at: saved_at.to_string(),
    };
    let sidecar_json = serde_json::to_vec_pretty(&sidecar)
        .map_err(|error| AppError::ProjectFormat(error.to_string()))?;
    fs::write(sidecar_path(&snapshot), sidecar_json).map_err(map_io)?;

    prune(&folder, session)?;

    Ok(RecoveryRecord {
        project_path: sidecar.project_path,
        document_name: sidecar.document_name,
        saved_at: sidecar.saved_at,
        snapshot_path: snapshot.to_string_lossy().into_owned(),
        bytes: bytes.len() as u64,
    })
}

fn snapshot_files(folder: &Path) -> Result<Vec<PathBuf>, AppError> {
    if !folder.is_dir() {
        return Ok(Vec::new());
    }
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .map_err(map_io)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|value| value.to_str())
                    .is_some_and(|value| value.eq_ignore_ascii_case(RECOVERY_EXTENSION))
        })
        .collect();
    files.sort();
    Ok(files)
}

/// Keeps the `current` session's newest snapshots, and the newest one of up to
/// `MAX_OTHER_RECOVERY_SESSIONS` others. One ceiling over the whole folder would let a few
/// minutes of editing delete work that had not yet been recovered.
fn prune(folder: &Path, current: &str) -> Result<(), AppError> {
    let mut own = 0;
    let mut others: Vec<String> = Vec::new();
    // Newest first: names begin with the time they were written.
    for snapshot in snapshot_files(folder)?.iter().rev() {
        let session = session_of(snapshot);
        let keep = if session == current {
            own += 1;
            own <= MAX_RECOVERY_SNAPSHOTS
        } else if others.iter().any(|seen| seen == session)
            || others.len() >= MAX_OTHER_RECOVERY_SESSIONS
        {
            false
        } else {
            others.push(session.to_string());
            true
        };
        if !keep {
            let _ = fs::remove_file(snapshot);
            let _ = fs::remove_file(sidecar_path(snapshot));
        }
    }
    Ok(())
}

/// The name the document had when this snapshot was taken. Anything path-like is reduced to
/// its last component.
fn document_name_of(snapshot: &Path) -> Option<String> {
    let json = fs::read_to_string(sidecar_path(snapshot)).ok()?;
    let sidecar: RecoverySidecar = serde_json::from_str(&json).ok()?;
    let name = Path::new(&sidecar.document_name)
        .file_name()?
        .to_str()?
        .trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// `document_name_of` for a renderer-selected snapshot, confined like the snapshot itself.
pub fn managed_snapshot_document_name(path: &Path) -> Option<String> {
    let path = managed_snapshot_path(path, &recovery_directory().ok()?).ok()?;
    document_name_of(&path)
}

/// Lists available snapshots, newest last. A snapshot whose sidecar is missing
/// or unreadable is skipped rather than guessed at.
pub fn list_snapshots(directory: Option<&Path>) -> Result<Vec<RecoveryRecord>, AppError> {
    let folder = match directory {
        Some(directory) => directory.to_path_buf(),
        None => recovery_directory()?,
    };
    let mut records = Vec::new();
    for snapshot in snapshot_files(&folder)? {
        let Ok(json) = fs::read_to_string(sidecar_path(&snapshot)) else {
            continue;
        };
        let Ok(sidecar) = serde_json::from_str::<RecoverySidecar>(&json) else {
            continue;
        };
        let bytes = fs::metadata(&snapshot)
            .map(|value| value.len())
            .unwrap_or(0);
        records.push(RecoveryRecord {
            project_path: sidecar.project_path,
            document_name: sidecar.document_name,
            saved_at: sidecar.saved_at,
            snapshot_path: snapshot.to_string_lossy().into_owned(),
            bytes,
        });
    }
    Ok(records)
}

/// Reads one snapshot back through the ordinary project reader, so a corrupt
/// snapshot is rejected by the same checks a corrupt project is.
pub fn read_snapshot(path: &Path) -> Result<LoadedProject, AppError> {
    if path
        .extension()
        .and_then(|value| value.to_str())
        .is_none_or(|value| !value.eq_ignore_ascii_case(RECOVERY_EXTENSION))
    {
        return Err(AppError::ProjectIo(format!(
            "recovery snapshots must use the .{RECOVERY_EXTENSION} extension"
        )));
    }
    // Managed Windows snapshots are canonicalized to a verbatim disk path.
    // Convert that spelling back before the public loader's device-path guard.
    load_project(Path::new(&crate::raw::presentable_path(path)))
}

/// Resolves a renderer-supplied snapshot path inside PhotoForge's own recovery
/// folder. Merely carrying the recovery extension is not enough: a compromised
/// renderer must not be able to use the recovery commands as an arbitrary local
/// file reader or deleter.
fn managed_snapshot_path(path: &Path, directory: &Path) -> Result<PathBuf, AppError> {
    if !path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return Err(AppError::ProjectIo(
            "recovery snapshot paths must be absolute and traversal-free".into(),
        ));
    }
    if path
        .extension()
        .and_then(|value| value.to_str())
        .is_none_or(|value| !value.eq_ignore_ascii_case(RECOVERY_EXTENSION))
    {
        return Err(AppError::ProjectIo(format!(
            "recovery snapshots must use the .{RECOVERY_EXTENSION} extension"
        )));
    }

    let managed_directory = fs::canonicalize(directory).map_err(map_io)?;
    let managed_path = fs::canonicalize(path).map_err(map_io)?;
    let metadata = fs::metadata(&managed_path).map_err(map_io)?;
    if !metadata.is_file() || managed_path.parent() != Some(managed_directory.as_path()) {
        return Err(AppError::ProjectIo(
            "that snapshot is outside PhotoForge's recovery folder".into(),
        ));
    }
    Ok(managed_path)
}

/// Reads a renderer-selected snapshot only after confining it to the managed
/// recovery directory.
pub fn read_managed_snapshot(path: &Path) -> Result<LoadedProject, AppError> {
    let directory = recovery_directory()?;
    let path = managed_snapshot_path(path, &directory)?;
    read_snapshot(&path)
}

/// Removes one snapshot and its sidecar. Used once the user has recovered or
/// dismissed it, and after a successful save.
pub fn discard_snapshot(path: &Path) -> Result<(), AppError> {
    if path
        .extension()
        .and_then(|value| value.to_str())
        .is_none_or(|value| !value.eq_ignore_ascii_case(RECOVERY_EXTENSION))
    {
        return Err(AppError::ProjectIo(
            "that path is not a recovery snapshot".into(),
        ));
    }
    let _ = fs::remove_file(sidecar_path(path));
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(map_io(error)),
    }
}

/// Removes the snapshots that came before this one for the same document of the same
/// session. A session keeps several, and once the newest has been saved or thrown away the
/// rest are out of date; left behind, they were offered at a later start. Other documents,
/// and snapshots whose name does not say which document they hold, are left alone.
fn discard_earlier(snapshot: &Path) {
    let (Some(folder), Some(name), Some(document)) = (
        snapshot.parent(),
        snapshot.file_name(),
        document_of(snapshot),
    ) else {
        return;
    };
    let session = session_of(snapshot);
    // Names begin with the time they were written, so an earlier one sorts first.
    for other in snapshot_files(folder).unwrap_or_default() {
        if other.file_name().is_some_and(|earlier| earlier < name)
            && session_of(&other) == session
            && document_of(&other) == Some(document)
        {
            let _ = discard_snapshot(&other);
        }
    }
}

/// `keep_earlier` is for a snapshot that could not be read: the ones before it are then
/// the only copy of the work.
fn discard_dealt_with(path: &Path, keep_earlier: bool) -> Result<(), AppError> {
    if !keep_earlier {
        discard_earlier(path);
    }
    discard_snapshot(path)
}

/// Deletes a renderer-selected snapshot, and unless told otherwise the earlier ones of the
/// same document, only after confining it to the managed recovery directory.
pub fn discard_managed_snapshot(path: &Path, keep_earlier: bool) -> Result<(), AppError> {
    let directory = recovery_directory()?;
    let path = managed_snapshot_path(path, &directory)?;
    discard_dealt_with(&path, keep_earlier)
}

/// Removes every snapshot, used when the user closes a document cleanly.
pub fn discard_all(directory: Option<&Path>) -> Result<usize, AppError> {
    let folder = match directory {
        Some(directory) => directory.to_path_buf(),
        None => recovery_directory()?,
    };
    let mut removed = 0;
    for snapshot in snapshot_files(&folder)? {
        if discard_snapshot(&snapshot).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::model::fixtures::*;
    use image::Rgba;

    fn image(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba([10, 20, 30, 255]))
    }

    fn document() -> LayerDocument {
        let mut document = LayerDocument::new(8, 8);
        document.layers = vec![pixel_layer("base", 8, 8)];
        document
    }

    fn write(folder: &Path, saved_at: &str, project_path: Option<&str>) -> RecoveryRecord {
        let buffer = image(8, 8);
        let pixels = vec![("pxbase".to_string(), &buffer)];
        write_snapshot(
            &document(),
            &[],
            &pixels,
            project_path,
            "Untitled",
            "0.8.0",
            saved_at,
            Some(folder),
        )
        .unwrap()
    }

    #[test]
    fn a_snapshot_round_trips_through_the_project_reader() {
        let directory = tempfile::tempdir().unwrap();
        let record = write(directory.path(), "2026-09-03T10-00-00Z", None);
        assert!(record.bytes > 0);

        let restored = read_snapshot(Path::new(&record.snapshot_path)).unwrap();
        assert_eq!(restored.document, document());
        assert_eq!(restored.pixels.len(), 1);
    }

    #[test]
    fn snapshots_use_their_own_extension_so_a_project_is_never_confused_for_one() {
        let directory = tempfile::tempdir().unwrap();
        let record = write(directory.path(), "2026-09-03T10-00-00Z", None);
        assert!(record.snapshot_path.ends_with(".photoforge-recovery"));
        assert!(!record.snapshot_path.ends_with(".photoforge"));
    }

    #[test]
    fn reading_and_discarding_reject_paths_that_are_not_snapshots() {
        let directory = tempfile::tempdir().unwrap();
        let stray = directory.path().join("project.photoforge");
        fs::write(&stray, b"not a snapshot").unwrap();
        assert!(read_snapshot(&stray).is_err());
        assert!(discard_snapshot(&stray).is_err());
        // The unrelated file was left alone.
        assert!(stray.is_file());
    }

    #[test]
    fn renderer_paths_are_confined_to_the_managed_recovery_folder() {
        let managed = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let managed_record = write(managed.path(), "2026-09-03T10-00-00Z", None);
        let outside_record = write(outside.path(), "2026-09-03T10-00-01Z", None);

        let accepted =
            managed_snapshot_path(Path::new(&managed_record.snapshot_path), managed.path())
                .unwrap();
        assert_eq!(
            accepted,
            fs::canonicalize(&managed_record.snapshot_path).unwrap()
        );
        assert!(
            managed_snapshot_path(Path::new(&outside_record.snapshot_path), managed.path())
                .is_err()
        );
        assert!(
            managed_snapshot_path(Path::new("relative.photoforge-recovery"), managed.path())
                .is_err()
        );
    }

    #[test]
    fn renderer_paths_reject_nested_and_parent_traversal_spellings() {
        let managed = tempfile::tempdir().unwrap();
        let record = write(managed.path(), "2026-09-03T10-00-00Z", None);
        let nested = managed.path().join("nested");
        fs::create_dir(&nested).unwrap();
        let nested_record = write(&nested, "2026-09-03T10-00-01Z", None);

        assert!(
            managed_snapshot_path(Path::new(&nested_record.snapshot_path), managed.path()).is_err()
        );

        let traversal = nested.join("..").join(
            Path::new(&record.snapshot_path)
                .file_name()
                .expect("snapshot has a file name"),
        );
        assert!(traversal.exists());
        assert!(managed_snapshot_path(&traversal, managed.path()).is_err());
    }

    #[test]
    fn listing_reports_the_recorded_origin_and_name() {
        let directory = tempfile::tempdir().unwrap();
        write(
            directory.path(),
            "2026-09-03T10-00-00Z",
            Some("C:/work/a.photoforge"),
        );
        let records = list_snapshots(Some(directory.path())).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(
            records[0].project_path.as_deref(),
            Some("C:/work/a.photoforge")
        );
        assert_eq!(records[0].document_name, "Untitled");
        assert_eq!(records[0].saved_at, "2026-09-03T10-00-00Z");
    }

    #[test]
    fn an_empty_or_missing_folder_lists_nothing() {
        let directory = tempfile::tempdir().unwrap();
        assert!(list_snapshots(Some(directory.path())).unwrap().is_empty());
        assert!(list_snapshots(Some(&directory.path().join("absent")))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn older_snapshots_are_pruned_to_the_documented_ceiling() {
        let directory = tempfile::tempdir().unwrap();
        for index in 0..(MAX_RECOVERY_SNAPSHOTS + 3) {
            write(
                directory.path(),
                &format!("2026-09-03T10-00-{index:02}Z"),
                None,
            );
        }
        let records = list_snapshots(Some(directory.path())).unwrap();
        assert_eq!(records.len(), MAX_RECOVERY_SNAPSHOTS);
        // Six were written, so the three newest survive and the three oldest go.
        let kept: Vec<&str> = records
            .iter()
            .map(|record| record.saved_at.as_str())
            .collect();
        assert_eq!(
            kept,
            vec![
                "2026-09-03T10-00-03Z",
                "2026-09-03T10-00-04Z",
                "2026-09-03T10-00-05Z"
            ]
        );
    }

    /// Renames a snapshot and its sidecar as if the named session had written them.
    fn as_session(record: &RecoveryRecord, session: &str) -> PathBuf {
        let from = PathBuf::from(&record.snapshot_path);
        let stem = from.file_stem().unwrap().to_str().unwrap();
        let written_at = stem.split_once('~').map_or(stem, |(time, _)| time);
        let suffix = if session.is_empty() {
            String::new()
        } else {
            format!("~{session}")
        };
        let to = from.with_file_name(format!("{written_at}{suffix}.{RECOVERY_EXTENSION}"));
        fs::rename(&from, &to).unwrap();
        fs::rename(sidecar_path(&from), sidecar_path(&to)).unwrap();
        to
    }

    fn saved_times(folder: &Path) -> Vec<String> {
        list_snapshots(Some(folder))
            .unwrap()
            .into_iter()
            .map(|record| record.saved_at)
            .collect()
    }

    #[test]
    fn unrecovered_work_from_another_session_survives_this_sessions_autosaves() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path();
        let crashed = as_session(&write(folder, "2026-09-03T09-00-00Z", None), "crashed");
        let earlier_version = as_session(&write(folder, "2026-09-03T09-30-00Z", None), "");
        for index in 0..(MAX_RECOVERY_SNAPSHOTS + 3) {
            write(folder, &format!("2026-09-03T10-00-{index:02}Z"), None);
        }
        assert!(crashed.exists() && sidecar_path(&crashed).exists());
        assert!(earlier_version.exists());
        assert!(read_snapshot(&crashed).is_ok());
        assert_eq!(saved_times(folder).len(), MAX_RECOVERY_SNAPSHOTS + 2);
    }

    #[test]
    fn other_sessions_keep_only_their_newest_and_only_the_most_recent_of_them() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path();
        for (hour, session) in [("01", "a"), ("02", "b"), ("03", "c")] {
            for minute in ["00", "30"] {
                let time = format!("2026-09-03T{hour}-{minute}-00Z");
                // Written and renamed one at a time, so this session never owns two.
                as_session(&write(folder, &time, None), session);
            }
        }
        write(folder, "2026-09-03T10-00-00Z", None);
        assert_eq!(
            saved_times(folder),
            vec![
                "2026-09-03T02-30-00Z",
                "2026-09-03T03-30-00Z",
                "2026-09-03T10-00-00Z"
            ]
        );
    }

    #[test]
    fn a_recovered_document_keeps_its_name_and_never_a_path() {
        let directory = tempfile::tempdir().unwrap();
        let record = write(directory.path(), "2026-09-03T10-00-00Z", None);
        let snapshot = PathBuf::from(&record.snapshot_path);
        assert_eq!(document_name_of(&snapshot).as_deref(), Some("Untitled"));
        for (stored, shown) in [
            ("C:\\work\\photo.png", Some("photo.png")),
            ("../../elsewhere.png", Some("elsewhere.png")),
            ("   ", None),
        ] {
            let sidecar = RecoverySidecar {
                project_path: None,
                document_name: stored.to_string(),
                saved_at: "2026-09-03T10-00-00Z".to_string(),
            };
            fs::write(
                sidecar_path(&snapshot),
                serde_json::to_vec(&sidecar).unwrap(),
            )
            .unwrap();
            assert_eq!(document_name_of(&snapshot).as_deref(), shown);
        }
    }

    #[test]
    fn a_snapshot_without_a_readable_sidecar_is_skipped_rather_than_guessed_at() {
        let directory = tempfile::tempdir().unwrap();
        let record = write(directory.path(), "2026-09-03T10-00-00Z", None);
        fs::remove_file(sidecar_path(Path::new(&record.snapshot_path))).unwrap();
        assert!(list_snapshots(Some(directory.path())).unwrap().is_empty());
    }

    #[test]
    fn a_corrupt_snapshot_is_rejected_by_the_project_reader() {
        let directory = tempfile::tempdir().unwrap();
        let record = write(directory.path(), "2026-09-03T10-00-00Z", None);
        let path = PathBuf::from(&record.snapshot_path);
        let mut bytes = fs::read(&path).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xff;
        fs::write(&path, bytes).unwrap();
        assert!(read_snapshot(&path).is_err());
    }

    #[test]
    fn discarding_removes_the_snapshot_and_its_sidecar() {
        let directory = tempfile::tempdir().unwrap();
        let record = write(directory.path(), "2026-09-03T10-00-00Z", None);
        let path = PathBuf::from(&record.snapshot_path);
        discard_snapshot(&path).unwrap();
        assert!(!path.exists());
        assert!(!sidecar_path(&path).exists());
        // Discarding again is not an error.
        discard_snapshot(&path).unwrap();
    }

    /// A snapshot as the running app writes it: marked with its document.
    fn write_for(folder: &Path, saved_at: &str, document_key: u64) -> PathBuf {
        let buffer = image(8, 8);
        let pixels = vec![("pxbase".to_string(), &buffer)];
        let bytes =
            encode_project(&document(), &[], &pixels, "0.15.4", saved_at, saved_at).unwrap();
        let record = write_snapshot_bytes(
            bytes,
            None,
            "Untitled",
            saved_at,
            Some(folder),
            Some(document_key),
        )
        .unwrap();
        PathBuf::from(record.snapshot_path)
    }

    #[test]
    fn a_dealt_with_snapshot_takes_the_earlier_ones_of_its_document_with_it() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path();
        let other_document = write_for(folder, "2026-09-03T10-00-00Z", 7);
        let earlier = write_for(folder, "2026-09-03T10-01-00Z", 8);
        let offered = write_for(folder, "2026-09-03T10-02-00Z", 8);

        discard_dealt_with(&offered, false).unwrap();

        assert!(!offered.exists() && !earlier.exists());
        assert!(!sidecar_path(&earlier).exists());
        assert!(other_document.exists() && sidecar_path(&other_document).exists());
        assert_eq!(saved_times(folder), vec!["2026-09-03T10-00-00Z"]);
    }

    #[test]
    fn a_later_snapshot_and_another_sessions_are_never_taken_with_it() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path();
        // Same time order and document number as this session's, but another run wrote it.
        let crashed = write_for(folder, "2026-09-03T09-00-00Z", 8);
        let renamed = crashed.with_file_name(format!(
            "session-2026-09-03T09-00-00Z~crashed~8.{RECOVERY_EXTENSION}"
        ));
        fs::rename(&crashed, &renamed).unwrap();
        fs::rename(sidecar_path(&crashed), sidecar_path(&renamed)).unwrap();
        let dealt_with = write_for(folder, "2026-09-03T10-00-00Z", 8);
        let later = write_for(folder, "2026-09-03T10-01-00Z", 8);

        discard_dealt_with(&dealt_with, false).unwrap();

        assert!(!dealt_with.exists());
        assert!(later.exists());
        assert!(renamed.exists());
    }

    #[test]
    fn an_unreadable_snapshot_is_discarded_alone() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path();
        let earlier = write_for(folder, "2026-09-03T10-00-00Z", 8);
        let broken = write_for(folder, "2026-09-03T10-01-00Z", 8);

        discard_dealt_with(&broken, true).unwrap();

        assert!(!broken.exists());
        assert!(read_snapshot(&earlier).is_ok());
    }

    #[test]
    fn snapshots_that_do_not_name_their_document_are_discarded_one_at_a_time() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path();
        // What 0.15.3 and 0.15.2 wrote: a session and no document, or neither.
        for session in ["crashed", ""] {
            let earlier = as_session(&write(folder, "2026-09-03T08-00-00Z", None), session);
            let offered = as_session(&write(folder, "2026-09-03T09-00-00Z", None), session);
            discard_dealt_with(&offered, false).unwrap();
            assert!(!offered.exists());
            assert!(earlier.exists(), "session {session:?}");
            discard_snapshot(&earlier).unwrap();
        }
    }

    #[test]
    fn a_document_number_in_the_name_does_not_split_its_session() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path();
        for index in 0..(MAX_RECOVERY_SNAPSHOTS + 3) {
            write_for(
                folder,
                &format!("2026-09-03T10-00-{index:02}Z"),
                index as u64,
            );
        }
        assert_eq!(saved_times(folder).len(), MAX_RECOVERY_SNAPSHOTS);
    }

    #[test]
    fn discarding_all_clears_the_folder() {
        let directory = tempfile::tempdir().unwrap();
        for index in 0..2 {
            write(
                directory.path(),
                &format!("2026-09-03T10-00-{index:02}Z"),
                None,
            );
        }
        assert_eq!(discard_all(Some(directory.path())).unwrap(), 2);
        assert!(list_snapshots(Some(directory.path())).unwrap().is_empty());
    }

    #[test]
    fn writing_leaves_no_temporary_files_behind() {
        let directory = tempfile::tempdir().unwrap();
        write(directory.path(), "2026-09-03T10-00-00Z", None);
        let leftovers: Vec<_> = fs::read_dir(directory.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn a_snapshot_never_writes_to_the_project_it_came_from() {
        let directory = tempfile::tempdir().unwrap();
        let project = directory.path().join("original.photoforge");
        fs::write(&project, b"untouched").unwrap();
        write(
            directory.path(),
            "2026-09-03T10-00-00Z",
            Some(project.to_string_lossy().as_ref()),
        );
        assert_eq!(fs::read(&project).unwrap(), b"untouched");
    }
}
