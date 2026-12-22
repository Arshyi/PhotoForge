use serde::ser::{SerializeStruct, Serializer};
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("This file is not a supported PNG, JPEG, or WebP image.")]
    UnsupportedImageFormat,
    #[error("The image appears to be corrupt or incomplete.")]
    CorruptImage,
    #[error("This image is too large to process safely ({pixels} pixels; limit {limit}).")]
    ImageTooLarge { pixels: u64, limit: u64 },
    #[error("PhotoForge could not decode this image.")]
    DecodeFailure,
    #[error("{0}")]
    PsdFile(String),
    /// A file of a kind PhotoForge reads but cannot use as it is (an SVG that is not an SVG, an
    /// OpenEXR file with only deep data): the message says what is wrong with the file, whole.
    #[error("{0}")]
    ForeignFile(String),
    /// The system clipboard could not be used. The message says why, whole.
    #[error("{0}")]
    Clipboard(String),
    #[error("PhotoForge could not process this edit pipeline: {0}")]
    ProcessingFailure(String),
    #[error("PhotoForge could not analyze this image. Try reopening it.")]
    AnalysisFailure,
    #[error("Image analysis is still being prepared. Try the guided request again in a moment.")]
    AnalysisUnavailable,
    #[error("PhotoForge could not match that request to supported deterministic edits. Try a suggested request or name the lighting, color, noise, sharpness, JPEG, or document problem.")]
    PlannerNoMatch,
    #[error("Invalid guided edit plan: {0}")]
    InvalidPlan(String),
    #[error("Planner not installed.")]
    PlannerNotInstalled,
    #[error("Ollama refused the local connection. Start Ollama and try Test Connection again.")]
    OllamaConnectionRefused,
    #[error("The local Ollama request timed out. Increase the timeout or choose a smaller model.")]
    OllamaTimeout,
    #[error("The configured local Ollama host could not be reached. Check the endpoint and local service.")]
    OllamaHostUnreachable,
    #[error("The Ollama endpoint is invalid. Use an explicit local address such as http://127.0.0.1:11434.")]
    InvalidPlannerEndpoint,
    #[error(
        "The selected Ollama model is not installed. Refresh Models and choose an installed model."
    )]
    OllamaModelMissing,
    #[error("Ollama returned malformed JSON or non-UTF-8 data.")]
    OllamaJsonParse,
    #[error("The local Ollama server returned HTTP status {0}.")]
    OllamaHttpStatus(u16),
    #[error("Ollama plan validation failed: {0}")]
    OllamaSchemaValidation(String),
    #[error("The Ollama planning request was cancelled.")]
    PlannerCancellation,
    #[error("The local planner is already handling another request. Cancel it or wait for it to finish.")]
    PlannerBusy,
    #[error("Ollama returned more than the configured {limit} byte response limit.")]
    OllamaResponseTooLarge { limit: u64 },
    #[error("The local Ollama server reported an unsupported planner response version.")]
    UnsupportedPlannerVersion,
    #[error("Restoration engine not installed.")]
    RestorationEngineNotInstalled,
    #[error("Invalid component configuration: {0}")]
    InvalidComponentConfiguration(String),
    #[error("Component initialization timed out.")]
    ComponentInitializationTimeout,
    #[error("Component initialization failed: {0}")]
    ComponentInitializationFailure(String),
    #[error("Invalid plugin manifest: {0}")]
    InvalidPluginManifest(String),
    #[error("Local model discovery failed: {0}")]
    ModelDiscoveryFailure(String),
    #[error("This restoration setting requires too many resources. Choose a smaller radius or tile size.")]
    RestorationResourceLimit,
    #[error("PhotoForge could not export the edited image.")]
    ExportFailure,
    #[error("Invalid edit: {0}")]
    InvalidOperation(String),
    #[error("Choose a valid output path that is different from the original image.")]
    InvalidOutputPath,
    #[error("PhotoForge does not have permission to access that location.")]
    Permission,
    #[error("This image may require more memory than is safely available.")]
    OutOfMemoryRisk,
    #[error("This operation needs an estimated {required} bytes; the memory budget is {limit} bytes. Reduce layers, history, or image dimensions.")]
    ResourceBudget { required: u64, limit: u64 },
    #[error("Open an image before applying edits or exporting.")]
    NoImageOpen,
    #[error("Workflow import failed: {0}")]
    WorkflowImport(String),
    #[error("The settings could not be exported: {0}")]
    SettingsExport(String),
    #[error("Workflow validation failed: {0}")]
    WorkflowValidation(String),
    #[error("Batch processing failed: {0}")]
    BatchFailure(String),
    #[error("Perspective correction failed: {0}")]
    PerspectiveCorrection(String),
    #[error("Histogram generation failed: {0}")]
    HistogramGeneration(String),
    #[error("Metadata parsing failed: {0}")]
    MetadataParsing(String),
    #[error("Crop bounds are invalid: {0}")]
    CropBounds(String),
    #[error("Keyboard shortcut conflict: {0}")]
    ShortcutConflict(String),
    #[error("Workspace loading failed: {0}")]
    WorkspaceLoading(String),
    #[error("Invalid selection mask: {0}")]
    InvalidMask(String),
    #[error("This mask is too large to process safely ({pixels} units; limit {limit}).")]
    MaskTooLarge { pixels: u64, limit: u64 },
    #[error("Mask format version {0} is not supported.")]
    UnsupportedMaskVersion(u32),
    #[error("The mask is {mask_width} x {mask_height}, but this image stage is {image_width} x {image_height}.")]
    MaskDimensionMismatch {
        mask_width: u32,
        mask_height: u32,
        image_width: u32,
        image_height: u32,
    },
    #[error("The selection operation was cancelled.")]
    MaskCancelled,
    #[error("Mask file access failed: {0}")]
    MaskIo(String),
    #[error("Invalid layer document: {0}")]
    InvalidLayerDocument(String),
    #[error("Invalid layer transform: {0}")]
    InvalidLayerTransform(String),
    #[error("Layer document schema version {0} is not supported.")]
    UnsupportedLayerSchema(u32),
    #[error("Two layers share the identifier {0}.")]
    DuplicateLayerId(String),
    #[error("No layer named {0} exists in this document.")]
    LayerNotFound(String),
    #[error(
        "{layer} cannot be moved into {parent} because that would nest a group inside itself."
    )]
    LayerCycle { layer: String, parent: String },
    #[error("This document nests groups {depth} deep; the limit is {limit}.")]
    LayerDepthExceeded { depth: usize, limit: usize },
    #[error("This document contains {count} layers; the limit is {limit}.")]
    TooManyLayers { count: usize, limit: usize },
    #[error("{0} cannot be used as an adjustment layer.")]
    UnsupportedAdjustmentLayer(String),
    #[error("The pixel data for layer buffer {0} is no longer available. Reopen the project.")]
    LayerPixelsMissing(String),
    #[error("{0} is locked. Unlock it before editing.")]
    LayerLocked(String),
    #[error("This is not a valid PhotoForge project file: {0}")]
    ProjectFormat(String),
    #[error("Project format version {0} is newer than this build of PhotoForge supports.")]
    UnsupportedProjectVersion(u32),
    #[error("Project file access failed: {0}")]
    ProjectIo(String),
    #[error("This project declares {bytes} bytes, which exceeds the {limit} byte safety limit.")]
    ProjectTooLarge { bytes: u64, limit: u64 },
    #[error("The render was cancelled.")]
    RenderCancelled,
    #[error("RAW inspection failed: {0}")]
    RawInspection(String),
    #[error("colour development failed: {0}")]
    ColorPipeline(String),
    /// A step of a transaction failed. Nothing the transaction did was kept.
    #[error("Step {step} ({operation}) failed: {reason} Nothing was changed.")]
    Transaction {
        step: usize,
        operation: String,
        reason: String,
    },
    /// The document is not the one a plan was made against.
    #[error("The document changed after this was planned, so nothing was changed.")]
    StaleRevision,
    #[error("There is no operation called {0}.")]
    UnknownOperation(String),
    /// A plugin could not do what it was asked. The document is unchanged.
    #[error("The plugin {plugin} could not finish: {message}")]
    Plugin {
        plugin: String,
        code: String,
        message: String,
    },
    /// A document or command needs a plugin that cannot be used right now.
    #[error("The plugin {plugin} cannot be used: {reason}")]
    PluginUnavailable { plugin: String, reason: String },
}

