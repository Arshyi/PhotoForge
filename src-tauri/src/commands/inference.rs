//! Model Manager commands.
//!
//! Everything here is an explicit user action on a file the user already has.
//! Nothing downloads, a model runs only when the user asks for it on a layer they
//! chose, and nothing is written outside PhotoForge's own model directory.
use tauri::State;

use super::layers::{session_document_id, LayerPixelsResult};
use crate::application::AppState;
use crate::error::AppError;
use crate::inference::model::{
    Capability, ModelColorSpace, ModelDescriptor, ModelFormat, Normalization, Preprocessing,
};
use crate::inference::run::{self, RunProgress, RunRoom};
use crate::inference::InferenceStatus;
use crate::pixel::PixelBuffer;

/// Reports the runtime, the installed models and the honest state of every
/// capability, including why an unavailable one is unavailable.
#[tauri::command]
pub async fn inference_status(state: State<'_, AppState>) -> Result<InferenceStatus, AppError> {
    Ok(state.models.status())
}

/// What the interface sends to install a model the user picked.
///
/// The file's size, hash and format are not accepted from here: they are read
/// from the file itself during import, so the recorded identity cannot be a
/// claim made by whoever wrote this request.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelImportRequest {
    pub path: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub architecture: String,
    pub capability: Capability,
    pub color_space: ModelColorSpace,
    pub normalization: Normalization,
    #[serde(default)]
    pub preprocessing: Option<Preprocessing>,
    pub input_channels: u32,
    pub output_channels: u32,
    pub scale: u32,
    pub tile_size: u32,
    pub tile_overlap: u32,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub source: String,
}

/// Installs a model from a path the user chose.
#[tauri::command]
pub async fn import_inference_model(
    request: ModelImportRequest,
    state: State<'_, AppState>,
) -> Result<ModelDescriptor, AppError> {
    let path = std::path::PathBuf::from(&request.path);
    let descriptor = ModelDescriptor {
        id: request.id,
        name: request.name,
        version: request.version,
        architecture: request.architecture,
        capability: request.capability,
        // Determined by inspection, not by the request.
        format: ModelFormat::Onnx,
        color_space: request.color_space,
        normalization: request.normalization,
        preprocessing: request.preprocessing,
        input_channels: request.input_channels,
        output_channels: request.output_channels,
        scale: request.scale,
        tile_size: request.tile_size,
        tile_overlap: request.tile_overlap,
        file_bytes: 0,
        sha256: String::new(),
        license: request.license,
        source: request.source,
    };
    // Hashing and copying a model of up to half a gigabyte is blocking work and
    // does not belong on the async executor, which other commands share.
    let models = state.models.clone();
    tauri::async_runtime::spawn_blocking(move || models.import(&path, descriptor))
        .await
        .map_err(|_| AppError::ProcessingFailure("the model import worker stopped".into()))?
}

/// Runs an installed model over one buffer the session holds, off the async
/// executor, and returns the result without registering it anywhere.
///
/// The picture is checked before and after: a run takes long enough for another
/// file to be opened meanwhile, and its result belongs to the picture it came
/// from.
pub(super) async fn run_on_buffer(
    state: &AppState,
    model_id: String,
    pixel_id: &str,
    document_id: u64,
) -> Result<PixelBuffer, AppError> {
    let claim = state.model_run.claim()?;
    let (source, held) = {
        let store = state
            .layers
            .lock()
            .map_err(|_| AppError::ProcessingFailure("layer store is unavailable".into()))?;
        (store.full_typed(pixel_id)?, store.total_bytes())
    };
    require_document(state, document_id)?;
    let models = state.models.clone();
    let output = tauri::async_runtime::spawn_blocking(move || {
        let _job = crate::resources::acquire_job(Some(claim.cancel_flag()))?;
        run::run_on_pixels(
            &models,
            &model_id,
            &source,
            RunRoom::with_held(held),
            claim.cancel_flag(),
            &mut |done, total| claim.report(done, total),
        )
    })
    .await
    .map_err(|_| AppError::ProcessingFailure("the model worker stopped".into()))??;
    require_document(state, document_id)?;
    Ok(output)
}

fn require_document(state: &AppState, document_id: u64) -> Result<(), AppError> {
    if session_document_id(state)? == document_id {
        Ok(())
    } else {
        Err(AppError::InvalidOperation(
            "another picture was opened while the model was running".into(),
        ))
    }
}

/// Runs a model over a layer's pixels and holds the result for a new layer.
#[tauri::command]
pub async fn run_inference_model(
    model_id: String,
    pixel_id: String,
    document_id: u64,
    state: State<'_, AppState>,
) -> Result<LayerPixelsResult, AppError> {
    let output = run_on_buffer(&state, model_id, &pixel_id, document_id).await?;
    let (width, height) = output.dimensions();
    let pixel_id = state
        .layers
        .lock()
        .map_err(|_| AppError::ProcessingFailure("layer store is unavailable".into()))?
        .register_typed(output)?;
    Ok(LayerPixelsResult {
        pixel_id,
        width,
        height,
        filename: None,
        raw: None,
        origin: None,
    })
}

/// How far the run in progress has got.
#[tauri::command]
pub fn inference_run_progress(state: State<'_, AppState>) -> RunProgress {
    state.model_run.progress()
}

/// Stops the run in progress before its next tile. Harmless when there is none.
#[tauri::command]
pub fn cancel_inference_run(state: State<'_, AppState>) {
    state.model_run.cancel();
}

/// Removes an installed model and its file from PhotoForge's model directory.
///
/// Never touches the file the user imported from, and never anything outside
/// that directory.
#[tauri::command]
pub async fn remove_inference_model(
    id: String,
    state: State<'_, AppState>,
) -> Result<InferenceStatus, AppError> {
    let models = state.models.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<InferenceStatus, AppError> {
        models.remove(&id)?;
        Ok(models.status())
    })
    .await
    .map_err(|_| AppError::ProcessingFailure("the model removal worker stopped".into()))?
}