impl AppError {
    /// A problem with the content of a file the person chose, said to them whole: the first letter
    /// is capitalised so that a message composed as a clause reads as a sentence.
    pub fn foreign_file(message: String) -> Self {
        let mut characters = message.chars();
        let text = match characters.next() {
            Some(first) => first.to_uppercase().chain(characters).collect(),
            None => message,
        };
        Self::ForeignFile(text)
    }

    fn code(&self) -> &'static str {
        match self {
            Self::UnsupportedImageFormat => "unsupported_image_format",
            Self::CorruptImage => "corrupt_image",
            Self::ImageTooLarge { .. } => "image_too_large",
            Self::DecodeFailure => "decode_failure",
            Self::PsdFile(_) => "psd_file",
            Self::ForeignFile(_) => "foreign_file",
            Self::Clipboard(_) => "clipboard",
            Self::ProcessingFailure(_) => "processing_failure",
            Self::AnalysisFailure => "analysis_failure",
            Self::AnalysisUnavailable => "analysis_unavailable",
            Self::PlannerNoMatch => "planner_no_match",
            Self::InvalidPlan(_) => "invalid_plan",
            Self::PlannerNotInstalled => "planner_not_installed",
            Self::OllamaConnectionRefused => "ollama_connection_refused",
            Self::OllamaTimeout => "ollama_timeout",
            Self::OllamaHostUnreachable => "ollama_host_unreachable",
            Self::InvalidPlannerEndpoint => "invalid_planner_endpoint",
            Self::OllamaModelMissing => "ollama_model_missing",
            Self::OllamaJsonParse => "ollama_json_parse_error",
            Self::OllamaHttpStatus(_) => "ollama_http_status",
            Self::OllamaSchemaValidation(_) => "ollama_schema_validation_failure",
            Self::PlannerCancellation => "planner_cancellation",
            Self::PlannerBusy => "planner_busy",
            Self::OllamaResponseTooLarge { .. } => "ollama_response_too_large",
            Self::UnsupportedPlannerVersion => "unsupported_planner_version",
            Self::RestorationEngineNotInstalled => "restoration_engine_not_installed",
            Self::InvalidComponentConfiguration(_) => "invalid_component_configuration",
            Self::ComponentInitializationTimeout => "component_initialization_timeout",
            Self::ComponentInitializationFailure(_) => "component_initialization_failure",
            Self::InvalidPluginManifest(_) => "invalid_plugin_manifest",
            Self::ModelDiscoveryFailure(_) => "model_discovery_failure",
            Self::RestorationResourceLimit => "restoration_resource_limit",
            Self::ExportFailure => "export_failure",
            Self::InvalidOperation(_) => "invalid_operation",
            Self::InvalidOutputPath => "invalid_output_path",
            Self::Permission => "permission_error",
            Self::OutOfMemoryRisk => "out_of_memory_risk",
            Self::ResourceBudget { .. } => "resource_budget",
            Self::NoImageOpen => "no_image_open",
            Self::WorkflowImport(_) => "workflow_import",
            Self::SettingsExport(_) => "settings_export",
            Self::WorkflowValidation(_) => "workflow_validation",
            Self::BatchFailure(_) => "batch_failure",
            Self::PerspectiveCorrection(_) => "perspective_correction",
            Self::HistogramGeneration(_) => "histogram_generation",
            Self::MetadataParsing(_) => "metadata_parsing",
            Self::CropBounds(_) => "crop_bounds",
            Self::ShortcutConflict(_) => "shortcut_conflict",
            Self::WorkspaceLoading(_) => "workspace_loading",
            Self::InvalidMask(_) => "invalid_mask",
            Self::MaskTooLarge { .. } => "mask_too_large",
            Self::UnsupportedMaskVersion(_) => "unsupported_mask_version",
            Self::MaskDimensionMismatch { .. } => "mask_dimension_mismatch",
            Self::MaskCancelled => "mask_cancelled",
            Self::MaskIo(_) => "mask_io",
            Self::InvalidLayerDocument(_) => "invalid_layer_document",
            Self::InvalidLayerTransform(_) => "invalid_layer_transform",
            Self::UnsupportedLayerSchema(_) => "unsupported_layer_schema",
            Self::DuplicateLayerId(_) => "duplicate_layer_id",
            Self::LayerNotFound(_) => "layer_not_found",
            Self::LayerCycle { .. } => "layer_cycle",
            Self::LayerDepthExceeded { .. } => "layer_depth_exceeded",
            Self::TooManyLayers { .. } => "too_many_layers",
            Self::UnsupportedAdjustmentLayer(_) => "unsupported_adjustment_layer",
            Self::LayerPixelsMissing(_) => "layer_pixels_missing",
            Self::LayerLocked(_) => "layer_locked",
            Self::ProjectFormat(_) => "project_format",
            Self::UnsupportedProjectVersion(_) => "unsupported_project_version",
            Self::ProjectIo(_) => "project_io",
            Self::ProjectTooLarge { .. } => "project_too_large",
            Self::RenderCancelled => "render_cancelled",
            Self::RawInspection(_) => "raw_inspection",
            Self::ColorPipeline(_) => "color_pipeline",
            Self::Transaction { .. } => "transaction_failed",
            Self::StaleRevision => "stale_revision",
            Self::UnknownOperation(_) => "unknown_operation",
            Self::Plugin { .. } => "plugin_failed",
            Self::PluginUnavailable { .. } => "plugin_unavailable",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}
