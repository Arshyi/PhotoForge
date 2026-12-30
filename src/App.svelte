<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import ImageStage from './lib/components/ImageStage.svelte';
  import AnalysisPanel from './lib/components/AnalysisPanel.svelte';
  import ComponentsSettings from './lib/components/ComponentsSettings.svelte';
  import DiagnosticsSettings from './lib/components/DiagnosticsSettings.svelte';
  import ResourceSettings from './lib/components/ResourceSettings.svelte';
  import ModelManager from './lib/components/ModelManager.svelte';
  import ModelRunDialog from './lib/components/ModelRunDialog.svelte';
  import { cancelRun, openModelResult, runModel, runProgress, selectionBlocked, selectionModels } from './lib/inference';
  import type { InferenceModel, InferenceStatus } from './lib/types/editor';
  import GuidedEditPanel from './lib/components/GuidedEditPanel.svelte';
  import LocalAiPrivacy from './lib/components/LocalAiPrivacy.svelte';
  import ProfessionalWorkspace from './lib/components/ProfessionalWorkspace.svelte';
  import RawSourcePanel from './lib/components/RawSourcePanel.svelte';
  import RefineSelectionDialog from './lib/components/RefineSelectionDialog.svelte';
  import { REFINE_SELECTION_DEFAULTS, type RefineSelectionParameters } from './lib/components/refineSelectionDefaults';
  import SelectionWorkspace from './lib/components/SelectionWorkspace.svelte';
  import RestorationPanel from './lib/components/RestorationPanel.svelte';
  import SliderControl from './lib/components/SliderControl.svelte';
  import StatusBar from './lib/components/StatusBar.svelte';
  import ToolButton from './lib/components/ToolButton.svelte';
  import WorkspaceSettings from './lib/components/WorkspaceSettings.svelte';
  import { EditHistory } from './lib/stores/history';
  import {
    retainedHistorySuffix,
    historyEventStacks,
    historyEventForChanges,
    selectionPanelHistoryAvailability,
    type HistoryEvent
  } from './lib/stores/historyTimeline';
  import type {
    EditOperation,
    EditPlan,
    Workflow,
    AnalysisResult,
    ExportResult,
    GuidedSettings,
    ImageQualityAnalysis,
    ImageMetadata,
    OpenImageResult,
    OperationType,
    PreviewResult
    ,ComparisonMode
    ,ExportProfile
    ,ShortcutBinding
  } from './lib/types/editor';
  import { errorMessage, formatBytes } from './lib/utils/format';
  import { closeDecisionLabel, closeOnFailure, decideClose } from './lib/utils/close';
  import {
    defaultGuidedSettings,
    loadGuidedSettings,
    saveGuidedSettings
  } from './lib/utils/guided';
  import {
    baseOperation,
    cloneOperations,
    maskedOperation,
    operationLabels,
    operationSupportsMask,
    operationType,
    presets,
    replaceOperation,
    valueFor
  } from './lib/utils/operations';
  import { loadShortcuts } from './lib/utils/workspace';
  import {
    cancelMaskOperation,
    colorRangeSelection,
    composeSelectionMasks,
    exportMaskFile,
    exportMaskPng,
    getMaskProgress,
    importMaskFile,
    importMaskPng,
    inspectSelectionMask,
    magicWandSelection,
    selectSubject as selectSubjectMask,
    rasterizeSelection,
    remapSelectionMasks,
    refineSelection,
    transformSelection,
    validateMaskSnapshot
  } from './lib/selections/commands';
  import { MaskProgressTracker, type MaskProgressView } from './lib/selections/progress';
  import {
    extractGeometryOperations,
    computeStageDimensions,
    geometryFingerprint,
    geometryOperationsToEditOperations
  } from './lib/selections/geometry';
  import {
    applyGeometryRemap,
    planGeometryRemap,
    validateGeometryRemapResult
  } from './lib/selections/geometryTransactions';
  import {
    createNamedMask,
    createSelectionState,
    deleteNamedMask,
    duplicateNamedMask,
    loadNamedMask,
    MAX_NAMED_MASKS,
    moveNamedMask,
    operationModeFromModifiers,
    renameNamedMask,
    replaceNamedMask,
    SelectionHistory,
    setActiveMask,
    toggleNamedMask
  } from './lib/selections/state';
  import {
    createMaskFile,
    documentSelectionKey,
    legacyDocumentSelectionKey,
    loadSelectionSession,
    saveSelectionSession
  } from './lib/selections/serialization';
  import type {
    MaskOperation,
    MaskResult,
    NamedMask,
    SelectionGesture,
    SelectionShape,
    SelectionState,
    SelectionTool
  } from './lib/selections/types';
  import {
    canReplacePendingGeometry,
    createGeometryCommitToken,
    createWorkspaceMutationGuard,
    geometryCoalesceIntent,
    isGeometryCommitTokenCurrent,
    isMaskIoRequestCurrent,
    isMaskRequestCurrent,
    isWorkspaceMutationGuardCurrent,
    selectionCanvasRectangle,
    workspaceMutationBlocked,
    type GeometryCommitToken,
    type WorkspaceMutationGuard
  } from './lib/selections/workflowGuards';
  import { buildRefineApplyTransaction } from './lib/selections/refineApply';
  import { developRawLayer, isRawPath, metadataRows, verifyRawSource } from './lib/utils/raw';
  import type { ColorExportOptions, OpenRawImageResult, RawDevelopmentParameters, RawLayerSource } from './lib/types/editor';
  import LayersPanel from './lib/components/LayersPanel.svelte';
  import TextPanel from './lib/components/TextPanel.svelte';
  import ShapePanel from './lib/components/ShapePanel.svelte';
  import SemanticCanvas from './lib/components/SemanticCanvas.svelte';
  import OversizedSourceDialog from './lib/components/OversizedSourceDialog.svelte';
  import SmartObjectPanel from './lib/components/SmartObjectPanel.svelte';
  import SmartContentsEditor from './lib/components/SmartContentsEditor.svelte';
  import { sourceDimensions, replaceSmartSourceDocument } from './lib/layers/smart';
  import { inspectSourceOrigin, probeImageSource, rawRegionOnPicture } from './lib/source/commands';
  import PluginManager from './lib/components/PluginManager.svelte';
  import PluginsPanel from './lib/components/PluginsPanel.svelte';
  import PluginFilterDialog from './lib/components/PluginFilterDialog.svelte';
  import PluginCommandDialog from './lib/components/PluginCommandDialog.svelte';
  import CommandPalette from './lib/components/CommandPalette.svelte';
  import { buildCoreCommands, buildMacroCommands, buildPluginCommands } from './lib/commands/core';
  import { listOperations } from './lib/operations/client';
  import type { OperationSpec } from './lib/operations/types';
  import {
    documentPluginStatus,
    listPlugins,
    pluginRememberedValues,
    rememberPluginValues,
    runPluginCommand
  } from './lib/plugins/client';
  import { pluginReferenceKey } from './lib/plugins/requirements';
  import type { CommandDecl, FilterRun, PluginStatus, PluginSummary, RequirementStatus } from './lib/plugins/types';
  import { sourceBackingOf } from './lib/source/backing';
  import { needsDecision, type OpenSelection, type Rect, type SourceAdmission, type SourceOrigin } from './lib/source/types';
  import { convertLayersToSmartObject, updateSmartSource, inspectSmartLinks, relinkSmartSource, importSmartObject, createBlankLayerDocument } from './lib/layers/commands';
  import { createTextLayer, createShapeLayer } from './lib/layers/tree';
  import type { TextContent, ShapeContent, ShapeGeometry } from './lib/layers/types';
  import TransformOverlay from './lib/components/TransformOverlay.svelte';
  import TransformPanel from './lib/components/TransformPanel.svelte';
  import {
    flipTransform,
    nudgeTransform,
    resetTransform,
    sanitizeTransform,
    NUDGE_STEP,
    NUDGE_STEP_LARGE
  } from './lib/layers/transformTool';
  import {
    allowsNativeContextMenu,
    isPageReloadKey,
    resolveShortcut,
    type ShortcutIntent
  } from './lib/utils/shortcuts';
  import AdjustmentLayerDialog from './lib/components/AdjustmentLayerDialog.svelte';
  import { LayerHistory } from './lib/layers/history';
  import { executeLayerWorkflow } from './lib/layers/workflowExecution';
  import { applyTransaction, exportMacroFile, importMacroFile, planTransaction } from './lib/operations/client';
  import type { Origin as OperationOrigin, StepReport, TransactionRequest, TransactionResult } from './lib/operations/types';
  import AutomationDialog from './lib/components/AutomationDialog.svelte';
  import { loadMacros, macroDocument, newMacro, parseMacroDocument, saveMacros, toCalls, type Macro } from './lib/automation/macros';
  import { recorder, selectorFor, type RecorderState } from './lib/automation/recorder';
  import { mergeSafetyProblem } from './lib/layers/mergeSafety';
  import type { LayerWorkflowStep } from './lib/layers/workflow';
  import { ThumbnailCache, thumbnailKey } from './lib/layers/thumbnails';
  import { adjustmentDefinitions, definitionFor } from './lib/layers/adjustments';
  // The tree functions that remain here build or preview a document locally (a new document, a
  // text or shape being drawn, a gesture in progress). The Layers panel's own edits — move, group,
  // delete, duplicate, flags, masks, adjustments — are made by the engine; see `runPanelPlan`.
  import {
    activeLayer as activeLayerOf,
    childrenOf,
    createDocument,
    createPixelLayer,
    duplicateSmartObjectIndependent,
    eachLayer,
    findLayer,
    insertLayer,
    isSimpleDocument,
    parentOf,
    pathTo,
    timestamp,
    updateLayer,
    validateDocument
  } from './lib/layers/tree';
  import * as panel from './lib/layers/panelOps';
  import {
    exportPsdDocument,
    exportSentence,
    importPsdDocument,
    importSentence,
    isPhotoshopPath,
    type PsdExportReport,
    type PsdImportReport
  } from './lib/layers/psd';
  import {
    exportSvgDocument,
    importSvgDocument,
    isSvgPath,
    svgExportSentence,
    svgImportSentence,
    type SvgExportReport,
    type SvgImportReport
  } from './lib/layers/svg';
  import {
    copySentence,
    copyToClipboard,
    openClipboardImage,
    pasteClipboardImage,
    pasteSentence
  } from './lib/layers/clipboard';
  import {
    exportExrDocument,
    exrExportSentence,
    exrImportSentence,
    importExrDocument,
    isExrPath,
    type ExrExportReport,
    type ExrImportReport
  } from './lib/layers/exr';
  import {
    importTiffDocument,
    isTiffPath,
    tiffImportSentence,
    type TiffImportReport
  } from './lib/layers/tiff';
  import PsdImportReportDialog from './lib/components/PsdImportReport.svelte';
  import {
    describeSource,
    metadataSentence,
    METADATA_POLICIES,
    metadataPolicy,
    policyHint
  } from './lib/metadata';
  import { shareUnchanged } from './lib/layers/sharing';
  import {
    applyOperationsToLayer,
    discardRecoverySnapshot,
    exportLayerComposite,
    listRecoverySnapshots,
    restoreRecoverySnapshot,
    writeRecoverySnapshot,
    flattenLayerDocument,
    importLayerImage,
    layerMaskFromSelection,
    loadLayerProject,
    mergeLayerPixels,
    rasterizeLayerTransform,
    renderLayerComposite,
    renderLayerThumbnail,
    retainLayerPixels,
    planLayerWorkflowSteps,
    saveLayerProject,
    selectionFromLayerMask
  } from './lib/layers/commands';
  import type {
    AdjustmentTarget,
    BlendMode,
    EditTarget,
    Layer,
    LayerDocument,
    LayerPanelAction,
    LayerTransform
  } from './lib/layers/types';

  const history = new EditHistory();
  let semanticTool: 'none' | 'text' | 'rectangle' | 'ellipse' | 'line' | 'polygon' | 'star' = 'none';
  let textEdit: { id: string; content: TextContent; layer: Layer; isNew: boolean } | null = null;
  let smartEditing: { sourceId: string; document: LayerDocument; revision: number } | null = null;
  let smartLinkStatuses: import('./lib/layers/types').SmartLinkStatus[] = [];
  const selectionHistory = new SelectionHistory();
  const layerHistory = new LayerHistory();
  const thumbnailCache = new ThumbnailCache();
  let operations: EditOperation[] = [];
  let metadata: ImageMetadata | null = null;
  let originalUrl: string | null = null;
  let previewUrl: string | null = null;
  let zoom = 100;
  let comparison = false;
  let comparisonPosition = 50;
  let comparisonMode: ComparisonMode = 'swipe';
  let gridOverlay = false;
  let crosshair = false;
  let processing = false;
  let previewCurrent = true;
  let processingTime = 0;
  let requestId = 0;
  let documentId = 0;
  let analysisRequestId = 0;
  let analysis: ImageQualityAnalysis | null = null;
  let analyzing = false;
  let activeOpenRequest = 0;
  let renderTimer: ReturnType<typeof setTimeout> | undefined;
  let renderInFlight = false;
  let previewQueued = false;
  let opening = false;
  let exporting = false;
  let settingsOpen = false;
  /** The installed models, for the tools outside Settings that use one. */
  let inferenceStatus: InferenceStatus | null = null;
  let settingsPage: 'general' | 'workspace' | 'memory' | 'components' | 'diagnostics' | 'privacy' = 'general';
  let newDocumentOpen = false;
  /**
   * A source too large to open whole, awaiting the user's choice of what to do.
   * Probed before anything about the current document is touched, so cancelling
   * leaves it exactly as it was.
   */
  let sourceDialog: SourceAdmission | null = null;
  // Plugins, the command palette, and what a document needs from them.
  let pluginStatus: PluginStatus | null = null;
  let pluginsOpen = false;
  let paletteOpen = false;
  let filterDialogOpen = false;
  // Automation: the saved macros, the editor, and a recording in progress.
  let automationOpen = false;
  let macros: Macro[] = loadMacros();
  let macroNotices: string[] = [];
  let macroSelectedId: string | null = null;
  let recording: RecorderState = recorder.snapshot;
  onMount(() => recorder.subscribe((state) => (recording = state)));
  let commandDialog: { plugin: PluginSummary; command: CommandDecl; remembered: Record<string, number> } | null = null;
  let operationSpecs: OperationSpec[] = [];
  let pluginRequirements: RequirementStatus[] = [];
  let pluginRequirementsKey = '';
  let pluginRequirementsRequest = 0;
  $: pluginsInstalled = pluginStatus?.plugins ?? [];
  $: unavailablePlugins = pluginRequirements.filter((status) => status.availability.kind !== 'available');
  $: missingPluginLayers = Object.fromEntries(
    unavailablePlugins.flatMap((status) => status.layerIds.map((id) => [id, status.message]))
  );
  $: pluginModalOpen = pluginsOpen || paletteOpen || filterDialogOpen || automationOpen || Boolean(commandDialog);
  $: runnableFilters = pluginsInstalled.filter(
    (plugin) =>
      plugin.availability.kind === 'available' &&
      plugin.granted.includes('filter.pixels') &&
      (plugin.manifest?.filters?.length ?? 0) > 0
  );
  /** Set when the dialog was opened by "Change Source Region", with the region to start from. */
  let sourceDialogChange: { initial: Rect | null } | null = null;
  $: sourceBacking = sourceBackingOf(layerDocument);
  /** Appended to the "opened" message when an image that opens whole will use much of the budget. */
  let highMemoryNote = '';
  /**
   * Which close confirmation is on screen, if any.
   *
   * Tauri vetoes the window close as soon as the frontend registers a
   * close-requested listener and hands the decision entirely to us, so the
   * confirmation has to be in-app. A native dialog raised from inside the close
   * handler could fail to surface, and then the close button would silently do
   * nothing and there would be no way out but Task Manager.
   */
  let closePrompt: 'dirty' | 'busy' | null = null;
  /**
   * The in-page question "discard the unsaved changes?", while it is on screen: the function that
   * takes the answer. It is in the page because the page's own `confirm` cannot be used: in the
   * packaged app Tauri's dialog plugin replaces it with a function that returns a Promise (always
   * truthy), and this window is not permitted that plugin command. A guard written as
   * `if (!confirm(...)) return` therefore never stopped anything, and unsaved work was replaced
   * with no question asked (found by running the packaged window; no unit test could see it).
   */
  let discardPrompt: ((discard: boolean) => void) | null = null;
  /** Whether a close has already been refused because an operation was busy. */
  let closeWarned = false;
  let newDocumentWidth = 1920;
  let newDocumentHeight = 1080;
  let componentConfigurationRevision = 0;
  let guidedSettings: GuidedSettings = { ...defaultGuidedSettings };
  let toast = '';
  let toastKind: 'error' | 'success' = 'success';
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  let settingsCloseButton: HTMLButtonElement;
  let settingsDialog: HTMLDialogElement;
  let canUndo = false;
  let canRedo = false;
  let exportProfile: ExportProfile = 'lossless';
  let outputColorSpace: ColorExportOptions['colorSpace'] = 'srgb';
  let outputBitDepth: 8 | 16 = 16;
  let outputDither = false;
  let shortcuts: ShortcutBinding[] = [];
  let selectionState: SelectionState = createSelectionState();
  let selectionBusy = false;
  let maskRequestId = 0;
  let cancelledMaskRequestId = 0;
  const maskProgressTracker = new MaskProgressTracker();
  let maskProgress: MaskProgressView | null = null;
  let maskProgressTimer: ReturnType<typeof setTimeout> | undefined;
  let historyEvents: HistoryEvent[] = [];
  let redoEvents: HistoryEvent[] = [];
  let selectionPersistenceWarningShown = false;
  let refineOriginalMask: SelectionState['activeMask'] = null;
  let refinePreviewMask: SelectionState['activeMask'] = null;
  let refinePreviewDiagnostics: SelectionState['activeDiagnostics'] = null;
  let refineParameters: RefineSelectionParameters = { ...REFINE_SELECTION_DEFAULTS };
  let refineBusy = false;
  let refineError = '';
  let refineTimer: ReturnType<typeof setTimeout> | undefined;
  let refineSourceGuard: WorkspaceMutationGuard | null = null;
  let geometryTransactionRunning = false;
  let activeGeometryCoalesceKey: string | undefined;
  let geometryCommitGeneration = 0;
  type PendingGeometryCommit = {
    operations: EditOperation[];
    coalesceKey?: string;
    coalesceWithActive: boolean;
    sourceWidth: number;
    sourceHeight: number;
    token: GeometryCommitToken;
  };
  let pendingGeometryCommit: PendingGeometryCommit | null = null;
  let geometryCommitTimer: ReturnType<typeof setTimeout> | undefined;

  let layerDocument: LayerDocument | null = null;
  /** The RAW file behind the open document, when it came from one. */
  let rawSource: RawLayerSource | null = null;
  /** What developing it produced, for the metadata panel. */
  let rawDevelopment: OpenRawImageResult | null = null;
  let layerThumbnails: Record<string, string> = {};
  let editTarget: EditTarget = 'layer';
  let adjustmentTarget: AdjustmentTarget = 'document';
  let layerBusy = false;
  /** The local model running now, for its progress dialog. */
  let modelRun: { name: string; tilesDone: number; tilesTotal: number; cancelling: boolean } | null = null;
  /**
   * How many Layers-panel edits are with the engine right now. Panel edits queue behind one another
   * (a quick second click is applied after the first, not refused); every other kind of change
   * waits until they have finished.
   */
  /** The report of the Photoshop document just opened, while it is being read. */
  let psdReport: {
    report:
      | PsdImportReport
      | PsdExportReport
      | SvgExportReport
      | SvgImportReport
      | ExrImportReport
      | ExrExportReport
      | TiffImportReport;
    fileName: string;
    mode: 'import' | 'export';
  } | null = null;
  let engineInFlight = 0;
  let engineChain: Promise<unknown> = Promise.resolve();
  /**
   * A gesture's proposed change to one layer (an opacity drag, an adjustment slider). It is drawn
   * while the gesture lasts and never enters history; the engine's answer replaces it.
   */
  let layerPreview: { layerId: string; apply: (layer: Layer) => Layer } | null = null;
  let gestureTimer: ReturnType<typeof setTimeout> | null = null;
  let pendingGesture: (() => Promise<unknown>) | null = null;
  /** How long a gesture may pause before what it proposed is committed. */
  const GESTURE_SETTLE_MS = 400;
  let thumbnailGeneration = 0;
  let projectPath: string | null = null;
  let projectDirty = false;
  let projectCreatedAt = '';
  let adjustmentDraft: import('./lib/types/editor').BaseEditOperation | null = null;
  let adjustmentMode: 'create' | 'edit' = 'create';
  let adjustmentLayerId: string | null = null;
  let recoveryTimer: ReturnType<typeof setInterval> | undefined;
  let recoveryOffer: import('./lib/layers/commands').RecoveryRecord | null = null;
  let recoveryBusy = false;
  /** Layers selected alongside the active one, for grouping several at once. */
  let selectedLayerIds: string[] = [];
  /** Whether the on-canvas transform box is showing. */
  let transformActive = false;
  let transformAspectLocked = true;
  /**
   * The transform a drag is currently proposing.
   *
   * Pointer moves only update this, so the canvas follows the drag while the
   * undo stack stays untouched; the gesture is committed once on release.
   */
  let transformPreview: { layerId: string; transform: LayerTransform } | null = null;
  /**
   * Bumped by every committed layer change, so an asynchronous layer command
   * can tell that the document moved on beneath it and refuse to apply a result
   * computed against a document that no longer exists.
   */
  let layerRevision = 0;
  let originalPixelId: string | null = null;
  let recoveryPaths = new Set<string>();
  let unreadableRecoveryPath: string | null = null;

  $: comparisonUsesSplitView = comparison && (comparisonMode === 'split' || valueFor(operations, 'rotate', 0) % 360 !== 0);
  $: selectionCanvasWidth = selectionState.canvasWidth || metadata?.width || 0;
  $: selectionCanvasHeight = selectionState.canvasHeight || metadata?.height || 0;
  $: selectionPanelHistory = selectionPanelHistoryAvailability(historyEvents, redoEvents);
  $: geometryMutationBusy = geometryTransactionRunning || Boolean(pendingGeometryCommit);
  $: fileMutationBusy = opening || exporting || layerBusy || recoveryBusy || engineInFlight > 0;
  $: subjectModels = selectionModels(inferenceStatus);
  $: subjectBlocked = selectionBlocked(inferenceStatus);
  $: modelRunBlocked = !layerDocument
    ? 'Open a picture first.'
    : activeLayerOf(layerDocument)?.content.type !== 'pixel'
      ? 'Select a pixel layer first.'
      : '';
  // Once nothing is busy, a later close request deserves its own warning
  // rather than inheriting permission from an operation that has since ended.
  $: if (!fileMutationBusy && closeWarned) closeWarned = false;
  // A document that is still one plain full-canvas layer keeps using the
  // original render and export path, so ordinary photo editing behaves exactly
  // as it did before layers existed.
  $: selectedLayer = layerDocument ? activeLayerOf(layerDocument) : null;
  // Only unlocked pixel layers can be transformed: a group owns no pixels and an
  // adjustment layer already covers the whole canvas.
  $: transformableLayer =
    selectedLayer && !['group', 'adjustment'].includes(selectedLayer.content.type) && !selectedLayer.locked
      ? selectedLayer
      : null;
  $: transformSize = transformableLayer && layerDocument ? sourceDimensions(transformableLayer, layerDocument) : null;
  // The box follows a drag from the preview; everything else reads the committed
  // transform, so a cancelled gesture leaves nothing behind.
  $: displayedTransform =
    transformPreview && transformableLayer && transformPreview.layerId === transformableLayer.id
      ? transformPreview.transform
      : (transformableLayer?.transform ?? null);
  // Closing the box whenever its layer stops being transformable keeps handles
  // from lingering over a group, a locked layer, or a closed document.
  $: if (transformActive && !transformableLayer) {
    transformActive = false;
    transformPreview = null;
  }
  $: hasActiveSelection = Boolean(selectionState.activeMask);
  $: documentTitle = projectPath
    ? projectPath.split(/[\\/]/).pop() ?? 'Project'
    : metadata?.filename ?? '';

  onMount(() => {
    guidedSettings = loadGuidedSettings();
    shortcuts = loadShortcuts();
    void checkForRecovery();
    startRecoveryTimer();
    exportProfile = (localStorage.getItem('photoforge.lastExportProfile') as ExportProfile | null) ?? 'lossless';
    let unlisten: (() => void) | undefined;
    let unlistenClose: (() => void) | undefined;
    const persistBeforeClose = (event: BeforeUnloadEvent) => {
      persistSelectionState();
      if (projectDirty || layerBusy || recoveryBusy || exporting || engineInFlight > 0) {
        event.preventDefault();
        event.returnValue = '';
      }
    };
    // Tauri prevents the close itself the moment this listener is registered
    // and closes the window only if this handler declines to prevent it. This
    // handler is therefore the sole authority on whether PhotoForge can be
    // quit, and every path out of it must either close the window or leave a
    // visible way to. Anything else is a close button that does nothing.
    getCurrentWindow().onCloseRequested((event) => {
      let decision = closeOnFailure;
      let decisionFailed = false;
      try {
        decision = decideClose({
          busy: layerBusy || recoveryBusy || exporting || opening || engineInFlight > 0,
          dirty: projectDirty,
          alreadyWarned: closeWarned
        });
      } catch {
        // Already `closeOnFailure`. Working out whether to warn about unsaved
        // changes is not worth trapping the user in the application for.
        decisionFailed = true;
      }
      // Said to the local close log (what the page decided), so that a window that stays open
      // can be told apart from a page that never answered. Fire and forget: it must not delay or
      // change the decision.
      void invoke('note_close_decision', {
        decision: decisionFailed ? 'failed' : closeDecisionLabel(decision)
      }).catch(() => undefined);
      if (decision.action === 'close') return;
      if (decision.prompt === 'busy') closeWarned = true;
      event.preventDefault();
      closePrompt = decision.prompt;
    }).then((cleanup) => (unlistenClose = cleanup)).catch(() => undefined);
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === 'drop' && event.payload.paths[0]) {
          if (modelRun) notify('A model is running. Wait for it or cancel it first.', 'error');
          else void loadPath(event.payload.paths[0]);
        }
      })
      .then((cleanup) => (unlisten = cleanup))
      .catch(() => undefined);

    void refreshPlugins();
    void invoke<InferenceStatus>('inference_status')
      .then((status) => (inferenceStatus = status))
      .catch(() => undefined);

    const handleKeys = (event: KeyboardEvent) => {
      // A running model owns the keyboard: Escape cancels it, nothing else runs.
      if (modelRun) {
        if (event.key === 'Escape') cancelModelRun();
        event.preventDefault();
        return;
      }
      // The discard question owns the keyboard: Escape keeps the work, nothing else runs.
      if (discardPrompt) {
        if (event.key === 'Escape') {
          event.preventDefault();
          answerDiscard(false);
        }
        return;
      }
      const intent = resolveShortcut(
        {
          key: event.key,
          ctrlKey: event.ctrlKey,
          metaKey: event.metaKey,
          shiftKey: event.shiftKey,
          altKey: event.altKey,
          target: event.target
        },
        {
          hasImage: Boolean(metadata),
          hasLayers: Boolean(layerDocument),
          hasActiveLayer: Boolean(layerDocument?.activeLayerId),
          transformActive,
          selectionBusy,
          selectionTool: selectionState.tool,
          settingsOpen,
          // The Refine Selection dialog owns the keyboard while it is open.
          modalOpen: Boolean(refineOriginalMask || textEdit || smartEditing || newDocumentOpen || sourceDialog || pluginModalOpen || psdReport),
          bindings: shortcuts
        }
      );
      if (!intent) return;
      // Ctrl+C with some text selected on the page copies that text, as the person expects; only
      // with nothing selected is it a copy of the picture.
      if (intent.type === 'clipboard' && intent.action !== 'paste' && pageTextIsSelected()) return;
      event.preventDefault();
      runShortcut(intent);
    };
    // The host's own accelerators are on in the packaged window: F5 and Ctrl+R reload the page,
    // and with it the open document and everything unsaved in it, with no question asked (found by
    // pressing F5 there; the page's `beforeunload` raised no dialog). Cancelled before the host
    // sees them, in the capture phase so that nothing below can let one through. The page's own
    // handlers still run: Ctrl+Shift+R is also a layer shortcut.
    const blockReload = (event: KeyboardEvent) => {
      if (isPageReloadKey(event)) event.preventDefault();
    };
    // The host's own right-click menu (Back, Refresh, Save as, Print) is only for text fields.
    const blockHostMenu = (event: MouseEvent) => {
      if (!allowsNativeContextMenu(event.target)) event.preventDefault();
    };
    window.addEventListener('keydown', blockReload, true);
    window.addEventListener('contextmenu', blockHostMenu, true);
    window.addEventListener('keydown', handleKeys);
    window.addEventListener('beforeunload', persistBeforeClose);

    return () => {
      unlisten?.();
      unlistenClose?.();
      window.removeEventListener('keydown', blockReload, true);
      window.removeEventListener('contextmenu', blockHostMenu, true);
      window.removeEventListener('keydown', handleKeys);
      window.removeEventListener('beforeunload', persistBeforeClose);
      if (renderTimer) clearTimeout(renderTimer);
      if (recoveryTimer) clearInterval(recoveryTimer);
      if (toastTimer) clearTimeout(toastTimer);
      if (maskProgressTimer) clearTimeout(maskProgressTimer);
      if (refineTimer) clearTimeout(refineTimer);
      invalidateGeometryCommits();
      maskProgressTracker.reset();
      previewQueued = false;
      analysisRequestId += 1;
    };
  });

  /**
   * Carries out one resolved shortcut.
   *
   * Split out from the listener so the decision (which key means what, and when
   * a key belongs to a text field instead) is testable on its own in
   * `utils/shortcuts`, and this function only has to do as it is told.
   */
  function runShortcut(intent: ShortcutIntent) {
    switch (intent.type) {
      case 'close_settings':
        closeSettings();
        return;
      case 'command_palette':
        paletteOpen = true;
        return;
      case 'layer':
        if (intent.action === 'new') void createLayer('pixel');
        else void handleLayerAction(intent.action);
        return;
      case 'transform':
        if (intent.action === 'toggle') toggleTransformMode();
        else if (intent.action === 'reset') void handleLayerAction('reset_transform');
        else void handleLayerAction(intent.action);
        return;
      case 'transform_nudge': {
        const step = intent.large ? NUDGE_STEP_LARGE : NUDGE_STEP;
        const deltas = {
          left: [-step, 0],
          right: [step, 0],
          up: [0, -step],
          down: [0, step]
        } as const;
        const [dx, dy] = deltas[intent.direction];
        nudgeActiveLayer(dx, dy);
        return;
      }
      case 'transform_cancel':
        cancelTransformGesture();
        transformActive = false;
        return;
      case 'transform_commit':
        transformActive = false;
        return;
      case 'clipboard':
        if (intent.action === 'paste') void pasteFromClipboard();
        else void copyPicture(intent.action === 'copy_merged');
        return;
      case 'mask':
        void applyMaskOperation(
          intent.action === 'select_all'
            ? { type: 'select_all' }
            : intent.action === 'deselect'
              ? { type: 'deselect' }
              : { type: 'invert' }
        );
        return;
      case 'overlay_visibility':
        commitSelectionState({
          ...selectionState,
          overlay: { ...selectionState.overlay, visible: !selectionState.overlay.visible }
        });
        return;
      case 'tool':
        setSelectionTool(intent.tool);
        return;
      case 'cancel_mask_operation':
        void cancelCurrentMaskOperation();
        return;
      case 'binding':
        runBinding(intent.action);
        return;
    }
  }

  /** Whether some text is selected on the page (a toast, a report line, a field's content). */
  function pageTextIsSelected(): boolean {
    try {
      return (window.getSelection()?.toString() ?? '').length > 0;
    } catch {
      return false;
    }
  }

  function runBinding(action: string) {
    if (action === 'Open image') void chooseImage();
    else if (action === 'Export image') void exportImage();
    else if (action === 'Undo') undo();
    else if (action === 'Redo') redo();
    else if (action === 'Compare') comparison = !comparison;
    else if (action === 'Zoom in') zoom = Math.min(1600, zoom + (zoom >= 400 ? 100 : 25));
    else if (action === 'Zoom out') zoom = Math.max(25, zoom - (zoom > 400 ? 100 : 25));
    else if (action === 'Pixel inspector') crosshair = !crosshair;
    else if (action === 'Crop' || action === 'Straighten') gridOverlay = true;
  }

  function notify(message: string, kind: 'error' | 'success' = 'success') {
    toast = message;
    toastKind = kind;
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = ''), 4200);
  }

  async function chooseImage() {
    if (!allowWorkspaceMutation()) return;
    cancelTransformGesture();
    let chosen: string | null = null;
    opening = true;
    try {
      const path = await open({
        multiple: false,
        directory: false,
        title: 'Open a photo',
        filters: [
          { name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp', 'tif', 'tiff', 'dng'] },
          { name: 'TIFF (opened as a document)', extensions: ['tif', 'tiff'] },
          { name: 'Photoshop (PSD, PSB)', extensions: ['psd', 'psb'] },
          { name: 'SVG (opened as shape layers)', extensions: ['svg'] },
          { name: 'OpenEXR (scene-linear, opened as layers)', extensions: ['exr'] },
          { name: 'Camera RAW (DNG)', extensions: ['dng'] }
        ]
      });
      if (typeof path === 'string') chosen = path;
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      opening = false;
    }
    if (chosen) await loadPath(chosen);
  }

  async function openNewDocument() {
    if (!allowWorkspaceMutation()) return;
    newDocumentOpen = true;
    await tick();
    document.querySelector<HTMLInputElement>('#new-document-width')?.focus();
  }

  function closeNewDocument() {
    if (opening) return;
    newDocumentOpen = false;
  }

  async function createNewDocument() {
    if (!allowWorkspaceMutation()) return;
    const width = Math.floor(Number(newDocumentWidth));
    const height = Math.floor(Number(newDocumentHeight));
    if (!Number.isSafeInteger(width) || !Number.isSafeInteger(height) || width < 1 || height < 1) {
      notify('Canvas width and height must be positive whole numbers.', 'error');
      return;
    }
    if (!(await confirmDiscardChanges()) || !allowWorkspaceMutation()) return;
    newDocumentOpen = false;
    cancelTransformGesture();
    persistSelectionState();
    closeRefineState();
    invalidateGeometryCommits();
    const ownRequest = ++requestId;
    activeOpenRequest = ownRequest;
    opening = true;
    processing = true;
    previewCurrent = false;
    previewQueued = false;
    if (renderTimer) clearTimeout(renderTimer);
    try {
      const result = await createBlankLayerDocument(width, height, ownRequest);
      if (!result.isCurrent || activeOpenRequest !== ownRequest) return;
      rawSource = null;
      rawDevelopment = null;
      installProject(result, null);
      projectDirty = true;
      notify(`Created a ${width} × ${height} blank document`);
    } catch (error) {
      if (activeOpenRequest === ownRequest) notify(errorMessage(error), 'error');
    } finally {
      if (activeOpenRequest === ownRequest) {
        opening = false;
        processing = renderInFlight;
      }
    }
  }

  // ---- plugins -----------------------------------------------------------------

  async function refreshPlugins() {
    try {
      const result = await listPlugins();
      // Normalised, so a backend that answers with less than expected shows an empty
      // list, not an error in the middle of start-up.
      pluginStatus = {
        runtimeAvailable: Boolean(result?.runtimeAvailable),
        pluginFolder: result?.pluginFolder ?? '',
        warning: result?.warning ?? null,
        plugins: Array.isArray(result?.plugins) ? result.plugins : []
      };
    } catch {
      pluginStatus = { runtimeAvailable: false, pluginFolder: '', warning: null, plugins: [] };
    }
  }

  /** Asks the backend what the open document needs from plugins, only if it uses any. */
  async function refreshPluginRequirements(force = false) {
    const key = pluginReferenceKey(layerDocument, operations);
    if (!force && key === pluginRequirementsKey) return;
    pluginRequirementsKey = key;
    if (!key) {
      pluginRequirements = [];
      return;
    }
    const own = ++pluginRequirementsRequest;
    try {
      const statuses = await documentPluginStatus(layerDocument, cloneOperations(operations));
      if (own === pluginRequirementsRequest) pluginRequirements = Array.isArray(statuses) ? statuses : [];
    } catch {
      if (own === pluginRequirementsRequest) pluginRequirements = [];
    }
  }

  $: void pluginReferenceKey(layerDocument, operations), void refreshPluginRequirements();

  /** The set of plugins, or what they may do, has changed. */
  async function pluginsChanged() {
    await refreshPlugins();
    await refreshPluginRequirements(true);
    // What the preview shows depends on which plugins are available.
    schedulePreview();
    void refreshThumbnails();
  }

  async function ensureOperationSpecs() {
    if (operationSpecs.length) return;
    try {
      const specs = await listOperations();
      // A macro, a plugin or a planner may not issue what only a person placing a file may.
      operationSpecs = Array.isArray(specs) ? specs.filter((spec) => !spec.userOnly) : [];
    } catch {
      operationSpecs = [];
    }
  }

  async function runPluginFilter(run: FilterRun) {
    const document = requireLayerDocument();
    if (!document || layerBusy) return;
    filterDialogOpen = false;
    const manifestName = pluginsInstalled.find((plugin) => plugin.id === run.plugin)?.manifest?.name ?? run.plugin;
    const title =
      pluginsInstalled.find((plugin) => plugin.id === run.plugin)?.manifest?.filters?.find((f) => f.id === run.filter)?.title ??
      run.filter;
    const label = run.mode === 'adjustment' ? `${title} adjustment layer` : `${title} on layer`;
    layerBusy = true;
    const revision = layerRevision;
    try {
      const result = await applyTransaction({
        document,
        label,
        steps: [
          run.mode === 'adjustment'
            ? { op: 'core.plugin.add_adjustment', params: { plugin: run.plugin, filter: run.filter, parameters: run.values } }
            : {
                op: 'core.plugin.apply_filter',
                params: { selector: { type: 'active' }, plugin: run.plugin, filter: run.filter, parameters: run.values }
              }
        ],
        origin: 'user'
      });
      if (revision !== layerRevision) return;
      if (commitLayers(result.document, label)) {
        notify(`${manifestName}: ${title} applied.`);
        void rememberPluginValues(run.plugin, `filter:${run.filter}`, run.values).catch(() => undefined);
      }
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      layerBusy = false;
    }
  }

  /** Starts a plugin's command: straight away if it has no parameters, else by asking for them. */
  async function startPluginCommand(plugin: PluginSummary, commandId: string) {
    const declared = plugin.manifest?.commands?.find((command) => command.id === commandId);
    if (!declared) return;
    await ensureOperationSpecs();
    if ((declared.parameters?.length ?? 0) === 0) {
      await runPluginCommandNow(plugin, commandId, {});
      return;
    }
    let remembered: Record<string, number> = {};
    try {
      remembered = await pluginRememberedValues(plugin.id, `command:${commandId}`);
    } catch {
      remembered = {};
    }
    commandDialog = { plugin, command: declared, remembered };
  }

  async function runPluginCommandNow(plugin: PluginSummary, commandId: string, values: Record<string, number>) {
    const document = requireLayerDocument();
    if (!document || layerBusy) return;
    commandDialog = null;
    layerBusy = true;
    const revision = layerRevision;
    try {
      const result = await runPluginCommand({ plugin: plugin.id, command: commandId, values, document });
      if (revision !== layerRevision) return;
      if (commitLayers(result.document, result.label)) notify(`${plugin.manifest?.name ?? plugin.id}: ${result.label}.`);
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      layerBusy = false;
    }
  }

  async function openAutomationEditor(selectId: string | null = null, notices: string[] = []) {
    await ensureOperationSpecs();
    macroSelectedId = selectId;
    macroNotices = notices;
    automationOpen = true;
  }

  function persistMacros(next: Macro[]) {
    macros = next;
    if (!saveMacros(next)) notify('Your macros could not be saved. They will be lost when PhotoForge closes; export them to keep them.', 'error');
  }

  /**
   * The one request a macro becomes, for planning and for running. A selection is
   * mapped back to the canvas only when a step needs one, as a workflow's is.
   */
  async function macroRequest(macro: Macro, document: LayerDocument): Promise<TransactionRequest> {
    const steps = toCalls(macro);
    const needsSelection = steps.some((step) => operationSpecs.find((spec) => spec.id === step.op)?.needsSelection);
    const selection = needsSelection
      ? (await stageWorkflowGeometry([], cloneOperations(operations), structuredClone(selectionState))).selection.activeMask
      : null;
    return { document, label: macro.name.trim() || 'Run macro', steps, selection, origin: 'automation' };
  }

  async function checkMacro(macro: Macro): Promise<StepReport[]> {
    if (!layerDocument) throw new Error('Open an image first.');
    return planTransaction(await macroRequest(macro, layerDocument));
  }

  /** Runs a macro as one transaction and one entry in Undo, or changes nothing. */
  async function runMacro(macro: Macro): Promise<string> {
    const document = requireLayerDocument();
    if (!document) throw new Error('Open an image first.');
    if (layerBusy) throw new Error('Another change is still being made. Try again when it has finished.');
    layerBusy = true;
    const revision = layerRevision;
    try {
      const request = await macroRequest(macro, document);
      const result = await applyTransaction(request);
      if (revision !== layerRevision) throw new Error('The document changed while the macro ran, so nothing was applied.');
      const ran = result.steps.filter((step) => !step.skipped).length;
      const skipped = result.steps.length - ran;
      if (ran === 0) return `Nothing was changed: ${result.steps.length === 1 ? 'the step was' : `all ${result.steps.length} steps were`} skipped because ${result.steps.length === 1 ? 'its condition' : 'their conditions'} did not hold.`;
      if (!commitLayers(result.document, request.label)) throw new Error('The result was not accepted, so nothing was applied.');
      return `Ran “${request.label}”: ${ran} step${ran === 1 ? '' : 's'}${skipped ? `, ${skipped} skipped` : ''}. One Undo reverses all of it.`;
    } finally {
      layerBusy = false;
      void releaseUnreferencedPixels();
    }
  }

  async function runMacroFromPalette(macro: Macro) {
    try {
      notify(await runMacro(macro));
    } catch (error) {
      notify(errorMessage(error), 'error');
    }
  }

  function startRecording() {
    if (!layerDocument || recording.recording) return;
    automationOpen = false;
    recorder.start();
    notify('Recording. Work in the Layers panel, then choose Stop recording.');
  }

  function stopRecording() {
    if (!recording.recording) return;
    const { steps, notes } = recorder.stop();
    if (!steps.length) {
      notify(`Nothing was recorded.${notes.length ? ` ${notes[0].message}` : ''}`, 'error');
      return;
    }
    const macro = { ...newMacro(`Recorded macro ${macros.length + 1}`), steps };
    persistMacros([...macros, macro]);
    void openAutomationEditor(macro.id, notes.map((note) => note.message));
  }

  function discardRecording() {
    recorder.discard();
    notify('Recording discarded.');
  }

  async function importMacro(): Promise<Macro | null> {
    const path = await open({ multiple: false, filters: [{ name: 'PhotoForge macro', extensions: ['json'] }] });
    if (typeof path !== 'string') return null;
    return parseMacroDocument(await importMacroFile(path));
  }

  async function exportMacro(macro: Macro): Promise<string | null> {
    const path = await save({
      title: 'Export macro',
      defaultPath: `${macro.name.replace(/[\\/:*?"<>|]+/g, '-').trim() || 'macro'}.json`,
      filters: [{ name: 'PhotoForge macro', extensions: ['json'] }]
    });
    if (!path) return null;
    return exportMacroFile(path, JSON.stringify(macroDocument(macro), null, 2));
  }

  $: coreCommandContext = {
    hasImage: Boolean(metadata),
    hasLayers: Boolean(layerDocument),
    hasActiveLayer: Boolean(layerDocument?.activeLayerId),
    canUndo,
    canRedo,
    busy: layerBusy || fileMutationBusy || selectionBusy || opening,
    hasEdits: operations.length > 0,
    hasSourceRegion: Boolean(sourceBacking),
    hasPluginFilters: runnableFilters.length > 0,
    recording: recording.recording,
    shortcutFor: (action: string) => shortcuts.find((binding) => binding.action === action)?.keys,
    actions: {
      openImage: () => void chooseImage(),
      openProject: () => void openProject(),
      saveProject: () => void saveProject(false),
      exportImage: () => void exportImage(),
      undo: () => undo(),
      redo: () => redo(),
      resetEdits: () => reset(),
      toggleCompare: () => (comparison = !comparison),
      newPixelLayer: () => void createLayer('pixel'),
      newGroup: () => void createLayer('group'),
      duplicateLayer: () => void handleLayerAction('duplicate'),
      deleteLayer: () => void handleLayerAction('delete'),
      groupLayers: () => void handleLayerAction('group'),
      ungroupLayer: () => void handleLayerAction('ungroup'),
      mergeDown: () => void handleLayerAction('merge_down'),
      flatten: () => void handleLayerAction('flatten'),
      resetTransform: () => void handleLayerAction('reset_transform'),
      openSettings: () => void openSettings(),
      openPlugins: () => (pluginsOpen = true),
      runPluginFilter: () => (filterDialogOpen = true),
      changeSourceRegion: () => void changeSourceRegion(),
      openAutomation: () => void openAutomationEditor(),
      startRecording: () => startRecording(),
      stopRecording: () => stopRecording(),
      copyLayer: () => void copyPicture(false),
      copyMerged: () => void copyPicture(true),
      paste: () => void pasteFromClipboard(),
      newFromClipboard: () => void newFromClipboard()
    }
  };
  $: paletteCommands = [
    ...buildCoreCommands(coreCommandContext),
    ...buildMacroCommands(macros, (macro) => void runMacroFromPalette(macro), {
      hasLayers: Boolean(layerDocument),
      busy: layerBusy || fileMutationBusy,
      recording: recording.recording
    }),
    ...buildPluginCommands(pluginsInstalled, (plugin, command) => void startPluginCommand(plugin, command), {
      hasLayers: Boolean(layerDocument),
      busy: layerBusy || fileMutationBusy
    })
  ];

  /**
   * Reads the file's header and returns it only if the user has to decide what to
   * do. Anything the planner admits whole, and anything that cannot be probed at
   * all (unsupported, unreadable), falls through to the ordinary open, which
   * reports the real error in its own words.
   */
  async function probeForOpen(path: string): Promise<SourceAdmission | null> {
    highMemoryNote = '';
    try {
      const admission = await probeImageSource(path);
      if (needsDecision(admission.report.verdict)) return admission;
      // It opens whole, but may take a large share of the budget. That is worth
      // saying once it has opened; it is not worth a dialog in the way.
      if (admission.report.verdict.kind === 'fullResolutionWithWarning') {
        highMemoryNote = ` High-memory document: about ${formatBytes(admission.report.fullPeakBytes)} while editing, ${admission.report.verdict.peakPercentOfBudget}% of the memory budget.`;
      }
      return null;
    } catch {
      return null;
    }
  }

  function openSourceSelection(selection: OpenSelection) {
    const path = sourceDialog?.path;
    sourceDialog = null;
    sourceDialogChange = null;
    if (path) void loadPath(path, selection);
  }

  function closeSourceDialog() {
    sourceDialog = null;
    sourceDialogChange = null;
  }

  /**
   * Opens the file this region came from again, to choose a different region.
   *
   * The file is checked first. If it is gone, or is not the file the region was
   * taken from, nothing is offered: choosing a region of some other picture and
   * calling it a change would put different pixels under the same name. The
   * document's own pixels are not touched either way.
   */
  async function changeSourceRegion() {
    const backing = sourceBacking;
    if (!backing || fileMutationBusy) return;
    try {
      const state =
        backing.kind === 'file'
          ? await inspectSourceOrigin(backing.origin)
          : (await verifyRawSource(backing.source.reference, backing.path)).status;
      if (state === 'missing') {
        notify(
          `${backing.filename} is no longer at ${backing.path}, so its region cannot be changed. The pixels in this document are untouched.`,
          'error'
        );
        return;
      }
      if (state !== 'available') {
        notify(
          `The file at ${backing.path} is not the one this region was taken from, so its region cannot be changed. The pixels in this document are untouched.`,
          'error'
        );
        return;
      }
      const admission = await probeImageSource(backing.path);
      // A region of a camera RAW is recorded as photosites of the sensor but is chosen on the
      // picture (cut to what the camera declares and turned upright), so it starts from where
      // those photosites are on it. One that took in the masked border has no place there, and
      // the chooser starts from its own default.
      const initial =
        backing.kind === 'raw'
          ? await rawRegionOnPicture(backing.path, backing.rect)
          : backing.rect;
      sourceDialogChange = { initial };
      sourceDialog = admission;
    } catch (error) {
      notify(errorMessage(error), 'error');
    }
  }

  /** Part of a file's identity for selection persistence: two regions of one file are different documents. */
  function originKey(origin: SourceOrigin): string {
    return origin.view.view === 'region'
      ? `region:${origin.view.rect.x},${origin.view.rect.y},${origin.view.rect.width},${origin.view.rect.height}`
      : `reduced:${origin.view.width}x${origin.view.height}`;
  }

  async function loadPath(path: string, selection?: OpenSelection) {
    // A Photoshop document opens as a layered document, with a report of what did not
    // survive; it has its own command and never goes through image admission.
    if (isPhotoshopPath(path)) {
      await importPhotoshop(path);
      return;
    }
    // An SVG likewise: shapes, not pixels, with a report of what the subset left out.
    if (isSvgPath(path)) {
      await importSvg(path);
      return;
    }
    // An OpenEXR file likewise: scene-linear float pixels, read in their own convention.
    if (isExrPath(path)) {
      await importExr(path);
      return;
    }
    // A TIFF likewise: its own reader (strips, tiles, 16-bit and floating point, profiles), a
    // report of what the file held that has no place here, and its metadata kept.
    if (isTiffPath(path)) {
      await importTiff(path);
      return;
    }
    // Before anything about the open document is touched, so that choosing Cancel
    // in the dialog leaves it exactly as it was.
    if (!selection) {
      const admission = await probeForOpen(path);
      if (admission) {
        sourceDialog = admission;
        return;
      }
    }
    if (!allowWorkspaceMutation() || !(await confirmDiscardChanges()) || !allowWorkspaceMutation()) return;
    cancelTransformGesture();
    persistSelectionState();
    closeRefineState();
    invalidateGeometryCommits();
    const previousMaskRequest = maskRequestId;
    if (selectionBusy) void cancelMaskOperation(previousMaskRequest).catch(() => false);
    maskRequestId += 1;
    selectionBusy = false;
    stopMaskProgress();
    const ownOpenRequest = ++requestId;
    activeOpenRequest = ownOpenRequest;
    opening = true;
    processing = true;
    previewCurrent = false;
    previewQueued = false;
    if (renderTimer) clearTimeout(renderTimer);
    try {
      // A camera RAW is decoded and developed by a different command, but the
      // result has the same shape, so nothing below this line has to know.
      const isRaw = isRawPath(path);
      if (isRaw && selection && selection.kind !== 'region') {
        // A sensor is opened whole or as a region; there is no reduced copy of one.
        throw new Error('A camera RAW can be opened whole or as a region, not as a reduced copy.');
      }
      const result = isRaw
        ? await invoke<OpenRawImageResult>('open_raw_image', {
            path,
            requestId: ownOpenRequest,
            region: selection?.kind === 'region' ? selection.rect : null
          })
        : selection
          ? await invoke<OpenImageResult>('open_image_selection', {
              path,
              selection,
              requestId: ownOpenRequest
            })
          : await invoke<OpenImageResult>('open_image', {
              path,
              requestId: ownOpenRequest
            });
      if (!result.isCurrent || activeOpenRequest !== ownOpenRequest) return;
      rawSource = isRaw ? ((result as OpenRawImageResult).source ?? null) : null;
      rawDevelopment = isRaw ? (result as OpenRawImageResult) : null;
      history.clear();
      operations = [];
      metadata = result.metadata;
      documentId = result.documentId;
      analysis = null;
      originalUrl = result.originalPreviewDataUrl;
      originalPixelId = result.backgroundPixelId;
      previewUrl = result.previewDataUrl;
      processingTime = result.processingTimeMs;
      zoom = 100;
      comparison = false;
      const origin = result.metadata.origin ?? null;
      const rawView = rawSource?.view ?? null;
      const selectionKey = documentSelectionKey(
        // Two regions of one file are different documents, so a selection saved
        // for one must not be restored onto another of the same size.
        origin
          ? `${path}#${originKey(origin)}`
          : rawView
            ? `${path}#region:${rawView.x},${rawView.y},${rawView.width},${rawView.height}`
            : path,
        result.metadata.width,
        result.metadata.height
      );
      const legacySelectionKey = legacyDocumentSelectionKey(
        result.metadata.filename,
        result.metadata.width,
        result.metadata.height
      );
      const restoredSelection = loadSelectionSession(
        selectionKey,
        result.metadata.width,
        result.metadata.height,
        localStorage,
        legacySelectionKey
      );
      operations = history.replace(
        geometryOperationsToEditOperations(restoredSelection.geometryOperations)
      );
      selectionState = selectionHistory.replace(restoredSelection);
      // An opened image becomes a document with a single background pixel layer.
      // The rendered result is identical to Phase 7.1 until the user adds to it.
      const background = createPixelLayer(
        'Background',
        result.backgroundPixelId,
        result.metadata.width,
        result.metadata.height
      );
      // A RAW layer carries the file it came from, so the development stays
      // re-doable instead of being baked into the raster.
      startLayerDocument(
        createDocument(result.metadata.width, result.metadata.height, [
          rawSource
            ? { ...background, name: rawSource.view ? 'RAW region' : 'RAW', raw: rawSource }
            : origin
              ? {
                  ...background,
                  name: origin.view.view === 'region' ? 'Region' : 'Reduced copy',
                  origin
                }
              : background
        ], 'linear_srgb_f32'),
        null
      );
      if (!selectionState.activeMask) selectionState = { ...selectionState, applyScope: 'global' };
      historyEvents = [];
      redoEvents = [];
      selectionPersistenceWarningShown = false;
      syncHistoryActions();
      previewCurrent = true;
      notify(
        rawView && rawSource
          ? `${result.metadata.filename}: region ${result.metadata.width} × ${result.metadata.height} of the ${rawSource.reference.width} × ${rawSource.reference.height} sensor developed locally`
          : origin
          ? origin.view.view === 'region'
            ? `${result.metadata.filename}: region ${result.metadata.width} × ${result.metadata.height} of ${origin.source.width} × ${origin.source.height} opened locally`
            : `${result.metadata.filename}: reduced copy ${result.metadata.width} × ${result.metadata.height} (${Math.round((result.metadata.width / origin.source.width) * 100)}% of the file) opened locally`
          : `${result.metadata.filename} opened locally.${highMemoryNote}`
      );
      highMemoryNote = '';
      if (operations.length) schedulePreview();
      if (selectionState.activeMask && !selectionState.activeDiagnostics) {
        void refreshActiveMaskDiagnostics();
      }
      void requestAnalysis(result.documentId);
    } catch (error) {
      if (activeOpenRequest === ownOpenRequest) {
        previewCurrent = true;
        notify(errorMessage(error), 'error');
      }
    } finally {
      if (activeOpenRequest === ownOpenRequest) {
        opening = false;
        processing = renderInFlight;
      }
    }
  }

  async function requestAnalysis(ownDocument: number) {
    const ownRequest = ++analysisRequestId;
    const ownRevision = layerRevision;
    analyzing = true;
    try {
      const result = await invoke<AnalysisResult>('analyze_image', {
        documentId: ownDocument,
        layerDocument,
        operations: cloneOperations(operations),
        requestId: ownRequest
      });
      if (
        result.isCurrent &&
        result.requestId === analysisRequestId &&
        result.documentId === documentId &&
        ownRevision === layerRevision &&
        result.analysis
      ) {
        analysis = result.analysis;
      }
    } catch (error) {
      if (ownRequest === analysisRequestId && ownDocument === documentId) {
        notify(errorMessage(error), 'error');
      }
    } finally {
      if (ownRequest === analysisRequestId) analyzing = false;
    }
  }

  function schedulePreview() {
    if (!metadata) return;
    analysis = null;
    requestId += 1;
    previewCurrent = false;
    previewQueued = true;
    if (renderTimer) clearTimeout(renderTimer);
    if (operations.length === 0 && !compositeDocument()) {
      previewQueued = false;
      previewUrl = originalUrl;
      processingTime = 0;
      previewCurrent = true;
      void requestAnalysis(documentId);
      return;
    }
    renderTimer = setTimeout(() => void drainPreviewQueue(), 120);
  }

  async function drainPreviewQueue() {
    if (renderInFlight || !metadata || opening) return;
    renderInFlight = true;
    try {
      while (previewQueued && metadata && !opening) {
        previewQueued = false;
        const ownRequest = requestId;
        const ownDocument = documentId;
        const pipeline = cloneOperations(operations);
        const composite = compositeDocument();
        processing = true;
        try {
          // A layered document renders through the compositor; a plain
          // single-layer document keeps the original preview path.
          const result = composite
            ? await renderLayerComposite(composite, pipeline, ownDocument, ownRequest)
            : await invoke<PreviewResult>('render_preview', {
                operations: pipeline,
                documentId: ownDocument,
                requestId: ownRequest
              });
          if (
            result.isCurrent &&
            result.requestId === requestId &&
            ownDocument === documentId
          ) {
            previewUrl = result.previewDataUrl;
            processingTime = result.processingTimeMs;
            previewCurrent = true;
            if (!transformPreview) void requestAnalysis(ownDocument);
          }
        } catch (error) {
          if (ownRequest === requestId && ownDocument === documentId) {
            previewCurrent = true;
            notify(errorMessage(error), 'error');
          }
        }
      }
    } finally {
      renderInFlight = false;
      if (!opening) processing = false;
      if (previewQueued && !opening) void drainPreviewQueue();
    }
  }

  function commit(next: EditOperation[], coalesceKey?: string): boolean {
    const scoped = scopeChangedOperations(next);
    return commitPrepared(scoped, coalesceKey);
  }

  function commitGlobal(next: EditOperation[], coalesceKey?: string): boolean {
    return commitPrepared(cloneOperations(next), coalesceKey);
  }

  function commitPrepared(next: EditOperation[], coalesceKey?: string): boolean {
    let geometryChanged = false;
    try {
      geometryChanged = geometryFingerprint(extractGeometryOperations(operations)) !==
        geometryFingerprint(extractGeometryOperations(next));
    } catch (error) {
      notify(errorMessage(error), 'error');
      return false;
    }
    const coalesceIntent = geometryCoalesceIntent(
      geometryChanged,
      pendingGeometryCommit?.coalesceKey,
      activeGeometryCoalesceKey,
      geometryTransactionRunning,
      coalesceKey,
      geometryTransactionRunning && cancelledMaskRequestId === maskRequestId
    );
    if (!allowWorkspaceMutation(coalesceIntent !== 'reject')) return false;
    if (coalesceIntent === 'cancel_pending') {
      clearPendingGeometryCommit();
      return true;
    }
    if (geometryChanged || coalesceIntent === 'queue') {
      return queueGeometryCommit(next, coalesceKey);
    }
    selectionHistory.endCoalescing();
    const before = JSON.stringify(operations);
    operations = history.commit(next, coalesceKey);
    if (JSON.stringify(operations) !== before) {
      recordHistoryMutation('edit', history.lastCommitCreatedEntry);
    }
    syncHistoryActions();
    schedulePreview();
    return true;
  }

  function queueGeometryCommit(next: EditOperation[], coalesceKey?: string): boolean {
    if (!metadata) return false;
    const coalesceWithActive = geometryTransactionRunning &&
      canReplacePendingGeometry(activeGeometryCoalesceKey, coalesceKey);
    pendingGeometryCommit = {
      operations: cloneOperations(next),
      ...(coalesceKey ? { coalesceKey } : {}),
      coalesceWithActive,
      sourceWidth: metadata.width,
      sourceHeight: metadata.height,
      token: createGeometryCommitToken(
        documentId,
        activeOpenRequest,
        geometryCommitGeneration,
        selectionState.documentKey
      )
    };
    if (geometryTransactionRunning) return true;
    if (geometryCommitTimer) clearTimeout(geometryCommitTimer);
    geometryCommitTimer = setTimeout(() => {
      geometryCommitTimer = undefined;
      void drainGeometryCommit();
    }, coalesceKey === 'straighten' ? 140 : 0);
    return true;
  }

  async function drainGeometryCommit() {
    if (geometryTransactionRunning || !pendingGeometryCommit || !metadata) return;
    const pending = pendingGeometryCommit;
    pendingGeometryCommit = null;
    if (!geometryCommitIsCurrent(pending.token)) return;
    activeGeometryCoalesceKey = pending.coalesceKey;
    geometryTransactionRunning = true;
    selectionBusy = true;
    const oldOperations = cloneOperations(operations);
    const selectionBefore = structuredClone(selectionState);
    const ownDocument = documentId;
    const ownRequest = ++maskRequestId;
    let progressStarted = false;
    let progressDelay: ReturnType<typeof setTimeout> | undefined;
    try {
      const plan = planGeometryRemap(
        pending.sourceWidth,
        pending.sourceHeight,
        oldOperations,
        pending.operations,
        selectionBefore
      );
      for (const embedded of plan.newEmbeddedMasks) {
        const validated = await validateMaskSnapshot(embedded.mask);
        if (
          validated.checksum !== embedded.mask.checksum ||
          validated.width !== embedded.width ||
          validated.height !== embedded.height
        ) {
          throw new Error(`Masked operation ${embedded.operationIndex + 1} failed geometry validation.`);
        }
      }
      if (ownRequest === cancelledMaskRequestId) return;

      progressDelay = setTimeout(() => {
        progressDelay = undefined;
        if (!isMaskRequestCurrent(
          ownDocument, ownRequest, cancelledMaskRequestId, documentId, maskRequestId
        ) ||
          !geometryCommitIsCurrent(pending.token)) return;
        startMaskProgress(ownRequest, 'Validate and remap mask geometry');
        progressStarted = true;
      }, 180);
      const result = await remapSelectionMasks({
        oldGeometry: plan.oldGeometry,
        newGeometry: plan.newGeometry,
        items: plan.items,
        documentId: ownDocument,
        requestId: ownRequest
      });
      if (progressDelay) {
        clearTimeout(progressDelay);
        progressDelay = undefined;
      }
      if (ownRequest === cancelledMaskRequestId) return;
      const remapped = validateGeometryRemapResult(plan, result, ownDocument, ownRequest);
      if (result.documentId !== documentId || result.requestId !== maskRequestId ||
        !geometryCommitIsCurrent(pending.token)) {
        throw new Error('The mask geometry result became stale or incomplete before it could be committed.');
      }
      processingTime = result.processingTimeMs;
      if (
        ownDocument !== documentId ||
        !geometryCommitIsCurrent(pending.token) ||
        JSON.stringify(operations) !== JSON.stringify(oldOperations) ||
        JSON.stringify(selectionState) !== JSON.stringify(selectionBefore)
      ) {
        throw new Error('The document changed while masks were being remapped; no changes were committed.');
      }
      const applied = applyGeometryRemap(plan, pending.operations, selectionBefore, remapped);
      if (historyEvents.at(-1) !== 'geometry') {
        history.endCoalescing();
        selectionHistory.endCoalescing();
      }
      const commitAt = Date.now();
      operations = history.commit(
        applied.operations,
        pending.coalesceKey,
        commitAt,
        pending.coalesceWithActive
      );
      selectionState = selectionHistory.commit(
        applied.selection,
        pending.coalesceKey,
        commitAt,
        pending.coalesceWithActive
      );
      const editPushed = history.lastCommitCreatedEntry;
      const selectionPushed = selectionHistory.lastCommitCreatedEntry;
      let historyReset = false;
      if (editPushed !== selectionPushed) {
        resetHistoryAtCurrentState();
        historyReset = true;
      } else {
        recordHistoryMutation('geometry', editPushed);
      }
      persistSelectionState();
      syncHistoryActions();
      schedulePreview();
      notify(
        historyReset
          ? 'Geometry applied, but history was reset to preserve atomic undo safety.'
          : 'Image geometry and masks updated together',
        historyReset ? 'error' : 'success'
      );
    } catch (error) {
      if (geometryCommitIsCurrent(pending.token) && !isMaskCancellation(error)) {
        notify(errorMessage(error), 'error');
      }
    } finally {
      if (progressDelay) clearTimeout(progressDelay);
      if (progressStarted && ownRequest === maskRequestId && geometryCommitIsCurrent(pending.token)) {
        finishMaskProgress(ownRequest);
      }
      if (ownRequest === maskRequestId) selectionBusy = false;
      geometryTransactionRunning = false;
      activeGeometryCoalesceKey = undefined;
      const queuedAfterTransaction = pendingGeometryCommit as PendingGeometryCommit | null;
      if (queuedAfterTransaction && geometryCommitIsCurrent(queuedAfterTransaction.token)) {
        if (geometryCommitTimer) clearTimeout(geometryCommitTimer);
        geometryCommitTimer = setTimeout(() => {
          geometryCommitTimer = undefined;
          void drainGeometryCommit();
        }, 0);
      } else if (queuedAfterTransaction) {
        pendingGeometryCommit = null;
      }
    }
  }

  function invalidateGeometryCommits() {
    geometryCommitGeneration += 1;
    clearPendingGeometryCommit();
  }

  function clearPendingGeometryCommit() {
    pendingGeometryCommit = null;
    if (geometryCommitTimer) clearTimeout(geometryCommitTimer);
    geometryCommitTimer = undefined;
  }

  function geometryCommitIsCurrent(token: GeometryCommitToken): boolean {
    return isGeometryCommitTokenCurrent(
      token,
      documentId,
      activeOpenRequest,
      geometryCommitGeneration,
      selectionState.documentKey
    );
  }

  function scopeChangedOperations(next: EditOperation[]): EditOperation[] {
    return next.map((candidate) => {
      if (candidate.type === 'masked') return structuredClone(candidate);
      const previous = operations.find((value) => operationType(value) === candidate.type);
      if (previous && JSON.stringify(previous) === JSON.stringify(candidate)) {
        return structuredClone(candidate);
      }
      const base = baseOperation(candidate);
      if (
        selectionState.applyScope === 'global' ||
        !selectionState.activeMask ||
        !operationSupportsMask(base)
      ) {
        return base;
      }
      return maskedOperation(base, selectionState.activeMask, selectionState.applyScope);
    });
  }

  function commitSelectionState(
    next: SelectionState,
    coalesceKey?: string,
    allowBusyResult = false
  ) {
    if (!allowBusyResult && !allowWorkspaceMutation()) return;
    history.endCoalescing();
    const before = JSON.stringify(selectionState);
    selectionState = selectionHistory.commit(next, coalesceKey);
    if (JSON.stringify(selectionState) !== before) {
      recordHistoryMutation('selection', selectionHistory.lastCommitCreatedEntry);
    }
    persistSelectionState();
    syncHistoryActions();
  }

  function commitCompoundState(nextOperations: EditOperation[], nextSelection: SelectionState): boolean {
    if (!allowWorkspaceMutation()) return false;
    history.endCoalescing();
    selectionHistory.endCoalescing();
    const previousOperations = JSON.stringify(operations);
    const previousSelection = JSON.stringify(selectionState);
    operations = history.commit(nextOperations);
    selectionState = selectionHistory.commit(nextSelection);
    const editChanged = JSON.stringify(operations) !== previousOperations;
    const selectionChanged = JSON.stringify(selectionState) !== previousSelection;
    const editPushed = history.lastCommitCreatedEntry;
    const selectionPushed = selectionHistory.lastCommitCreatedEntry;

    if (editChanged !== editPushed || selectionChanged !== selectionPushed) {
      resetHistoryAtCurrentState();
      persistSelectionState();
      syncHistoryActions();
      if (editChanged) schedulePreview();
      notify('The change was applied, but history was reset to preserve atomic undo safety.', 'error');
      return true;
    }
    if (editPushed && selectionPushed) recordHistoryMutation('compound', true);
    else if (editPushed) recordHistoryMutation('edit', true);
    else if (selectionPushed) recordHistoryMutation('selection', true);

    if (selectionChanged) persistSelectionState();
    if (editChanged) schedulePreview();
    syncHistoryActions();
    return editChanged || selectionChanged;
  }

  function recordHistoryMutation(kind: HistoryEvent, createdEntry: boolean) {
    if (kind !== 'selection') {
      layerRevision += 1;
      projectDirty = Boolean(layerDocument);
    }
    if (createdEntry) historyEvents = [...historyEvents, kind];
    redoEvents = [];
    history.clearRedo();
    selectionHistory.clearRedo();
    layerHistory.clearRedo();
    reconcileHistoryRetention();
  }

  function reconcileHistoryRetention() {
    const retained = retainedHistorySuffix(
      historyEvents,
      history.undoDepth,
      selectionHistory.undoDepth,
      layerHistory.undoDepth
    );
    historyEvents = retained.events;
    history.retainUndoDepth(retained.editDepth);
    selectionHistory.retainUndoDepth(retained.selectionDepth);
    layerHistory.retainUndoDepth(retained.layerDepth);
  }

  function resetHistoryAtCurrentState() {
    operations = history.replace(operations);
    selectionState = selectionHistory.replace(selectionState);
    if (layerDocument) layerDocument = layerHistory.replace(layerDocument, 'Current state');
    historyEvents = [];
    redoEvents = [];
  }

  /**
   * `queuedPanelEdit` is for the Layers panel's own edits, which wait their turn behind one another
   * instead of being refused while an earlier one is still with the engine.
   */
  function allowWorkspaceMutation(allowGeometryCoalescing = false, queuedPanelEdit = false): boolean {
    if (smartEditing) { notify('Save or cancel smart contents before editing the parent document.', 'error'); return false; }
    if (discardPrompt) return false;
    if (opening || exporting || layerBusy || recoveryBusy || (engineInFlight > 0 && !queuedPanelEdit)) {
      notify('Wait for the current file or layer operation to finish.', 'error');
      return false;
    }
    const selectionBlocks = selectionBusy && !allowGeometryCoalescing;
    const geometryBlocks = (geometryTransactionRunning || Boolean(pendingGeometryCommit)) &&
      !allowGeometryCoalescing;
    if (!workspaceMutationBlocked(
      selectionBlocks,
      geometryBlocks,
      refineOriginalMask !== null
    )) {
      return true;
    }
    notify('Wait for the current selection or geometry operation to finish.', 'error');
    return false;
  }

  function syncHistoryActions() {
    canUndo = historyEvents.length > 0;
    canRedo = redoEvents.length > 0;
  }

  /** Binds the session to a new layer document and clears layer-side caches. */
  function startLayerDocument(next: LayerDocument, path: string | null, createdAt = timestamp()) {
    semanticTool = 'none';
    textEdit = null;
    smartEditing = null;
    smartLinkStatuses = [];
    layerRevision += 1;
    abandonGesture();
    recoveryPaths = new Set();
    transformPreview = null;
    transformActive = false;
    layerDocument = layerHistory.replace(next, 'Open');
    thumbnailCache.clear();
    layerThumbnails = {};
    thumbnailGeneration += 1;
    editTarget = 'layer';
    adjustmentTarget = 'document';
    projectPath = path;
    projectDirty = false;
    projectCreatedAt = createdAt;
    selectedLayerIds = [];
    closeAdjustmentEditor();
    void refreshThumbnails();
  }

  /**
   * Commits a layer-tree change as one undoable step.
   *
   * `coalesceKey` folds a continuous gesture — an opacity drag, a drag-and-drop
   * reorder — into a single logical undo entry.
   */
  function commitLayers(
    next: LayerDocument,
    label: string,
    coalesceKey?: string,
    recorded?: () => void,
    /** The document came from the engine, whose validator has already run after every step. */
    fromEngine = false
  ): boolean {
    if (!layerDocument || next === layerDocument) return false;
    const problems = fromEngine ? [] : validateDocument(next);
    if (problems.length) {
      notify(problems[0], 'error');
      return false;
    }
    const before = layerHistory.undoDepth;
    layerDocument = layerHistory.commit(next, label, coalesceKey);
    recordHistoryMutation('layer', layerHistory.undoDepth > before);
    syncHistoryActions();
    projectDirty = true;
    selectedLayerIds = selectedLayerIds.filter((id) => findLayer(layerDocument as LayerDocument, id));
    schedulePreview();
    void refreshThumbnails();
    void releaseUnreferencedPixels();
    // While a macro is being recorded, a change is either written down as the registered
    // operation it is, or reported as something that cannot be.
    if (recorded) recorded();
    else recorder.skip(label);
    return true;
  }

  function chooseSemanticTool(tool: typeof semanticTool) {
    if (!allowWorkspaceMutation()) return;
    if (tool !== 'none' && layerDocument?.precision !== 'linear_srgb_f32') {
      notify('Convert the document to linear float in Color and precision before adding semantic layers.', 'error');
      return;
    }
    if (extractGeometryOperations(operations).length) {
      notify('Canvas authoring requires an unrotated, uncropped document pipeline. Reset document geometry first; layer transforms remain supported.', 'error');
      return;
    }
    cancelTransformGesture();
    transformActive = false;
    textEdit = null;
    semanticTool = tool;
    selectionState = { ...selectionState, tool: 'none' };
  }

  function beginText(point?: { x: number; y: number }) {
    if (!layerDocument || !allowWorkspaceMutation()) return;
    if (layerDocument.precision !== 'linear_srgb_f32') { notify('Convert to linear float before creating editable text.', 'error'); return; }
    const existing = !point ? activeLayerOf(layerDocument) : null;
    if (existing?.locked) return;
    const layer = existing?.content.type === 'text' ? existing : createTextLayer('Text', '', point?.x ?? 20, point?.y ?? 20, 48);
    if (layer.content.type !== 'text') return;
    transformActive = false;
    semanticTool = 'text';
    textEdit = { id: layer.id, content: layer.content, layer, isNew: layer !== existing };
  }

  function commitCanvasText(text: string) {
    if (!layerDocument || !textEdit || !allowWorkspaceMutation()) return;
    const draft = textEdit;
    if (new TextEncoder().encode(text).length > 16_384) { notify('Text is limited to 16 KiB per layer.', 'error'); return; }
    if (draft.isNew && text.length === 0) { textEdit = null; return; }
    const content = { ...draft.content, type: 'text' as const, text };
    const next = draft.isNew
      ? insertLayer(layerDocument, { ...draft.layer, content }, null, layerDocument.layers.length)
      : updateLayer(layerDocument, draft.id, (layer) => ({ ...layer, content }));
    if (commitLayers(next, draft.isNew ? 'Create text layer' : 'Edit text')) textEdit = null;
  }

  function addShape(geometry: ShapeGeometry) {
    if (!layerDocument || !allowWorkspaceMutation()) return;
    if (layerDocument.precision !== 'linear_srgb_f32') return;
    const layer = createShapeLayer(geometry.type, geometry);
    if (layer.content.type === 'shape' && geometry.type === 'line') {
      layer.content.fill = null;
      layer.content.stroke = { red: 0, green: 0, blue: 0, alpha: 1 };
      layer.content.strokeStyle = { width: 2, cap: 'round', join: 'round', miterLimit: 4 };
    }
    commitLayers(insertLayer(layerDocument, layer, null, layerDocument.layers.length), 'Create shape layer');
  }

  function updateText(id: string, content: TextContent) {
    if (!layerDocument || !allowWorkspaceMutation() || findLayer(layerDocument, id)?.locked) return;
    commitLayers(updateLayer(layerDocument, id, (layer) => ({ ...layer, content: { ...content, type: 'text' } })), 'Text settings', `text:${id}`);
  }

  function updateShape(id: string, content: ShapeContent) {
    if (!layerDocument || !allowWorkspaceMutation() || findLayer(layerDocument, id)?.locked) return;
    commitLayers(updateLayer(layerDocument, id, (layer) => ({ ...layer, content: { ...content, type: 'shape' } })), 'Shape settings', `shape:${id}`);
  }

  async function rasterizeSemantic(id: string) {
    if (!layerDocument || !allowWorkspaceMutation() || findLayer(layerDocument, id)?.locked) return;
    const source = layerDocument, revision = layerRevision;
    layerBusy = true;
    try {
      const baked = await invoke<import('./lib/layers/types').LayerPixelsResult>('rasterize_semantic_layer', { document: source, layerId: id });
      if (revision !== layerRevision) return;
      commitLayers(updateLayer(source, id, (layer) => ({ ...layer, raw: null, transform: resetTransform(), mask: null,
        content: { type: 'pixel', pixelId: baked.pixelId, width: baked.width, height: baked.height } })), 'Rasterize semantic layer');
    } catch (error) { notify(errorMessage(error), 'error'); }
    finally { layerBusy = false; }
  }

  async function smartMutation(run: (document: LayerDocument) => Promise<LayerDocument>, label: string) {
    if (!layerDocument || !allowWorkspaceMutation()) return;
    const source = layerDocument, revision = layerRevision;
    layerBusy = true;
    try {
      const next = await run(source);
      if (revision !== layerRevision) { notify('The document changed; this result was not applied.', 'error'); return; }
      if (commitLayers(next, label)) smartLinkStatuses = [];
    } catch (error) { notify(errorMessage(error), 'error'); }
    finally { layerBusy = false; }
  }

  function editSmart(id: string) {
    if (!layerDocument || !allowWorkspaceMutation()) return;
    const layer = findLayer(layerDocument, id);
    if (layer?.content.type !== 'smart_object' || layer.locked) return;
    textEdit = null;
    semanticTool = 'none';
    cancelTransformGesture();
    transformActive = false;
    smartEditing = { sourceId: layer.content.sourceId, document: layerDocument, revision: layerRevision };
  }

  async function saveSmartContents(edited: LayerDocument) {
    if (!smartEditing || smartEditing.revision !== layerRevision || layerBusy) throw new Error('The parent document changed; reopen its smart contents.');
    const edit = smartEditing;
    const next = replaceSmartSourceDocument(edit.document, edit.sourceId, edited);
    layerBusy = true;
    try {
      const validated = await updateSmartSource(next, edit.sourceId, next.smartSources![edit.sourceId]);
      if (smartEditing !== edit || layerRevision !== edit.revision) throw new Error('The parent document changed during validation.');
      if (!commitLayers(validated, 'Edit smart contents')) throw new Error('The edited contents could not be applied.');
      smartEditing = null;
      smartLinkStatuses = [];
    } finally { layerBusy = false; }
  }

  async function checkSmartLinks() {
    if (!layerDocument || !allowWorkspaceMutation()) return;
    const source = layerDocument, revision = layerRevision;
    layerBusy = true;
    try { const result = await inspectSmartLinks(source); if (revision === layerRevision) smartLinkStatuses = result.links; }
    catch (error) { notify(errorMessage(error), 'error'); }
    finally { layerBusy = false; }
  }

  async function relinkSmart(id: string, acceptChanged: boolean) {
    const layer = layerDocument && findLayer(layerDocument, id);
    if (layer?.content.type !== 'smart_object' || layer.locked) return;
    const sourceId = layer.content.sourceId;
    await smartMutation(async (document) => {
      const path = await open({ title: acceptChanged ? 'Replace source for all shared instances' : 'Locate the original linked file', multiple: false,
        filters: [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp'] }] });
      return typeof path === 'string' ? relinkSmartSource(document, sourceId, path, acceptChanged) : document;
    }, acceptChanged ? 'Replace smart source' : 'Relink smart source');
  }

  async function placeSmart(linked: boolean) {
    await smartMutation(async (document) => {
      const path = await open({ title: linked ? 'Place linked smart image' : 'Place embedded smart image', multiple: false,
        filters: [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp'] }] });
      return typeof path === 'string' ? importSmartObject(document, path, linked) : document;
    }, linked ? 'Place linked smart object' : 'Place embedded smart object');
  }

  /**
   * Releases pixel buffers no longer reachable from the document or its undo
   * history, so merged and replaced buffers do not accumulate in the session.
   */
  async function releaseUnreferencedPixels() {
    try {
      await retainLayerPixels(layerHistory.reachablePixelIds(), documentId);
    } catch {
      // Reclaiming memory is best effort; a failure never blocks editing.
    }
  }

  /**
   * Renders thumbnails for rows whose content actually changed. The cache key
   * covers everything that can alter a thumbnail, so renaming or selecting a
   * layer never triggers a render.
   */
  async function refreshThumbnails() {
    const document = layerDocument;
    if (!document) return;
    const ownGeneration = thumbnailGeneration;
    const layers = eachLayer(document);
    thumbnailCache.retain(layers.map((layer) => layer.id));

    for (const layer of layers) {
      if (layer.content.type === 'adjustment') continue;
      const key = thumbnailKey(layer, document);
      const cached = thumbnailCache.get(layer.id, key);
      if (cached) {
        if (layerThumbnails[layer.id] !== cached) {
          layerThumbnails = { ...layerThumbnails, [layer.id]: cached };
        }
        continue;
      }
      if (thumbnailCache.isPending(layer.id, key)) continue;
      thumbnailCache.beginPending(layer.id, key);
      try {
        const result = await renderLayerThumbnail(document, layer.id, 68);
        if (ownGeneration !== thumbnailGeneration) return;
        if (result.dataUrl) {
          thumbnailCache.set(layer.id, key, result.dataUrl);
          layerThumbnails = { ...layerThumbnails, [layer.id]: result.dataUrl };
        }
      } catch {
        // A thumbnail is presentation only; the row falls back to a type icon.
      } finally {
        thumbnailCache.endPending(layer.id, key);
      }
    }
  }

  function requireLayerDocument(queuedPanelEdit = false): LayerDocument | null {
    if (!allowWorkspaceMutation(false, queuedPanelEdit)) return null;
    if (!layerDocument) {
      notify('Open an image before editing layers.', 'error');
      return null;
    }
    return layerDocument;
  }

  /** The document as a gesture in progress proposes it. For drawing and display only. */
  function withLayerPreview(document: LayerDocument): LayerDocument {
    return layerPreview ? updateLayer(document, layerPreview.layerId, layerPreview.apply) : document;
  }

  $: panelDocument = layerDocument ? (layerPreview ? withLayerPreview(layerDocument) : layerDocument) : null;

  // ---- Layers-panel edits: every change they commit is the engine's -------------------------------

  /** What a panel edit may ask for besides its plan. */
  interface PanelRunOptions {
    /** A selection mapped to the canvas, for an operation that needs one. */
    selection?: TransactionRequest['selection'];
    /** Writes the edit down for a macro being recorded; sees the document as it was before. */
    recorded?: (before: LayerDocument, result: TransactionResult) => void;
    /** Runs after the result has been committed. */
    after?: (result: TransactionResult) => void;
  }

  /**
   * Makes a Layers-panel edit by asking the engine to, and commits what comes back.
   *
   * `build` is called when this edit's turn comes, with the document as it is then, so an edit
   * queued behind another sees the other's result. The engine runs the plan as one transaction on
   * a private copy, validates after every step, and returns the whole document; that document —
   * not anything computed here — is the next undo entry. Resolves to the result, or null if
   * nothing was committed (the reason has already been shown).
   */
  function runPanelPlan(
    build: (document: LayerDocument) => panel.PanelPlan | null,
    options: PanelRunOptions = {}
  ): Promise<TransactionResult | null> {
    if (!allowWorkspaceMutation(false, true)) return Promise.resolve(null);
    if (!layerDocument) {
      notify('Open an image before editing layers.', 'error');
      return Promise.resolve(null);
    }
    // A gesture still settling belongs before this edit, not after it.
    if (pendingGesture) void flushGesture();
    // Busy from the moment it is queued, so nothing else slips in between two queued edits.
    engineInFlight += 1;
    const turn = async () => {
      try {
        return await executePanelPlan(build, options);
      } finally {
        engineInFlight -= 1;
      }
    };
    const result = engineChain.then(turn, turn);
    engineChain = result.catch(() => undefined);
    return result;
  }

  /** Runs a view change (selecting a layer) after the edits already queued, without refusing it. */
  function afterQueuedEdits(change: () => void) {
    engineInFlight += 1;
    const turn = () => {
      try {
        change();
      } finally {
        engineInFlight -= 1;
      }
    };
    engineChain = engineChain.then(turn, turn);
  }

  async function executePanelPlan(
    build: (document: LayerDocument) => panel.PanelPlan | null,
    options: PanelRunOptions
  ): Promise<TransactionResult | null> {
    const before = layerDocument;
    if (!before) return null;
    const plan = build(before);
    if (!plan) return null;
    const revision = layerRevision;
    try {
      const result = await applyTransaction({
        document: before,
        label: plan.label,
        steps: plan.steps,
        selection: options.selection ?? null,
        origin: 'user'
      });
      if (revision !== layerRevision) {
        notify('The document changed while that was being applied, so it was not applied.', 'error');
        void releaseUnreferencedPixels();
        return null;
      }
      // The engine's document is new all the way down; restore the sharing history relies on.
      const next = { ...result, document: shareUnchanged(before, result.document) };
      const recorded = options.recorded ? () => options.recorded?.(before, next) : undefined;
      if (!commitLayers(next.document, plan.label, plan.coalesceKey, recorded, true)) return null;
      options.after?.(next);
      return next;
    } catch (error) {
      notify(errorMessage(error), 'error');
      void releaseUnreferencedPixels();
      return null;
    }
  }

  /**
   * Shows a gesture's proposed change straight away and commits it through the engine once the
   * gesture pauses or ends, so a drag is drawn live but is one undo step, made by the engine.
   */
  function proposeLayerGesture(
    layerId: string,
    apply: (layer: Layer) => Layer,
    commit: () => Promise<unknown>
  ) {
    if (!allowWorkspaceMutation(false, true) || !layerDocument) return;
    if (pendingGesture && layerPreview && layerPreview.layerId !== layerId) void flushGesture();
    layerPreview = { layerId, apply };
    schedulePreview();
    pendingGesture = commit;
    if (gestureTimer) clearTimeout(gestureTimer);
    gestureTimer = setTimeout(() => void flushGesture(), GESTURE_SETTLE_MS);
  }

  /** Commits what the gesture in progress has proposed, now. */
  async function flushGesture() {
    if (gestureTimer) {
      clearTimeout(gestureTimer);
      gestureTimer = null;
    }
    const commit = pendingGesture;
    pendingGesture = null;
    if (!commit) return;
    try {
      await commit();
    } finally {
      if (!pendingGesture) {
        layerPreview = null;
        schedulePreview();
      }
    }
  }

  /** Drops a gesture's proposal without committing it, as when another document is opened. */
  function abandonGesture() {
    if (gestureTimer) clearTimeout(gestureTimer);
    gestureTimer = null;
    pendingGesture = null;
    layerPreview = null;
  }

  // A replacement pixel buffer (flatten, rasterize, direct edit or project
  // load) is not the image session's original even when its tree is simple.
  function compositeDocument(): LayerDocument | null {
    if (!layerDocument) return null;
    const proposed = withLayerPreview(layerDocument);
    const document = transformPreview
      ? updateLayer(proposed, transformPreview.layerId, (layer) => ({
          ...layer, transform: transformPreview!.transform
        }))
      : proposed;
    const first = document.layers[0];
    return isSimpleDocument(document) && first?.content.type === 'pixel' &&
      first.content.pixelId === originalPixelId ? null : document;
  }

  function selectLayer(id: string, additive = false) {
    // Choosing a layer is a view change; behind queued edits it waits for their results instead of
    // being refused, and so cannot be overwritten by one of them.
    if (engineInFlight > 0) {
      afterQueuedEdits(() => selectLayerNow(id, additive));
      return;
    }
    selectLayerNow(id, additive);
  }

  function selectLayerNow(id: string, additive: boolean) {
    const document = requireLayerDocument(true);
    if (!document) return;

    if (additive) {
      // Extending the selection keeps the clicked layer active and toggles it
      // in and out of the wider set. Grouping several layers at once needs
      // siblings, so a selection that spans parents is trimmed back.
      const current = new Set(selectedLayerIds.length ? selectedLayerIds : [document.activeLayerId ?? '']);
      current.delete('');
      if (current.has(id) && current.size > 1) current.delete(id);
      else current.add(id);
      const parent = parentOf(document, id);
      selectedLayerIds = [...current].filter(
        (candidate) => findLayer(document, candidate) && parentOf(document, candidate) === parent
      );
    } else {
      selectedLayerIds = [id];
    }

    if (document.activeLayerId !== id) {
      // Selecting a layer is a view change, not an edit, so it never enters
      // history and never marks the project dirty.
      layerDocument = { ...document, activeLayerId: id };
      layerHistory.replaceCurrent(layerDocument);
    }
    const layer = findLayer(layerDocument as LayerDocument, id);
    if (layer?.content.type === 'adjustment') editTarget = 'selection';
    else if (editTarget === 'mask' && !layer?.mask) editTarget = 'layer';
  }

  const TOGGLE_OPERATIONS = { visible: 'core.layer.set_visible', locked: 'core.layer.set_locked', collapsed: 'core.layer.set_collapsed' };

  function toggleLayerField(id: string, field: 'visible' | 'locked' | 'collapsed') {
    void runPanelPlan(
      (document) => {
        const layer = findLayer(document, id);
        return layer ? panel.toggleLayerField(layer, field) : null;
      },
      {
        recorded: (before) =>
          recorder.recordOnLayer(before, id, TOGGLE_OPERATIONS[field], { [field]: !findLayer(before, id)?.[field] })
      }
    );
  }

  function renameLayer(id: string, name: string) {
    void runPanelPlan(() => panel.renameLayer(id, name), {
      recorded: (before) => recorder.recordOnLayer(before, id, 'core.layer.rename', { name })
    });
  }

  /**
   * The opacity slider fires on every step of a drag. The step is drawn at once as a proposal and
   * the engine makes the change when the drag pauses or ends (`endLayerOpacity`).
   */
  function setLayerOpacity(id: string, value: number) {
    const opacity = Math.min(1, Math.max(0, value));
    proposeLayerGesture(
      id,
      (layer) => ({ ...layer, opacity }),
      () =>
        runPanelPlan(() => panel.setOpacity(id, opacity), {
          recorded: (before) =>
            recorder.recordOnLayer(before, id, 'core.layer.set_opacity', { opacity }, { gestureKey: `layer-opacity:${id}` })
        })
    );
  }

  function endLayerOpacity() {
    void flushGesture();
  }

  function setLayerBlendMode(id: string, mode: BlendMode) {
    void runPanelPlan(() => panel.setBlendMode(id, mode), {
      recorded: (before) => recorder.recordOnLayer(before, id, 'core.layer.set_blend_mode', { blendMode: mode })
    });
  }

  function reorderLayer(id: string, parentId: string | null, index: number) {
    void runPanelPlan(() => panel.moveLayer(id, parentId, index), {
      recorded: (before) =>
        recorder.recordOnLayer(
          before,
          id,
          'core.layer.move',
          { parent: parentId ? selectorFor(before, parentId).selector : null, index },
          { gestureKey: `layer-move:${id}` }
        )
    });
  }

  async function createLayer(kind: 'pixel' | 'group' | 'adjustment' | 'import') {
    // A new group or pixel layer is the engine's, so it queues behind edits already with the engine.
    const document = requireLayerDocument(kind === 'group' || kind === 'pixel');
    if (!document || layerBusy) return;
    if (kind === 'adjustment') {
      openAdjustmentEditor(null, adjustmentDefinitions[0].build());
      return;
    }
    if (kind === 'group') {
      await runPanelPlan(() => panel.addGroup(), { recorded: () => recorder.record('core.layer.add_group', {}) });
      return;
    }
    if (kind === 'pixel') {
      // The engine registers the empty buffer and puts the layer over it in one transaction, and
      // discards the buffer if anything fails.
      await runPanelPlan(() => panel.addPixelLayer(), { recorded: () => recorder.record('core.layer.add_pixel', {}) });
      return;
    }

    // Placing a file: the backend decodes it into a session buffer (which can take a while, so
    // nothing else may change the document meanwhile); the engine then shows that buffer as a layer.
    let imported: Awaited<ReturnType<typeof importLayerImage>>;
    layerBusy = true;
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: 'Images and camera RAW', extensions: ['png', 'jpg', 'jpeg', 'webp', 'dng'] }]
      });
      if (typeof path !== 'string') return;
      imported = await importLayerImage(path);
    } catch (error) {
      notify(errorMessage(error), 'error');
      return;
    } finally {
      layerBusy = false;
    }
    const placed = await runPanelPlan(() => panel.placeImage(imported));
    // Refused or dropped: no layer shows the decoded buffer, so it must not stay in the session.
    if (!placed) void releaseUnreferencedPixels();
  }

  /** Panel actions the engine makes; they queue behind each other instead of being refused. */
  const ENGINE_ACTIONS: LayerPanelAction[] = [
    'duplicate', 'delete', 'group', 'ungroup', 'reset_transform', 'toggle_pass_through', 'toggle_clipped',
    'mask_white', 'mask_black', 'mask_invert', 'mask_toggle', 'mask_delete'
  ];

  async function handleLayerAction(action: LayerPanelAction, id?: string) {
    const document = requireLayerDocument(ENGINE_ACTIONS.includes(action));
    if (!document) return;
    const layerId = id ?? document.activeLayerId;
    if (!layerId && action !== 'flatten') return;
    const layer = layerId ? findLayer(document, layerId) : null;
    if (!layer && action !== 'flatten') return;

    switch (action) {
      case 'edit_text': selectLayer(layerId as string); beginText(); return;
      case 'rasterize_semantic': await rasterizeSemantic(layerId as string); return;
      case 'convert_smart':
        await smartMutation((document) => convertLayersToSmartObject(document, selectedLayerIds.length > 1 ? selectedLayerIds : [layerId as string]), 'Convert to smart object'); return;
      case 'edit_smart': editSmart(layerId as string); return;
      case 'duplicate_smart_independent': {
        if (layer?.content.type !== 'smart_object') return;
        try {
          const result = duplicateSmartObjectIndependent(document, layer.id);
          if (!result.layer) return;
          if (commitLayers(result.document, 'Make independent smart copy')) selectLayer(result.layer.id);
        } catch (error) {
          notify(errorMessage(error), 'error');
        }
        return;
      }
      case 'duplicate':
        await runPanelPlan(() => panel.duplicateLayer(layerId as string), {
          recorded: (before) => recorder.recordOnLayer(before, layerId as string, 'core.layer.duplicate', {})
        });
        return;
      case 'delete': {
        if (layer?.locked) {
          notify('Unlock this layer before deleting it.', 'error');
          return;
        }
        await runPanelPlan(() => panel.deleteLayer(layerId as string), {
          recorded: (before) => recorder.recordOnLayer(before, layerId as string, 'core.layer.delete', {})
        });
        return;
      }
      case 'group': {
        const targets = selectedLayerIds.length > 1
          ? selectedLayerIds.filter((id) => findLayer(document, id))
          : [layerId as string];
        await runPanelPlan(() => panel.groupLayers(targets), {
          recorded: (before) => recorder.recordOnLayers(before, targets, 'core.layer.group', { name: 'Group' }),
          after: (result) => {
            if (result.lastCreated) selectedLayerIds = [result.lastCreated];
          }
        });
        return;
      }
      case 'ungroup':
        await runPanelPlan(() => panel.ungroupLayer(layerId as string), {
          recorded: (before) => recorder.recordOnLayer(before, layerId as string, 'core.layer.ungroup', {})
        });
        return;
      case 'merge_down':
        await mergeDown(document, layerId as string);
        return;
      case 'flatten':
        await flattenDocument(document);
        return;
      case 'rasterize_transform':
        await rasterizeTransform(document, layerId as string);
        return;
      case 'reset_transform':
        await runPanelPlan(() => panel.resetTransform(layerId as string));
        return;
      case 'flip_horizontal':
      case 'flip_vertical':
        flipActiveLayer(
          action === 'flip_horizontal' ? 'horizontal' : 'vertical',
          layerId as string
        );
        return;
      case 'transform_mode':
        toggleTransformMode();
        return;
      case 'toggle_pass_through':
        // A pass-through group has no blend mode of its own, so the engine also returns the mode to Normal.
        await runPanelPlan((current) => {
          const group = findLayer(current, layerId as string);
          return group?.content.type === 'group' ? panel.togglePassThrough(group) : null;
        });
        return;
      case 'toggle_clipped':
        await runPanelPlan(
          (current) => {
            const target = findLayer(current, layerId as string);
            return target ? panel.toggleClipped(target) : null;
          },
          {
            recorded: (before) =>
              recorder.recordOnLayer(before, layerId as string, 'core.layer.set_clipped', {
                clipped: !(findLayer(before, layerId as string)?.clipped ?? false)
              })
          }
        );
        return;
      case 'edit_adjustment': {
        if (layer?.content.type !== 'adjustment') return;
        openAdjustmentEditor(layer.id, layer.content.operation);
        return;
      }
      default:
        await handleMaskAction(action, document, layerId as string);
    }
  }

  async function handleMaskAction(
    action: LayerPanelAction,
    document: LayerDocument,
    layerId: string
  ) {
    const layer = findLayer(document, layerId);
    if (!layer) return;
    // Switching, inverting, adding and removing a mask are the engine's.
    switch (action) {
      case 'mask_white':
      case 'mask_black':
        await runPanelPlan(() => panel.addMask(layerId, action === 'mask_white'), {
          after: () => {
            editTarget = 'mask';
          }
        });
        return;
      case 'mask_invert':
      case 'mask_toggle':
      case 'mask_delete': {
        if (!layer.mask) return;
        await runPanelPlan(
          (current) => {
            const now = findLayer(current, layerId);
            if (!now?.mask) return null;
            if (action === 'mask_invert') return panel.invertMask(now);
            return action === 'mask_toggle' ? panel.toggleMask(now) : panel.removeMask(layerId);
          },
          {
            after: () => {
              if (action === 'mask_delete' && editTarget === 'mask') editTarget = 'layer';
            }
          }
        );
        return;
      }
      default:
        break;
    }
    // What is left reads or bakes pixels or the selection, which have their own commands.
    if (!allowWorkspaceMutation()) return;
    layerBusy = true;
    try {
      switch (action) {
        case 'mask_from_selection': {
          if (!selectionState.activeMask) {
            notify('Make a selection first.', 'error');
            return;
          }
          const created = await layerMaskFromSelection(
            document,
            layerId,
            (await stageWorkflowGeometry([], operations, selectionState)).selection.activeMask!
          );
          commitLayers(
            updateLayer(document, layerId, (entry) => ({
              ...entry,
              mask: { snapshot: created.snapshot, enabled: true, inverted: false }
            })),
            layer.mask ? 'Replace mask from selection' : 'Mask from selection'
          );
          editTarget = 'mask';
          return;
        }
        case 'mask_load_selection': {
          const loaded = await selectionFromLayerMask(document, layerId);
          const mapped = await stageWorkflowGeometry(operations, [], {
            ...createSelectionState('', document.canvasWidth, document.canvasHeight), activeMask: loaded.snapshot
          });
          const snapshot = mapped.selection.activeMask!;
          const diagnostics = await inspectSelectionMask(snapshot).catch(() => null);
          commitSelectionState({
            ...selectionState,
            activeMask: snapshot,
            activeDiagnostics: diagnostics,
            canvasWidth: snapshot.width,
            canvasHeight: snapshot.height
          }, undefined, true);
          notify('The layer mask is now the active selection.');
          return;
        }
        case 'mask_apply': {
          if (!layer.mask || layer.content.type !== 'pixel') return;
          layerBusy = true;
          const masked = { ...layer, mask: layer.mask };
          const isolated = createDocument(document.canvasWidth, document.canvasHeight, [
            { ...masked, transform: masked.transform, opacity: 1, blendMode: 'normal' }
          ], document.precision ?? 'legacy_srgb8');
          const baked = await mergeLayerPixels(isolated, [masked.id]);
          commitLayers(
            updateLayer(document, layerId, (entry) => ({
              ...entry,
              mask: null,
              transform: resetTransform(entry.transform.interpolation),
              content: {
                type: 'pixel',
                pixelId: baked.pixelId,
                width: baked.width,
                height: baked.height
              }
            })),
            'Apply mask'
          );
          if (editTarget === 'mask') editTarget = 'layer';
          return;
        }
        default:
          return;
      }
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      layerBusy = false;
    }
  }

  /**
   * The pixel layer the transform box acts on, or null when the selection
   * cannot be transformed.
   *
   * Groups and adjustment layers are excluded: a group has no pixels of its
   * own, and an adjustment layer covers the whole canvas by definition.
   */
  function transformTarget(): Layer | null {
    const layer = selectedLayer;
    if (!layer || ['group', 'adjustment'].includes(layer.content.type) || layer.locked) return null;
    return layer;
  }

  function toggleTransformMode() {
    if (!allowWorkspaceMutation()) return;
    if (extractGeometryOperations(operations).length) {
      notify('Reset document geometry before using the on-canvas layer transform handles.', 'error');
      return;
    }
    if (!transformActive && !transformTarget()) {
      notify('Select an unlocked pixel, text, shape or smart layer to transform it.', 'error');
      return;
    }
    cancelTransformGesture();
    semanticTool = 'none';
    textEdit = null;
    transformActive = !transformActive;
  }

  /** Discards an in-flight drag preview without touching history. */
  function cancelTransformGesture() {
    const hadPreview = Boolean(transformPreview);
    transformPreview = null;
    if (hadPreview) schedulePreview();
  }

  /** Follows a drag on the canvas without adding an undo entry. */
  function previewTransform(layerId: string, transform: LayerTransform) {
    if (!allowWorkspaceMutation() || layerDocument?.activeLayerId !== layerId) return;
    transformPreview = { layerId, transform: sanitizeTransform(transform) };
    schedulePreview();
  }

  /**
   * Records a finished transform gesture as one undo step.
   *
   * The coalescing key is the layer, so a drag that emits several commits — a
   * pointer release immediately followed by an arrow-key nudge, say — folds
   * into one entry, exactly as an opacity drag already does.
   */
  function commitTransform(layerId: string, transform: LayerTransform, label: string) {
    const document = requireLayerDocument();
    if (!document) return;
    transformPreview = null;
    const next = sanitizeTransform(transform);
    const layer = findLayer(document, layerId);
    if (!layer) return;
    if (JSON.stringify(layer.transform) === JSON.stringify(next)) return;
    commitLayers(
      updateLayer(document, layerId, (entry) => ({ ...entry, transform: next })),
      label,
      `layer-transform:${layerId}`
    );
  }

  function nudgeActiveLayer(dx: number, dy: number) {
    const layer = transformTarget();
    if (!layer) return;
    commitTransform(layer.id, nudgeTransform(layer.transform, dx, dy), 'Move layer');
  }

  function flipActiveLayer(axis: 'horizontal' | 'vertical', layerId: string) {
    const document = requireLayerDocument();
    const layer = document ? findLayer(document, layerId) : null;
    if (!document || !layer) return;
    if (['group', 'adjustment'].includes(layer.content.type) || layer.locked) {
      notify('Select an unlocked pixel, text, shape or smart layer to flip it.', 'error');
      return;
    }
    commitLayers(
      updateLayer(document, layerId, (entry) => ({
        ...entry,
        transform: flipTransform(entry.transform, axis)
      })),
      axis === 'horizontal' ? 'Flip layer horizontally' : 'Flip layer vertically'
    );
  }

  async function mergeDown(document: LayerDocument, layerId: string) {
    const path = pathTo(document, layerId);
    if (!path || path[path.length - 1] === 0) {
      notify('There is no layer beneath this one to merge into.', 'error');
      return;
    }
    const parentId = parentOf(document, layerId);
    const siblings = parentId
      ? childrenOf(findLayer(document, parentId) as Layer)
      : document.layers;
    const index = path[path.length - 1];
    const below = siblings[index - 1];
    if (!below) return;
    // Cheap, and says why before anything is sent. The engine checks it again.
    const mergeProblem = mergeSafetyProblem(document, [below.id, layerId]);
    if (mergeProblem) {
      notify(mergeProblem, 'error');
      return;
    }

    layerBusy = true;
    const revision = layerRevision;
    try {
      // One transaction: the merge and the tree change happen together or not at
      // all, and the buffer it made is discarded by the engine if it fails.
      const result = await applyTransaction({
        document,
        label: 'Merge down',
        steps: [{ op: 'core.layer.merge_down', params: { selector: { type: 'id', id: layerId } } }],
        origin: 'user'
      });
      if (revision !== layerRevision) return;
      commitLayers(result.document, 'Merge down', undefined,
        () => recorder.recordOnLayer(document, layerId, 'core.layer.merge_down', {}));
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      layerBusy = false;
    }
  }

  async function flattenDocument(document: LayerDocument) {
    if (document.layers.length === 0) return;
    layerBusy = true;
    const revision = layerRevision;
    try {
      const result = await applyTransaction({
        document,
        label: 'Flatten image',
        steps: [{ op: 'core.document.flatten', params: {} }],
        origin: 'user'
      });
      if (revision !== layerRevision) return;
      commitLayers(result.document, 'Flatten image', undefined, () => recorder.record('core.document.flatten', {}));
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      layerBusy = false;
    }
  }

  async function rasterizeTransform(document: LayerDocument, layerId: string) {
    if (findLayer(document, layerId)?.content.type !== 'pixel') { await rasterizeSemantic(layerId); return; }
    layerBusy = true;
    // A rasterize renders on a worker thread. If the document changed while it
    // ran, the buffer it produced describes a document that no longer exists,
    // so applying it would silently undo whatever happened in between.
    const revision = layerRevision;
    try {
      const baked = await rasterizeLayerTransform(document, layerId);
      if (revision !== layerRevision) {
        notify('The document changed while that rasterized, so it was not applied.', 'error');
        return;
      }
      commitLayers(
        updateLayer(document, layerId, (entry) => ({
          ...entry,
          // Bake transform + mask only; retain opacity and blend mode so they
          // combine with the surrounding stack exactly once.
          transform: resetTransform(entry.transform.interpolation),
          mask: null,
          content: {
            type: 'pixel',
            pixelId: baked.pixelId,
            width: baked.width,
            height: baked.height
          }
        })),
        'Rasterize transform'
      );
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      layerBusy = false;
    }
  }

  function openAdjustmentEditor(
    layerId: string | null,
    operation: import('./lib/types/editor').BaseEditOperation
  ) {
    if (!allowWorkspaceMutation()) return;
    adjustmentLayerId = layerId;
    adjustmentMode = layerId ? 'edit' : 'create';
    adjustmentDraft = operation;
  }

  function closeAdjustmentEditor() {
    adjustmentDraft = null;
    adjustmentLayerId = null;
  }

  /**
   * Live-previews an adjustment while its dialog is open. Editing an existing
   * layer commits through history with a coalescing key so a slider drag stays
   * one undo step; creating one only updates the draft until it is confirmed.
   */
  function updateAdjustmentDraft(
    operation: import('./lib/types/editor').BaseEditOperation,
    coalesceKey?: string
  ) {
    if (!allowWorkspaceMutation(false, true)) return;
    adjustmentDraft = operation;
    const document = layerDocument;
    const layerId = adjustmentLayerId;
    if (!document || !layerId) return;
    // The new setting is drawn at once; the engine makes the change when the slider pauses or the dialog closes.
    proposeLayerGesture(
      layerId,
      (layer) => (layer.content.type === 'adjustment' ? { ...layer, content: { type: 'adjustment', operation } } : layer),
      () => runPanelPlan(() => panel.updateAdjustment(layerId, operation, coalesceKey))
    );
  }

  async function confirmAdjustment(operation: import('./lib/types/editor').BaseEditOperation) {
    if (!allowWorkspaceMutation(false, true)) return;
    const document = layerDocument;
    if (!document) {
      closeAdjustmentEditor();
      return;
    }
    if (adjustmentLayerId) {
      await flushGesture();
      layerHistory.endCoalescing();
      closeAdjustmentEditor();
      return;
    }
    const name = definitionFor(operation.type)?.label ?? 'Adjustment';
    closeAdjustmentEditor();
    await runPanelPlan(() => panel.addAdjustment(operation, name), {
      recorded: () => recorder.record('core.layer.add_adjustment', { operation, name })
    });
  }

  /** Closing the dialog keeps what was already changed, as it always has; it only waits for the last slider move. */
  async function cancelAdjustment() {
    await flushGesture();
    layerHistory.endCoalescing();
    closeAdjustmentEditor();
  }

  /**
   * Routes a global adjustment according to the panel's target selector.
   * `document` preserves the pre-Phase-8 behaviour exactly and stays the default.
   */
  function routeAdjustment(operation: EditOperation, applyToDocument: () => boolean): boolean {
    if (!allowWorkspaceMutation()) return false;
    if (adjustmentTarget === 'document' || !layerDocument) return applyToDocument();
    const base = operation.type === 'masked' ? operation.operation : operation;
    if (adjustmentTarget === 'adjustmentLayer') {
      if (!definitionFor(base.type)) {
        notify('That adjustment cannot become an adjustment layer yet.', 'error');
        return applyToDocument();
      }
      const name = definitionFor(base.type)?.label ?? base.type;
      // Made by the engine; the caller does not wait for the outcome, which is reported either way.
      void runPanelPlan(() => panel.addAdjustment(base, name), {
        recorded: () => recorder.record('core.layer.add_adjustment', { operation: base, name })
      });
      return true;
    }
    void applyOperationsDestructively(base);
    return true;
  }

  async function applyOperationsDestructively(
    operation: import('./lib/types/editor').BaseEditOperation
  ) {
    if (!allowWorkspaceMutation()) return;
    const document = layerDocument;
    const layerId = document?.activeLayerId;
    if (!document || !layerId) return;
    const layer = findLayer(document, layerId);
    if (layer?.content.type !== 'pixel') {
      notify('Select a pixel layer to apply this adjustment directly.', 'error');
      return;
    }
    layerBusy = true;
    try {
      const result = await applyOperationsToLayer(document, layerId, [operation]);
      commitLayers(
        updateLayer(document, layerId, (entry) => ({
          ...entry,
          content: {
            type: 'pixel',
            pixelId: result.pixelId,
            width: result.width,
            height: result.height
          }
        })),
        'Apply to layer',
        undefined,
        () => recorder.recordOnLayer(document, layerId, 'core.layer.apply_edit', { operations: [operation] })
      );
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      layerBusy = false;
    }
  }

  async function saveProject(saveAs: boolean) {
    const document = layerDocument;
    if (!document || !allowWorkspaceMutation()) return;
    cancelTransformGesture();
    const ownDocument = documentId;
    const revision = layerRevision;
    layerBusy = true;
    try {
      let target = projectPath;
      if (saveAs || !target) {
        const chosen = await save({
          defaultPath: `${(metadata?.filename ?? 'project').replace(/\.[^.]+$/, '')}.photoforge`,
          filters: [{ name: 'PhotoForge project', extensions: ['photoforge'] }]
        });
        if (typeof chosen !== 'string') return;
        target = chosen;
      }
      const result = await saveLayerProject(
        target,
        document,
        cloneOperations(operations),
        projectCreatedAt || timestamp(),
        timestamp()
      );
      if (documentId !== ownDocument || layerRevision !== revision) {
        notify('The saved snapshot is older than the current document; current edits remain unsaved.', 'error');
        return;
      }
      projectPath = result.outputPath;
      projectDirty = false;
      await clearRecoverySnapshots();
      notify(`Project saved (${formatBytes(result.bytes)})`);
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      layerBusy = false;
    }
  }

  /**
   * Opens a Photoshop document (PSD or PSB) as a new, unsaved layered document and shows
   * what was approximated or left out. The file itself is never changed.
   */
  async function importPhotoshop(path: string) {
    if (!allowWorkspaceMutation() || !(await confirmDiscardChanges()) || !allowWorkspaceMutation()) return;
    cancelTransformGesture();
    opening = true;
    try {
      const ownRequest = ++requestId;
      activeOpenRequest = ownRequest;
      const result = await importPsdDocument(path, ownRequest);
      if (!result.project.isCurrent || activeOpenRequest !== ownRequest) return;
      // No project path: Save asks where to put the PhotoForge project, not over the PSD.
      installProject(result.project, null);
      const fileName = result.project.metadata.filename;
      psdReport = { report: result.report, fileName, mode: 'import' };
      notify(importSentence(fileName, result.report));
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      opening = false;
      if (previewQueued) void drainPreviewQueue();
    }
  }

  /** Opens an SVG as a document of shape layers, with a report of what was left out. */
  async function importSvg(path: string) {
    if (!allowWorkspaceMutation() || !(await confirmDiscardChanges()) || !allowWorkspaceMutation()) return;
    cancelTransformGesture();
    opening = true;
    try {
      const ownRequest = ++requestId;
      activeOpenRequest = ownRequest;
      const result = await importSvgDocument(path, ownRequest);
      if (!result.project.isCurrent || activeOpenRequest !== ownRequest) return;
      // No project path: Save asks where to put the PhotoForge project, not over the SVG.
      installProject(result.project, null);
      const fileName = result.project.metadata.filename;
      psdReport = { report: result.report, fileName, mode: 'import' };
      notify(svgImportSentence(fileName, result.report));
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      opening = false;
      if (previewQueued) void drainPreviewQueue();
    }
  }

  /**
   * Opens an OpenEXR file as a new, unsaved high-precision document: scene-linear light, with
   * premultiplied alpha made straight and the file's primaries converted to sRGB's.
   */
  async function importExr(path: string) {
    if (!allowWorkspaceMutation() || !(await confirmDiscardChanges()) || !allowWorkspaceMutation()) return;
    cancelTransformGesture();
    opening = true;
    try {
      const ownRequest = ++requestId;
      activeOpenRequest = ownRequest;
      const result = await importExrDocument(path, ownRequest);
      if (!result.project.isCurrent || activeOpenRequest !== ownRequest) return;
      // No project path: Save asks where to put the PhotoForge project, not over the EXR.
      installProject(result.project, null);
      const fileName = result.project.metadata.filename;
      psdReport = { report: result.report, fileName, mode: 'import' };
      notify(exrImportSentence(fileName, result.report));
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      opening = false;
      if (previewQueued) void drainPreviewQueue();
    }
  }

  /**
   * Opens a TIFF file as a new, unsaved document: 8-bit and sRGB stays 8-bit, deeper or
   * wider-gamut pictures become high-precision documents converted through their profile.
   */
  async function importTiff(path: string) {
    if (!allowWorkspaceMutation() || !(await confirmDiscardChanges()) || !allowWorkspaceMutation()) return;
    cancelTransformGesture();
    opening = true;
    try {
      const ownRequest = ++requestId;
      activeOpenRequest = ownRequest;
      const result = await importTiffDocument(path, ownRequest);
      if (!result.project.isCurrent || activeOpenRequest !== ownRequest) return;
      // No project path: Save asks where to put the PhotoForge project, not over the TIFF.
      installProject(result.project, null);
      const fileName = result.project.metadata.filename;
      psdReport = { report: result.report, fileName, mode: 'import' };
      notify(tiffImportSentence(fileName, result.report));
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      opening = false;
      if (previewQueued) void drainPreviewQueue();
    }
  }

  /**
   * Puts the active layer (or, merged, everything visible with the document's edits) on the system
   * clipboard as a picture, limited to the selection if there is one. The document is not changed.
   */
  async function copyPicture(merged: boolean) {
    const document = layerDocument;
    if (!document || !metadata || layerBusy || opening) return;
    const layerId = merged ? null : (document.activeLayerId ?? null);
    if (!merged && !layerId) {
      notify('Select a layer first, or copy the merged picture.', 'error');
      return;
    }
    layerBusy = true;
    try {
      let selection = selectionState.activeMask;
      if (selection && !merged) {
        // A layer is copied as it sits on the canvas, so the selection is taken to canvas space,
        // as for a mask made from it.
        selection = (await stageWorkflowGeometry([], operations, selectionState)).selection.activeMask ?? null;
      }
      const result = await copyToClipboard(document, cloneOperations(operations), layerId, selection);
      notify(copySentence(result));
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      layerBusy = false;
    }
  }

  /**
   * Places the picture on the clipboard as a new layer; with no document open, opens it as one.
   */
  async function pasteFromClipboard() {
    if (!layerDocument || !metadata) {
      await newFromClipboard();
      return;
    }
    if (!allowWorkspaceMutation()) return;
    let pasted: Awaited<ReturnType<typeof pasteClipboardImage>>;
    layerBusy = true;
    try {
      pasted = await pasteClipboardImage();
    } catch (error) {
      notify(errorMessage(error), 'error');
      return;
    } finally {
      layerBusy = false;
    }
    const placed = await runPanelPlan(() => panel.placeImage(pasted));
    if (!placed) {
      // Nothing was committed and the reason, if there is one, is already on screen; saying the
      // picture was pasted would overwrite it. No layer shows the buffer, so let it go.
      void releaseUnreferencedPixels();
      return;
    }
    notify(pasteSentence(pasted));
  }

  /** Opens the picture on the clipboard as a new, unsaved document. */
  async function newFromClipboard() {
    if (!allowWorkspaceMutation() || !(await confirmDiscardChanges()) || !allowWorkspaceMutation()) return;
    cancelTransformGesture();
    opening = true;
    try {
      const ownRequest = ++requestId;
      activeOpenRequest = ownRequest;
      const result = await openClipboardImage(ownRequest);
      if (!result.isCurrent || activeOpenRequest !== ownRequest) return;
      // No project path: Save asks where to put the PhotoForge project.
      installProject(result, null);
      // The clipboard will not keep it, and there is no file: replacing or closing it must ask.
      projectDirty = true;
      notify(`Opened the ${result.canvasWidth} × ${result.canvasHeight} picture from the clipboard as a new document.`);
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      opening = false;
      if (previewQueued) void drainPreviewQueue();
    }
  }

  async function openProject() {
    if (!allowWorkspaceMutation()) return;
    cancelTransformGesture();
    opening = true;
    try {
      const chosen = await open({
        multiple: false,
        filters: [{ name: 'PhotoForge project', extensions: ['photoforge'] }]
      });
      if (typeof chosen !== 'string' || !(await confirmDiscardChanges())) return;
      const ownRequest = ++requestId;
      activeOpenRequest = ownRequest;
      const result = await loadLayerProject(chosen, ownRequest);
      if (!result.isCurrent || activeOpenRequest !== ownRequest) return;
      installProject(result, chosen);
      notify(`Project opened (${result.document.layers.length} top-level layers)`);
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      opening = false;
      if (previewQueued) void drainPreviewQueue();
    }
  }

  function installProject(result: import('./lib/layers/types').ProjectLoadResult, path: string | null) {
    persistSelectionState();
    invalidateGeometryCommits();
    closeRefineState();
    maskRequestId += 1;
    analysisRequestId += 1;
    analyzing = false;
    rawSource = null;
    rawDevelopment = null;
    stopMaskProgress();
    documentId = result.documentId;
    metadata = result.metadata;
    originalPixelId = null;
    originalUrl = result.originalPreviewDataUrl;
    previewUrl = result.previewDataUrl;
    operations = history.replace(result.operations);
    const geometry = extractGeometryOperations(operations);
    const dimensions = computeStageDimensions(result.canvasWidth, result.canvasHeight, geometry);
    selectionState = selectionHistory.replace({
      ...createSelectionState('', dimensions.width, dimensions.height),
      geometryOperations: geometry,
      geometryFingerprint: geometryFingerprint(geometry)
    });
    historyEvents = [];
    redoEvents = [];
    analysis = null;
    comparison = false;
    zoom = 100;
    startLayerDocument(result.document, path, result.createdAt);
    syncHistoryActions();
    schedulePreview();
    void requestAnalysis(result.documentId);
  }

  /** Returns false when the user chooses to keep unsaved layer work. */
  function cancelClose() {
    closePrompt = null;
  }

  /**
   * Closes the window past the confirmation.
   *
   * `destroy` rather than `close`, because `close` raises another close request
   * and would land back in the handler above.
   */
  async function confirmClose() {
    closePrompt = null;
    try {
      await getCurrentWindow().destroy();
    } catch (error) {
      notify(errorMessage(error), 'error');
    }
  }

  /**
   * Asks, in the page, before unsaved work is let go. Resolves true at once when there is nothing
   * unsaved. One question at a time: a second ask while one is open is answered "no".
   */
  function confirmDiscardChanges(): Promise<boolean> {
    if (!projectDirty) return Promise.resolve(true);
    if (discardPrompt) return Promise.resolve(false);
    return new Promise<boolean>((resolve) => {
      discardPrompt = resolve;
    });
  }

  function answerDiscard(discard: boolean) {
    const answer = discardPrompt;
    discardPrompt = null;
    answer?.(discard);
  }

  /** Focuses the safe choice of a question when it appears. */
  function focusOnMount(node: HTMLElement) {
    node.focus();
  }

  /** How often an unsaved document is snapshotted to the local recovery folder. */
  const RECOVERY_INTERVAL_MS = 90_000;

  function startRecoveryTimer() {
    if (recoveryTimer) clearInterval(recoveryTimer);
    recoveryTimer = setInterval(() => void captureRecoverySnapshot(), RECOVERY_INTERVAL_MS);
  }

  /**
   * Writes a bounded recovery snapshot of the working document.
   *
   * Snapshots go to PhotoForge's own local folder under their own extension;
   * the user's project file is never written to, and nothing leaves the machine.
   */
  async function captureRecoverySnapshot() {
    if (!layerDocument || !projectDirty || recoveryBusy || exporting || layerBusy || opening ||
      selectionBusy || geometryMutationBusy || refineOriginalMask || transformPreview) return;
    recoveryBusy = true;
    try {
      const snapshot = await writeRecoverySnapshot(
        layerDocument,
        cloneOperations(operations),
        projectPath,
        documentTitle || metadata?.filename || 'Untitled',
        timestamp(),
        documentId
      );
      recoveryPaths.add(snapshot.snapshotPath);
    } catch {
      // Recovery is best effort and must never interrupt editing.
    } finally {
      recoveryBusy = false;
    }
  }

  /** Drops recovery snapshots once the work they protected has been saved. */
  async function clearRecoverySnapshots() {
    for (const path of [...recoveryPaths]) {
      try {
        await discardRecoverySnapshot(path);
        recoveryPaths.delete(path);
      } catch {
        // Keep the saved document's path for a later cleanup attempt. Other
        // documents' recovery snapshots must never be deleted by this save.
      }
    }
  }

  /** Offers the newest snapshot after an abnormal exit left one behind. */
  async function checkForRecovery() {
    try {
      const { snapshots } = await listRecoverySnapshots();
      recoveryOffer = snapshots.at(-1) ?? null;
    } catch {
      recoveryOffer = null;
    }
  }

  async function acceptRecovery() {
    const offer = recoveryOffer;
    if (!offer || !allowWorkspaceMutation() || !(await confirmDiscardChanges()) || !allowWorkspaceMutation()) return;
    opening = true;
    try {
      const ownRequest = ++requestId;
      activeOpenRequest = ownRequest;
      const result = await restoreRecoverySnapshot(offer.snapshotPath, ownRequest);
      if (!result.isCurrent || activeOpenRequest !== ownRequest) return;
      installProject(result, offer.projectPath);
      recoveryOffer = null;
      recoveryPaths.add(offer.snapshotPath);
      // Recovered work has not been saved anywhere the user chose, so it stays
      // marked unsaved until they save it themselves.
      projectDirty = true;
      syncHistoryActions();
      schedulePreview();
      notify(`Recovered ${offer.documentName}. Save it to keep the recovered work.`);
    } catch (error) {
      unreadableRecoveryPath = offer.snapshotPath;
      notify(errorMessage(error), 'error');
    } finally {
      opening = false;
      if (previewQueued) void drainPreviewQueue();
    }
  }

  async function dismissRecovery() {
    if (opening || layerBusy || recoveryBusy) return;
    const offer = recoveryOffer;
    recoveryOffer = null;
    if (!offer) return;
    try {
      // If it would not open, the autosaves before it may be all that is left of the work.
      await discardRecoverySnapshot(offer.snapshotPath, offer.snapshotPath === unreadableRecoveryPath);
    } catch {
      // The snapshot is already gone.
    }
  }

  function setNumeric(
    type: OperationType,
    value: number,
    defaultValue: number,
    build: (input: number) => EditOperation
  ) {
    const enabled = Math.abs(value - defaultValue) > 0.0001;
    const operation = build(value);
    // Only a change that actually turns the adjustment on can be redirected to a
    // layer; returning to the default belongs to the document pipeline so the
    // existing control keeps behaving as its own reset.
    if (enabled && adjustmentTarget !== 'document') {
      routeAdjustment(operation, () =>
        commit(replaceOperation(operations, operation, enabled), type)
      );
      return;
    }
    commit(replaceOperation(operations, operation, enabled), type);
  }

  function toggle(operation: EditOperation) {
    const enabled = !operations.some((candidate) => operationType(candidate) === operationType(operation));
    if (enabled && adjustmentTarget !== 'document') {
      routeAdjustment(operation, () => commit(replaceOperation(operations, operation, enabled)));
      return;
    }
    commit(replaceOperation(operations, operation, enabled));
  }

  function setRestoration(
    operation: EditOperation,
    enabled: boolean,
    coalesceKey?: string
  ) {
    if (enabled && adjustmentTarget !== 'document') {
      routeAdjustment(operation, () =>
        commit(replaceOperation(operations, operation, enabled), coalesceKey)
      );
      return;
    }
    commit(replaceOperation(operations, operation, enabled), coalesceKey);
  }

  function rotate(delta: number) {
    const current = valueFor(operations, 'rotate', 0);
    let degrees = (current + delta) % 360;
    if (degrees < 0) degrees += 360;
    commit(replaceOperation(operations, { type: 'rotate', degrees }, degrees !== 0));
  }

  function undo() {
    if (!allowWorkspaceMutation()) return;
    abandonGesture();
    const kind = historyEvents.at(-1);
    if (!kind) return;
    recorder.skip('Undo');
    const stacks = historyEventStacks(kind);
    if ((stacks.edit && !history.canUndo) ||
      (stacks.selection && !selectionHistory.canUndo) ||
      (stacks.layer && !layerHistory.canUndo)) {
      resetHistoryAtCurrentState();
      syncHistoryActions();
      notify('History was reset because its paired snapshots were unavailable.', 'error');
      return;
    }
    historyEvents = historyEvents.slice(0, -1);
    history.endCoalescing();
    selectionHistory.endCoalescing();
    layerHistory.endCoalescing();
    if (stacks.edit) operations = history.undo();
    if (stacks.selection) selectionState = selectionHistory.undo();
    if (stacks.layer) layerDocument = layerHistory.undo();
    afterHistoryNavigation(stacks);
    redoEvents = [...redoEvents, kind];
    syncHistoryActions();
  }

  function redo() {
    if (!allowWorkspaceMutation()) return;
    abandonGesture();
    const kind = redoEvents.at(-1);
    if (!kind) return;
    recorder.skip('Redo');
    const stacks = historyEventStacks(kind);
    if ((stacks.edit && !history.canRedo) ||
      (stacks.selection && !selectionHistory.canRedo) ||
      (stacks.layer && !layerHistory.canRedo)) {
      resetHistoryAtCurrentState();
      syncHistoryActions();
      notify('Redo history was reset because its paired snapshots were unavailable.', 'error');
      return;
    }
    redoEvents = redoEvents.slice(0, -1);
    history.endCoalescing();
    selectionHistory.endCoalescing();
    layerHistory.endCoalescing();
    if (stacks.edit) operations = history.redo();
    if (stacks.selection) selectionState = selectionHistory.redo();
    if (stacks.layer) layerDocument = layerHistory.redo();
    afterHistoryNavigation(stacks);
    historyEvents = [...historyEvents, kind];
    reconcileHistoryRetention();
    syncHistoryActions();
  }

  function afterHistoryNavigation(stacks: ReturnType<typeof historyEventStacks>) {
    transformPreview = null;
    if (stacks.selection) persistSelectionState();
    if (stacks.edit || stacks.layer) {
      layerRevision += 1;
      projectDirty = Boolean(layerDocument);
      schedulePreview();
    }
    if (stacks.layer) {
      selectedLayerIds = selectedLayerIds.filter((id) => layerDocument && findLayer(layerDocument, id));
      void refreshThumbnails();
    }
    void releaseUnreferencedPixels();
  }

  function undoSelectionOnly() {
    if (!selectionPanelHistory.canUndo) return;
    undo();
  }

  function redoSelectionOnly() {
    if (!selectionPanelHistory.canRedo) return;
    redo();
  }

  function reset() {
    if (!allowWorkspaceMutation()) return;
    if (!metadata || operations.length === 0) return;
    commitGlobal([]);
  }

  function applyPreset(presetOperations: EditOperation[]) {
    commit(presetOperations);
  }

  function applyGuidedPlan(plan: EditPlan): boolean | Promise<boolean> {
    // A planner proposes; it never decides. The engine holds it to the relative
    // selectors and the operations that are suggestions.
    return applyLayerPlan(plan.operations, plan.layerSteps ?? [], 'planner');
  }

  function applyWorkflow(workflow: Workflow): boolean | Promise<boolean> {
    return applyLayerPlan(workflow.operations, workflow.layerSteps ?? [], 'automation');
  }

  async function stageWorkflowGeometry(next: EditOperation[], before: EditOperation[], selection: SelectionState) {
    if (!metadata) throw new Error('Open a document first.');
    if (geometryFingerprint(extractGeometryOperations(next)) === geometryFingerprint(extractGeometryOperations(before))) {
      return { operations: cloneOperations(next), selection: structuredClone(selection) };
    }
    const plan = planGeometryRemap(metadata.width, metadata.height, before, next, selection);
    for (const embedded of plan.newEmbeddedMasks) await validateMaskSnapshot(embedded.mask);
    const ownRequest = ++maskRequestId;
    const result = await remapSelectionMasks({
      oldGeometry: plan.oldGeometry, newGeometry: plan.newGeometry, items: plan.items,
      documentId, requestId: ownRequest
    });
    return applyGeometryRemap(plan, next, selection,
      validateGeometryRemapResult(plan, result, documentId, ownRequest));
  }

  async function applyLayerPlan(nextOperations: EditOperation[], steps: LayerWorkflowStep[], origin: OperationOrigin): Promise<boolean> {
    if (!steps.length) return commitGlobal(nextOperations);
    const document = layerDocument;
    if (!document || !allowWorkspaceMutation()) return false;
    cancelTransformGesture();
    const ownDocument = documentId;
    const revision = layerRevision;
    const selectionBefore = structuredClone(selectionState);
    const operationsBefore = cloneOperations(operations);
    const profile = exportProfile;
    layerBusy = true;
    try {
      let outputPath: string | null = null;
      if (steps.some((step) => step.type === 'export_composite')) {
        outputPath = await save({
          title: 'Workflow composite export',
          defaultPath: `${(metadata?.filename ?? 'image').replace(/\.[^.]+$/, '')}-workflow.png`,
          filters: [{ name: 'PNG image', extensions: ['png'] }, { name: 'JPEG image', extensions: ['jpg', 'jpeg'] },
            { name: 'WebP image', extensions: ['webp'] }]
        });
        if (!outputPath) return false;
      }
      // Layer masks live before the document geometry pipeline. Map the
      // selection back to that canvas, independently of the new global edits.
      const layerSelection = steps.some((step) => step.type === 'create_mask_from_selection')
        ? (await stageWorkflowGeometry([], operationsBefore, selectionBefore)).selection.activeMask
        : selectionBefore.activeMask;
      const staged = await stageWorkflowGeometry(nextOperations, operationsBefore, selectionBefore);
      const next = await executeLayerWorkflow(document, steps, layerSelection, {
        transact: applyTransaction,
        export: (current) => exportLayerComposite(outputPath!, current, staged.operations, profile, undefined, $metadataPolicy)
      }, origin);
      if (documentId !== ownDocument || layerRevision !== revision ||
        JSON.stringify(selectionState) !== JSON.stringify(selectionBefore) ||
        JSON.stringify(operations) !== JSON.stringify(operationsBefore)) {
        throw new Error('The document changed during workflow replay; no edits were committed.');
      }
      history.endCoalescing();
      selectionHistory.endCoalescing();
      layerHistory.endCoalescing();
      const editChanged = JSON.stringify(operations) !== JSON.stringify(staged.operations);
      const selectionChanged = JSON.stringify(selectionState) !== JSON.stringify(staged.selection);
      const layerChanged = JSON.stringify(document) !== JSON.stringify(next);
      operations = history.commit(staged.operations);
      selectionState = selectionHistory.commit(staged.selection);
      if (layerChanged) layerDocument = layerHistory.commit(next, 'Apply layer workflow');
      const event = historyEventForChanges(editChanged, selectionChanged, layerChanged);
      if (editChanged !== history.lastCommitCreatedEntry || selectionChanged !== selectionHistory.lastCommitCreatedEntry) {
        resetHistoryAtCurrentState();
        layerRevision += 1;
        projectDirty = true;
      } else if (event) recordHistoryMutation(event, true);
      selectedLayerIds = layerDocument?.activeLayerId ? [layerDocument.activeLayerId] : [];
      persistSelectionState();
      syncHistoryActions();
      schedulePreview();
      void refreshThumbnails();
      return true;
    } catch (error) {
      notify(errorMessage(error), 'error');
      return false;
    } finally {
      // Also releases any immutable worker outputs from an aborted replay.
      await releaseUnreferencedPixels();
      layerBusy = false;
    }
  }

  function persistSelectionState() {
    if (!selectionState.documentKey) return;
    const persisted = saveSelectionSession(selectionState);
    if (!persisted && !selectionPersistenceWarningShown) {
      selectionPersistenceWarningShown = true;
      notify('This mask set exceeds bounded session storage; export important masks as local files.', 'error');
    }
  }

  function setSelectionTool(tool: SelectionTool) {
    commitSelectionState({ ...selectionState, tool });
  }

  function updateSelectionState(next: SelectionState, coalesceKey?: string) {
    if (!next.activeMask && next.applyScope !== 'global') next = { ...next, applyScope: 'global' };
    commitSelectionState(next, coalesceKey);
  }

  async function refreshActiveMaskDiagnostics() {
    if (!selectionState.activeMask) return;
    const inspectedChecksum = selectionState.activeMask.checksum;
    try {
      const diagnostics = await inspectSelectionMask(selectionState.activeMask);
      if (selectionState.activeMask?.checksum === inspectedChecksum) {
        selectionState = { ...selectionState, activeDiagnostics: diagnostics };
        persistSelectionState();
      }
    } catch (error) {
      if (selectionState.activeMask?.checksum !== inspectedChecksum) return;
      selectionState = selectionHistory.replace(
        setActiveMask(selectionState, null, null)
      );
      syncHistoryActions();
      notify(errorMessage(error), 'error');
    }
  }

  async function handleSelectionGesture(gesture: SelectionGesture) {
    if (!metadata || !allowWorkspaceMutation()) return;
    if (editTarget === 'mask') {
      await paintLayerMask(gesture);
      return;
    }
    const mutationGuard = createWorkspaceMutationGuard(documentId, operations, selectionState);
    const configuredMode = operationModeFromModifiers(
      selectionState.mode,
      gesture.shiftKey,
      gesture.altKey
    );
    const mode = gesture.tool === 'eraser' ? 'subtract' : configuredMode;
    const ownRequest = ++maskRequestId;
    selectionBusy = true;
    startMaskProgress(ownRequest, selectionToolLabel(gesture.tool));
    try {
      let result: MaskResult;
      if (gesture.tool === 'magic_wand') {
        result = await magicWandSelection({
          point: gesture.points[0],
          options: {
            tolerance: selectionState.settings.wandTolerance,
            connectivity: selectionState.settings.wandConnectivity,
            antiAlias: selectionState.settings.wandAntiAlias,
            contiguous: selectionState.settings.wandContiguous
          },
          mode,
          base: selectionState.activeMask,
          sampleMerged: selectionState.settings.sampleMerged,
          layerDocument,
          operations: cloneOperations(operations),
          documentId,
          requestId: ownRequest
        });
      } else if (gesture.tool === 'color_range') {
        result = await colorRangeSelection({
          samples: gesture.points,
          options: {
            tolerance: selectionState.settings.colorTolerance,
            luminanceSensitivity: selectionState.settings.luminanceSensitivity,
            hueSensitivity: selectionState.settings.hueSensitivity,
            saturationSensitivity: selectionState.settings.saturationSensitivity
          },
          mode,
          base: selectionState.activeMask,
          sampleMerged: selectionState.settings.sampleMerged,
          layerDocument,
          operations: cloneOperations(operations),
          documentId,
          requestId: ownRequest
        });
      } else {
        const shape = selectionShape(gesture);
        if (!shape) return;
        result = await rasterizeSelection({
          width: selectionCanvasWidth,
          height: selectionCanvasHeight,
          shape,
          mode,
          base: selectionState.activeMask,
          documentId,
          requestId: ownRequest
        });
      }
      acceptMaskResult(result, gesture.tool, mutationGuard);
    } catch (error) {
      if (ownRequest === maskRequestId && !isMaskCancellation(error)) notify(errorMessage(error), 'error');
    } finally {
      if (ownRequest === maskRequestId) {
        selectionBusy = false;
        finishMaskProgress(ownRequest);
      }
    }
  }

  /** Asks an installed selection model for the subject of the picture as it is shown. */
  async function selectSubject(modelId: string) {
    if (!metadata) return;
    // A slider change still settling is on screen already, so it is made before the model looks.
    if (pendingGesture) await flushGesture();
    if (!allowWorkspaceMutation()) return;
    const mutationGuard = createWorkspaceMutationGuard(documentId, operations, selectionState);
    const ownRevision = layerRevision;
    const ownRequest = ++maskRequestId;
    selectionBusy = true;
    startMaskProgress(ownRequest, 'Select subject');
    try {
      const result = await selectSubjectMask({
        modelId,
        mode: selectionState.mode,
        base: selectionState.activeMask,
        operations: cloneOperations(operations),
        layerDocument,
        documentId,
        requestId: ownRequest
      });
      if (ownRequest !== maskRequestId) return;
      // Layer edits are refused while this runs. The guard covers the selection and the
      // adjustments, so should a layer change arrive all the same, the answer is dropped.
      if (layerRevision !== ownRevision) {
        notify('The layers changed while the model was looking at them, so the selection was not changed.', 'error');
        return;
      }
      acceptMaskResult(result, 'subject', mutationGuard);
    } catch (error) {
      if (ownRequest === maskRequestId && !isMaskCancellation(error)) notify(errorMessage(error), 'error');
    } finally {
      if (ownRequest === maskRequestId) {
        selectionBusy = false;
        finishMaskProgress(ownRequest);
      }
    }
  }

  function selectionShape(gesture: SelectionGesture): SelectionShape | null {
    const [start, end] = gesture.points;
    if ((gesture.tool === 'rectangle' || gesture.tool === 'ellipse') && start && end) {
      return { type: gesture.tool, start, end };
    }
    if (gesture.tool === 'freehand' && gesture.points.length >= 3) {
      return { type: 'freehand', points: gesture.points };
    }
    if (gesture.tool === 'polygon' && gesture.points.length >= 3) {
      return { type: 'polygon', points: gesture.points };
    }
    if ((gesture.tool === 'brush' || gesture.tool === 'eraser') && gesture.points.length) {
      if (gesture.resolvedBrushSamples?.length) {
        return {
          type: 'resolved_brush',
          samples: gesture.resolvedBrushSamples,
          hardness: selectionState.settings.brushHardness
        };
      }
      return {
        type: 'brush',
        points: gesture.points,
        diameter: selectionState.settings.brushDiameter,
        hardness: selectionState.settings.brushHardness,
        opacity: selectionState.settings.brushOpacity
      };
    }
    return null;
  }

  /** Paint new coverage into local mask space without resampling its existing pixels. */
  async function paintLayerMask(gesture: SelectionGesture) {
    const document = layerDocument;
    const layerId = document?.activeLayerId;
    const layer = document && layerId ? findLayer(document, layerId) : null;
    if (!document || !layerId || !layer?.mask || !allowWorkspaceMutation()) return;
    for (let ancestor: string | null = layerId; ancestor; ancestor = parentOf(document, ancestor)) {
      if (findLayer(document, ancestor)?.locked) {
        notify('Unlock the layer and its groups before painting its mask.', 'error');
        return;
      }
    }
    const shape = selectionShape(gesture);
    if (!shape) {
      notify('Use a shape or brush on the mask. For color sampling, make a Selection and use Mask from selection.', 'error');
      return;
    }
    const ownDocument = documentId;
    const revision = layerRevision;
    const ownRequest = ++maskRequestId;
    const current = (result: MaskResult) => {
      if (!result.isCurrent || result.documentId !== ownDocument || result.requestId !== ownRequest ||
        documentId !== ownDocument || layerRevision !== revision) {
        throw new Error('The mask stroke became stale; nothing was changed.');
      }
      return result.mask;
    };
    layerBusy = true;
    try {
      let stroke = current(await rasterizeSelection({
        width: selectionCanvasWidth, height: selectionCanvasHeight, shape,
        mode: 'replace', base: null, documentId: ownDocument, requestId: ownRequest
      }));
      const geometry = extractGeometryOperations(operations);
      if (geometry.length) {
        const remapped = await remapSelectionMasks({
          oldGeometry: geometry, newGeometry: [],
          items: [{ key: 'stroke', mask: stroke, oldStage: geometry.length, newStage: 0 }],
          documentId: ownDocument, requestId: ownRequest
        });
        if (!remapped.isCurrent || remapped.documentId !== ownDocument ||
          remapped.requestId !== ownRequest || remapped.masks.length !== 1 ||
          remapped.masks[0].key !== 'stroke') throw new Error('Mask stroke geometry could not be mapped.');
        stroke = remapped.masks[0].mask;
      }
      // Map only this new stroke through the layer transform. Repeated strokes
      // never resample the existing mask, including its off-canvas coverage.
      const incoming = await layerMaskFromSelection(document, layerId, stroke);
      let base = layer.mask.snapshot;
      if (layer.mask.inverted) base = current(await transformSelection({
        mask: base, operation: { type: 'invert' }, documentId: ownDocument, requestId: ownRequest
      }));
      const mode = gesture.tool === 'eraser' ? 'subtract' : gesture.tool === 'brush' ? 'add' :
        operationModeFromModifiers(selectionState.mode, gesture.shiftKey, gesture.altKey);
      let snapshot = current(await composeSelectionMasks({
        base, incoming: incoming.snapshot, mode, documentId: ownDocument, requestId: ownRequest
      }));
      if (layer.mask.inverted) snapshot = current(await transformSelection({
        mask: snapshot, operation: { type: 'invert' }, documentId: ownDocument, requestId: ownRequest
      }));
      commitLayers(updateLayer(document, layerId, (entry) => ({
        ...entry, mask: { ...layer.mask!, snapshot }
      })), gesture.tool === 'eraser' ? 'Erase layer mask' : 'Paint layer mask');
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      layerBusy = false;
    }
  }

  function openRefineSelection() {
    if (!selectionState.activeMask || !allowWorkspaceMutation()) return;
    refineSourceGuard = createWorkspaceMutationGuard(documentId, operations, selectionState);
    refineOriginalMask = structuredClone(selectionState.activeMask);
    refinePreviewMask = null;
    refinePreviewDiagnostics = null;
    refineParameters = { ...REFINE_SELECTION_DEFAULTS };
    refineError = '';
    scheduleRefinePreview();
  }

  function updateRefineParameters(parameters: RefineSelectionParameters) {
    if (!refineOriginalMask) return;
    refineParameters = { ...parameters };
    refinePreviewMask = null;
    refinePreviewDiagnostics = null;
    refineError = '';
    scheduleRefinePreview();
  }

  function scheduleRefinePreview() {
    if (refineTimer) clearTimeout(refineTimer);
    refineTimer = setTimeout(() => {
      refineTimer = undefined;
      void renderRefinePreview();
    }, 120);
  }

  async function renderRefinePreview() {
    if (!refineOriginalMask || !refineSourceGuard || !metadata || refineBusy || selectionBusy) return;
    const original = structuredClone(refineOriginalMask);
    const sourceGuard = refineSourceGuard;
    const originalChecksum = original.checksum;
    const ownDocument = documentId;
    const parameters = { ...refineParameters };
    const ownRequest = ++maskRequestId;
    selectionBusy = true;
    refineBusy = true;
    refineError = '';
    startMaskProgress(ownRequest, 'Refine selection preview');
    try {
      const result = await refineSelection({
        mask: original,
        operation: {
          type: 'refine',
          smooth: parameters.smooth,
          feather: parameters.feather,
          contrast: parameters.contrast,
          shift_edge: parameters.shiftEdge
        },
        edgeStrength: 0.7,
        sampleMerged: selectionState.settings.sampleMerged,
        layerDocument,
        operations: cloneOperations(operations),
        documentId: ownDocument,
        requestId: ownRequest
      });
      if (
        result.isCurrent && isMaskRequestCurrent(
          result.documentId, result.requestId, cancelledMaskRequestId, documentId, maskRequestId
        ) &&
        refineOriginalMask?.checksum === originalChecksum &&
        isWorkspaceMutationGuardCurrent(sourceGuard, documentId, operations, selectionState)
      ) {
        refinePreviewMask = result.mask;
        refinePreviewDiagnostics = result.diagnostics;
      }
    } catch (error) {
      if (
        ownRequest === maskRequestId &&
        refineOriginalMask?.checksum === originalChecksum &&
        !isMaskCancellation(error)
      ) {
        refineError = errorMessage(error);
      }
    } finally {
      if (ownRequest === maskRequestId) {
        selectionBusy = false;
        refineBusy = false;
        finishMaskProgress(ownRequest);
      }
    }
  }

  function applyRefineSelection() {
    if (!refineOriginalMask || !refinePreviewMask || !refinePreviewDiagnostics ||
      !refineSourceGuard || refineBusy) return;
    if (!isWorkspaceMutationGuardCurrent(refineSourceGuard, documentId, operations, selectionState)) {
      closeRefineState();
      notify('The selection or edit pipeline changed; the stale refinement preview was discarded.', 'error');
      return;
    }
    const mask = structuredClone(refinePreviewMask);
    const diagnostics = structuredClone(refinePreviewDiagnostics);
    const parameters = { ...refineParameters };
    const transaction = buildRefineApplyTransaction(operations, selectionState, mask, diagnostics, {
      enabled: parameters.decontaminate,
      strength: parameters.decontaminateStrength,
      radius: parameters.decontaminateRadius
    });
    closeRefineState();
    const applied = transaction.includesImageEdit
      ? commitCompoundState(transaction.operations, transaction.selection)
      : (commitSelectionState(transaction.selection), true);
    if (applied) {
      notify(parameters.decontaminate
        ? 'Refine selection and color decontamination applied'
        : 'Refine selection applied');
    }
  }

  function cancelRefineSelection() {
    if (refineTimer) clearTimeout(refineTimer);
    refineTimer = undefined;
    if (refineBusy) {
      cancelledMaskRequestId = maskRequestId;
      maskProgress = maskProgressTracker.markCancelling();
      void cancelMaskOperation(maskRequestId).catch(() => false);
    }
    closeRefineState();
  }

  function closeRefineState() {
    if (refineTimer) clearTimeout(refineTimer);
    refineTimer = undefined;
    refineOriginalMask = null;
    refinePreviewMask = null;
    refinePreviewDiagnostics = null;
    refineParameters = { ...REFINE_SELECTION_DEFAULTS };
    refineError = '';
    refineSourceGuard = null;
  }

  async function applyMaskOperation(operation: MaskOperation) {
    if (!metadata || !allowWorkspaceMutation()) return;
    if (operation.type === 'deselect') {
      commitSelectionState({
        ...setActiveMask(selectionState, null, null),
        applyScope: 'global'
      });
      return;
    }
    const mutationGuard = createWorkspaceMutationGuard(documentId, operations, selectionState);
    const ownRequest = ++maskRequestId;
    selectionBusy = true;
    startMaskProgress(ownRequest, maskOperationLabel(operation));
    try {
      let result: MaskResult | null = null;
      if (operation.type === 'select_all') {
        result = await rasterizeSelection({
            width: selectionCanvasWidth,
            height: selectionCanvasHeight,
            shape: selectionCanvasRectangle(selectionCanvasWidth, selectionCanvasHeight),
            mode: 'replace',
            base: null,
            documentId,
            requestId: ownRequest
          });
      } else if (selectionState.activeMask && operation.type === 'refine') {
        result = await refineSelection({
          mask: selectionState.activeMask,
          operation,
          edgeStrength: 0.7,
          sampleMerged: selectionState.settings.sampleMerged,
          layerDocument,
          operations: cloneOperations(operations),
          documentId,
          requestId: ownRequest
        });
      } else if (selectionState.activeMask) {
        result = await transformSelection({
              mask: selectionState.activeMask,
              operation,
              documentId,
              requestId: ownRequest
            });
      }
      if (result) acceptMaskResult(result, operation.type, mutationGuard);
    } catch (error) {
      if (ownRequest === maskRequestId && !isMaskCancellation(error)) notify(errorMessage(error), 'error');
    } finally {
      if (ownRequest === maskRequestId) {
        selectionBusy = false;
        finishMaskProgress(ownRequest);
      }
    }
  }

  function acceptMaskResult(
    result: MaskResult,
    source: string,
    mutationGuard: WorkspaceMutationGuard
  ) {
    if (!result.isCurrent || !isMaskRequestCurrent(
      result.documentId, result.requestId, cancelledMaskRequestId, documentId, maskRequestId
    )) return;
    if (!isWorkspaceMutationGuardCurrent(mutationGuard, documentId, operations, selectionState)) {
      notify('The selection or edit pipeline changed; the stale mask result was discarded.', 'error');
      return;
    }
    processingTime = result.processingTimeMs;
    commitSelectionState(
      setActiveMask(
        { ...selectionState, overlay: { ...selectionState.overlay, visible: true } },
        result.mask,
        result.diagnostics
      ),
      undefined,
      true
    );
    notify(`${source.replaceAll('_', ' ')} selection updated`);
  }

  async function cancelCurrentMaskOperation() {
    if (!selectionBusy) return;
    const cancellingRequest = maskRequestId;
    cancelledMaskRequestId = cancellingRequest;
    if (geometryTransactionRunning) {
      clearPendingGeometryCommit();
    }
    maskProgress = maskProgressTracker.markCancelling();
    await cancelMaskOperation(cancellingRequest).catch(() => false);
  }

  function isMaskCancellation(error: unknown): boolean {
    return Boolean(
      error && typeof error === 'object' && 'code' in error && error.code === 'mask_cancelled'
    );
  }

  async function handleNamedMaskAction(
    action: 'create' | 'rename' | 'duplicate' | 'delete' | 'visible' | 'locked' | 'up' | 'down' | 'load' | 'combine' | 'replace' | 'export' | 'export_png',
    id?: string,
    value?: string
  ) {
    if (selectionBusy || geometryMutationBusy) return;
    if (action === 'create') {
      if (selectionState.namedMasks.length >= MAX_NAMED_MASKS) {
        notify(`Named masks are limited to ${MAX_NAMED_MASKS} per document.`, 'error');
        return;
      }
      commitSelectionState(createNamedMask(selectionState, value ?? ''));
      return;
    }
    if (!id) return;
    if (action === 'rename') commitSelectionState(renameNamedMask(selectionState, id, value ?? ''));
    else if (action === 'duplicate') {
      if (selectionState.namedMasks.length >= MAX_NAMED_MASKS) {
        notify(`Named masks are limited to ${MAX_NAMED_MASKS} per document.`, 'error');
      } else commitSelectionState(duplicateNamedMask(selectionState, id));
    }
    else if (action === 'delete') commitSelectionState(deleteNamedMask(selectionState, id));
    else if (action === 'visible' || action === 'locked') commitSelectionState(toggleNamedMask(selectionState, id, action));
    else if (action === 'up' || action === 'down') commitSelectionState(moveNamedMask(selectionState, id, action === 'up' ? -1 : 1));
    else if (action === 'load') {
      commitSelectionState(loadNamedMask(selectionState, id));
      await refreshActiveMaskDiagnostics();
    } else if (action === 'combine') {
      await combineNamedMask(id);
    } else if (action === 'replace') commitSelectionState(replaceNamedMask(selectionState, id));
    else {
      const named = selectionState.namedMasks.find((mask) => mask.id === id);
      if (named) await exportNamedMask(named, action === 'export_png');
    }
  }

  async function combineNamedMask(id: string) {
    const named = selectionState.namedMasks.find((mask) => mask.id === id);
    if (!named || !selectionState.activeMask || !allowWorkspaceMutation()) return;
    const mutationGuard = createWorkspaceMutationGuard(documentId, operations, selectionState);
    const sourceMode = selectionState.mode;
    const ownRequest = ++maskRequestId;
    selectionBusy = true;
    startMaskProgress(ownRequest, `Combine ${named.name}`);
    try {
      const result = await composeSelectionMasks({
        base: selectionState.activeMask,
        incoming: named.mask,
        mode: selectionState.mode,
        documentId,
        requestId: ownRequest
      });
      acceptMaskResult(result, `${sourceMode} ${named.name}`, mutationGuard);
    } catch (error) {
      if (ownRequest === maskRequestId && !isMaskCancellation(error)) notify(errorMessage(error), 'error');
    } finally {
      if (ownRequest === maskRequestId) {
        selectionBusy = false;
        finishMaskProgress(ownRequest);
      }
    }
  }

  function startMaskProgress(ownRequest: number, label: string) {
    if (maskProgressTimer) clearTimeout(maskProgressTimer);
    maskProgressTracker.begin(documentId, ownRequest, label);
    maskProgress = maskProgressTracker.view();
    scheduleMaskProgressPoll(documentId, ownRequest);
  }

  function scheduleMaskProgressPoll(ownDocument: number, ownRequest: number) {
    maskProgressTimer = setTimeout(async () => {
      maskProgressTimer = undefined;
      if (documentId !== ownDocument || maskRequestId !== ownRequest || !selectionBusy) return;
      try {
        const value = await getMaskProgress(ownDocument, ownRequest);
        if (value && documentId === ownDocument && maskRequestId === ownRequest) {
          maskProgress = maskProgressTracker.ingest(value);
        } else {
          maskProgress = maskProgressTracker.view();
        }
      } catch {
        maskProgress = maskProgressTracker.view();
      }
      if (documentId === ownDocument && maskRequestId === ownRequest && selectionBusy) {
        scheduleMaskProgressPoll(ownDocument, ownRequest);
      }
    }, 100);
  }

  function finishMaskProgress(ownRequest: number) {
    if (maskProgressTimer) clearTimeout(maskProgressTimer);
    maskProgressTimer = undefined;
    maskProgressTracker.finish(documentId, ownRequest);
    maskProgress = null;
  }

  function stopMaskProgress() {
    if (maskProgressTimer) clearTimeout(maskProgressTimer);
    maskProgressTimer = undefined;
    maskProgressTracker.reset();
    maskProgress = null;
  }

  function selectionToolLabel(tool: SelectionTool): string {
    return ({
      rectangle: 'Rectangle selection',
      ellipse: 'Ellipse selection',
      freehand: 'Freehand selection',
      polygon: 'Polygon selection',
      brush: 'Selection brush',
      eraser: 'Selection eraser',
      magic_wand: 'Magic wand',
      color_range: 'Color range',
      none: 'Selection'
    })[tool];
  }

  function maskOperationLabel(operation: MaskOperation): string {
    return ({
      select_all: 'Select all',
      deselect: 'Deselect',
      invert: 'Invert selection',
      feather: 'Feather selection',
      expand: 'Expand selection',
      contract: 'Contract selection',
      smooth: 'Smooth selection',
      fill_holes: 'Fill mask holes',
      remove_small_islands: 'Clean small islands',
      border: 'Create selection border',
      refine: 'Refine selection'
    })[operation.type];
  }

  async function importSelectionMask(format: 'json' | 'png') {
    if (!metadata || selectionBusy || geometryTransactionRunning || pendingGeometryCommit) {
      if (metadata && (geometryTransactionRunning || pendingGeometryCommit)) {
        notify('Wait for the pending geometry change before importing a mask.', 'error');
      }
      return;
    }
    let ownRequest = 0;
    try {
      const dialogDocument = documentId;
      const dialogGuard = createWorkspaceMutationGuard(documentId, operations, selectionState);
      const path = await open({
        multiple: false,
        directory: false,
        title: format === 'json' ? 'Import PhotoForge mask' : 'Import grayscale mask',
        filters: [format === 'json'
          ? { name: 'PhotoForge mask', extensions: ['json'] }
          : { name: 'Grayscale PNG mask', extensions: ['png'] }]
      });
      if (typeof path !== 'string') return;
      if (selectionBusy || geometryTransactionRunning || pendingGeometryCommit ||
        dialogDocument !== documentId ||
        !isWorkspaceMutationGuardCurrent(dialogGuard, documentId, operations, selectionState)) {
        notify('The document changed while the import dialog was open; no mask was imported.', 'error');
        return;
      }
      if (selectionState.namedMasks.length >= MAX_NAMED_MASKS) {
        throw new Error(`Named masks are limited to ${MAX_NAMED_MASKS} per document.`);
      }
      const ownDocument = documentId;
      const sourceGuard = createWorkspaceMutationGuard(documentId, operations, selectionState);
      ownRequest = ++maskRequestId;
      selectionBusy = true;
      startMaskProgress(ownRequest, format === 'json' ? 'Import mask JSON' : 'Import mask PNG');
      if (format === 'json') {
        const imported = await importMaskFile({ path, documentId: ownDocument, requestId: ownRequest });
        if (!isMaskIoRequestCurrent(
          ownDocument, ownRequest, cancelledMaskRequestId, documentId, maskRequestId,
          sourceGuard, operations, selectionState
        )) return;
        const { document, diagnostics } = imported;
        ensureMaskDimensions(document.mask);
        const duplicateId = selectionState.namedMasks.some((mask) => mask.id === document.id);
        const id = duplicateId ? `${document.id}-${Date.now().toString(36)}` : document.id;
        const named: NamedMask = {
          id,
          name: document.name,
          mask: document.mask,
          visible: true,
          locked: false,
          createdAt: document.metadata.createdAt || new Date().toISOString(),
          modifiedAt: document.metadata.modifiedAt || new Date().toISOString(),
          sourceTool: document.metadata.sourceTool as SelectionTool | undefined
        };
        commitSelectionState({
          ...setActiveMask(selectionState, document.mask, diagnostics),
          namedMasks: [...selectionState.namedMasks, named]
        }, undefined, true);
      } else {
        const imported = await importMaskPng({ path, documentId: ownDocument, requestId: ownRequest });
        if (!isMaskIoRequestCurrent(
          ownDocument, ownRequest, cancelledMaskRequestId, documentId, maskRequestId,
          sourceGuard, operations, selectionState
        )) return;
        const { mask, diagnostics } = imported;
        ensureMaskDimensions(mask);
        const next = setActiveMask(selectionState, mask, diagnostics);
        commitSelectionState(createNamedMask(next, 'Imported PNG'), undefined, true);
      }
      notify('Mask imported locally');
    } catch (error) {
      if ((!ownRequest || ownRequest === maskRequestId) && !isMaskCancellation(error)) {
        notify(errorMessage(error), 'error');
      }
    } finally {
      if (ownRequest && ownRequest === maskRequestId) {
        selectionBusy = false;
        finishMaskProgress(ownRequest);
      }
    }
  }

  async function exportNamedMask(named: NamedMask, png: boolean) {
    if (!metadata || selectionBusy || geometryTransactionRunning || pendingGeometryCommit) {
      if (metadata && (geometryTransactionRunning || pendingGeometryCommit)) {
        notify('Wait for the pending geometry change before exporting a mask.', 'error');
      }
      return;
    }
    let ownRequest = 0;
    try {
      const dialogDocument = documentId;
      const dialogGuard = createWorkspaceMutationGuard(documentId, operations, selectionState);
      const namedChecksum = named.mask.checksum;
      const path = await save({
        title: png ? 'Export grayscale mask' : 'Export PhotoForge mask',
        defaultPath: `${named.name.replace(/[^a-z0-9_-]+/gi, '-')}${png ? '.png' : '.photoforge-mask.json'}`,
        filters: [png
          ? { name: 'Grayscale PNG mask', extensions: ['png'] }
          : { name: 'PhotoForge mask', extensions: ['json'] }]
      });
      if (!path) return;
      const currentNamed = selectionState.namedMasks.find((candidate) => candidate.id === named.id);
      if (selectionBusy || geometryTransactionRunning || pendingGeometryCommit ||
        dialogDocument !== documentId || !currentNamed || currentNamed.mask.checksum !== namedChecksum ||
        !isWorkspaceMutationGuardCurrent(dialogGuard, documentId, operations, selectionState)) {
        notify('The document or named mask changed while the export dialog was open; nothing was exported.', 'error');
        return;
      }
      const ownDocument = documentId;
      const sourceGuard = createWorkspaceMutationGuard(documentId, operations, selectionState);
      ownRequest = ++maskRequestId;
      selectionBusy = true;
      startMaskProgress(ownRequest, png ? 'Export mask PNG' : 'Export mask JSON');
      if (png) {
        await exportMaskPng({ path, mask: currentNamed.mask, documentId: ownDocument, requestId: ownRequest });
      } else {
        await exportMaskFile({
          path,
          document: createMaskFile(
            currentNamed.id, currentNamed.name, currentNamed.mask, currentNamed.createdAt,
            currentNamed.modifiedAt, currentNamed.sourceTool
          ),
          documentId: ownDocument,
          requestId: ownRequest
        });
      }
      if (isMaskIoRequestCurrent(
        ownDocument, ownRequest, cancelledMaskRequestId, documentId, maskRequestId,
        sourceGuard, operations, selectionState
      )) {
        notify(`Exported ${png ? 'grayscale PNG' : 'PhotoForge mask'}`);
      }
    } catch (error) {
      if ((!ownRequest || ownRequest === maskRequestId) && !isMaskCancellation(error)) {
        notify(errorMessage(error), 'error');
      }
    } finally {
      if (ownRequest && ownRequest === maskRequestId) {
        selectionBusy = false;
        finishMaskProgress(ownRequest);
      }
    }
  }

  function ensureMaskDimensions(mask: { width: number; height: number }) {
    if (!metadata || mask.width !== selectionCanvasWidth || mask.height !== selectionCanvasHeight) {
      throw new Error(`Mask dimensions must match ${selectionCanvasWidth} × ${selectionCanvasHeight}.`);
    }
  }

  async function exportImage() {
    if (!metadata || !allowWorkspaceMutation()) return;
    cancelTransformGesture();
    exporting = true;
    try {
      const dialogDocument = documentId;
      const dialogRevision = layerRevision;
      const dialogGuard = createWorkspaceMutationGuard(documentId, operations, selectionState);
      const selectedProfile = exportProfile;
      const selectedColor: ColorExportOptions = { colorSpace: outputColorSpace, bitDepth: ['lossless', 'archive'].includes(selectedProfile) ? outputBitDepth : 8, dither: outputDither };
      const stem = metadata.filename.replace(/\.[^.]+$/, '');
      const extension = ['web', 'print', 'high_jpeg'].includes(selectedProfile)
        ? 'jpg'
        : selectedProfile === 'maximum_compression'
          ? 'webp'
          : 'png';
      const formats = [
        { name: 'PNG image', extensions: ['png'] },
        { name: 'JPEG image', extensions: ['jpg', 'jpeg'] },
        { name: 'WebP image', extensions: ['webp'] },
        { name: 'TIFF image (8 or 16 bits, profile and metadata)', extensions: ['tif', 'tiff'] },
        { name: 'Photoshop document (layers kept)', extensions: ['psd', 'psb'] },
        { name: 'SVG (shape layers)', extensions: ['svg'] },
        { name: 'OpenEXR (scene-linear float, composited)', extensions: ['exr'] }
      ];
      // Windows preselects the first entry as "Save as type" and gives a typed name without an
      // extension that type, which decides what is written. So the profile's format goes first.
      const preferred = formats.findIndex((format) => format.extensions.includes(extension));
      const outputPath = await save({
        title: 'Export edited photo',
        defaultPath: `${stem}-photoforge.${extension}`,
        filters: [formats[preferred], ...formats.filter((_, index) => index !== preferred)]
      });
      if (!outputPath) return;
      if (!metadata || opening || selectionBusy || geometryMutationBusy || refineOriginalMask ||
        dialogDocument !== documentId || dialogRevision !== layerRevision ||
        !isWorkspaceMutationGuardCurrent(dialogGuard, documentId, operations, selectionState)) {
        notify('The document or edit pipeline changed while the export dialog was open; nothing was exported.', 'error');
        return;
      }
      const exportOperations = cloneOperations(operations);
      exporting = true;
      if (isPhotoshopPath(outputPath)) {
        // A Photoshop file holds the layers, not a flattened picture, so the profile and colour
        // choices above do not apply to it.
        if (!layerDocument) throw new Error('Photoshop export needs a layered document.');
        const written = await exportPsdDocument(outputPath, layerDocument, exportOperations, null, $metadataPolicy);
        processingTime = written.processingTimeMs;
        const fileName = written.outputPath.split(/[\\/]/).pop() ?? written.outputPath;
        psdReport = { report: written.report, fileName, mode: 'export' };
        notify([exportSentence(fileName, written.report), metadataSentence(written.metadata)].filter(Boolean).join(' '));
        return;
      }
      if (isSvgPath(outputPath)) {
        // An SVG holds shapes, not a picture: the profile, colour and metadata choices do not
        // apply, and what it cannot hold is named in the report.
        if (!layerDocument) throw new Error('SVG export needs a layered document.');
        const written = await exportSvgDocument(outputPath, layerDocument, exportOperations);
        processingTime = written.processingTimeMs;
        const fileName = written.outputPath.split(/[\\/]/).pop() ?? written.outputPath;
        psdReport = { report: written.report, fileName, mode: 'export' };
        notify(svgExportSentence(fileName, written.report));
        return;
      }
      if (isExrPath(outputPath)) {
        // An OpenEXR file holds one picture of scene-linear light: the profile, colour space and
        // dither choices above do not apply, and nothing is tone-mapped or clipped.
        if (!layerDocument) throw new Error('OpenEXR export needs a layered document.');
        const written = await exportExrDocument(outputPath, layerDocument, exportOperations, null, $metadataPolicy);
        processingTime = written.processingTimeMs;
        const fileName = written.outputPath.split(/[\\/]/).pop() ?? written.outputPath;
        psdReport = { report: written.report, fileName, mode: 'export' };
        notify([exrExportSentence(fileName, written.report), metadataSentence(written.metadata)].filter(Boolean).join(' '));
        return;
      }
      localStorage.setItem('photoforge.lastExportProfile', selectedProfile);
      // Exporting renders the visible composite. The editable document is never
      // flattened just because a flattened image was written.
      const composite = layerDocument;
      const result = composite
        ? await exportLayerComposite(outputPath, composite, exportOperations, selectedProfile, selectedColor, $metadataPolicy)
        : await invoke<ExportResult>('export_with_profile', {
            outputPath,
            operations: exportOperations,
            profile: selectedProfile,
            metadataPolicy: $metadataPolicy
          });
      processingTime = result.processingTimeMs;
      notify([`Exported ${result.width} × ${result.height} image.`, metadataSentence(result.metadata)].filter(Boolean).join(' '));
    } catch (error) {
      notify(errorMessage(error), 'error');
    } finally {
      exporting = false;
    }
  }

  function active(type: OperationType): boolean {
    return operations.some((operation) => operationType(operation) === type);
  }

  async function redevelopSelectedRaw(parameters: RawDevelopmentParameters) {
    if (!layerDocument || !allowWorkspaceMutation()) return;
    const selected = activeLayerOf(layerDocument);
    if (!selected?.raw || selected.content.type !== 'pixel') return;
    const ownDocument = documentId;
    const ownRevision = layerRevision;
    layerBusy = true;
    try {
      const result = await developRawLayer(selected.raw, parameters, true, ownDocument, ++requestId);
      if (!layerDocument || documentId !== ownDocument || layerRevision !== ownRevision) return;
      const next = updateLayer(layerDocument, selected.id, (layer) => ({ ...layer, raw: result.source,
        content: { type: 'pixel', pixelId: result.pixelId, width: result.width, height: result.height } }));
      commitLayers(next, 'Develop RAW source');
      processingTime = result.processingTimeMs;
    } catch (error) { notify(errorMessage(error), 'error'); }
    finally { layerBusy = false; }
  }

  function cancelModelRun() {
    if (!modelRun || modelRun.cancelling) return;
    modelRun = { ...modelRun, cancelling: true };
    void cancelRun().catch((error) => notify(errorMessage(error), 'error'));
  }

  /**
   * Runs an installed model on the selected pixel layer. A result of the same size takes the layer's
   * place, with the original kept hidden under it, as one undo step. A larger one cannot sit in this
   * canvas without being shrunk back, so it opens as a new document.
   */
  async function runModelOnLayer(model: InferenceModel) {
    if (!layerDocument || !allowWorkspaceMutation()) return;
    const source = activeLayerOf(layerDocument);
    if (!source || source.content.type !== 'pixel') {
      notify('Select a pixel layer first.', 'error');
      return;
    }
    const pixelId = source.content.pixelId;
    const upscale = model.scale > 1;
    // Settings goes first: it is drawn over the question below, and over the run's progress.
    await closeSettings();
    // A larger result replaces the document, so ask before the run rather than after it.
    if (upscale && !(await confirmDiscardChanges())) return;
    if (!allowWorkspaceMutation()) return;
    cancelTransformGesture();
    const ownDocument = documentId;
    const ownRevision = layerRevision;
    let processed: Awaited<ReturnType<typeof runModel>> | null = null;
    let cancelledTooLate = false;
    modelRun = { name: model.name, tilesDone: 0, tilesTotal: 0, cancelling: false };
    if (upscale) opening = true;
    else layerBusy = true;
    const poll = window.setInterval(() => {
      void runProgress()
        .then((progress) => {
          if (modelRun && progress.running) {
            modelRun = { ...modelRun, tilesDone: progress.tilesDone, tilesTotal: progress.tilesTotal };
          }
        })
        .catch(() => undefined);
    }, 250);
    try {
      if (upscale) {
        const ownRequest = ++requestId;
        activeOpenRequest = ownRequest;
        const result = await openModelResult(
          model.id, pixelId, ownDocument, `${source.name} (${model.scale}x)`, ownRequest
        );
        if (!result.isCurrent || activeOpenRequest !== ownRequest) return;
        installProject(result, null);
        // Unlike an opened file, the result exists only here: replacing or closing it must ask.
        projectDirty = true;
        notify(`Opened the ${result.canvasWidth} × ${result.canvasHeight} result as a new document.`);
      } else {
        processed = await runModel(model.id, pixelId, ownDocument);
        // Cancel can arrive during the last tile, when there is no next one to stop before.
        cancelledTooLate = Boolean(modelRun?.cancelling);
      }
    } catch (error) {
      if (modelRun?.cancelling) notify('The model run was cancelled.');
      else notify(errorMessage(error), 'error');
    } finally {
      window.clearInterval(poll);
      modelRun = null;
      if (upscale) opening = false;
      else layerBusy = false;
      if (previewQueued) void drainPreviewQueue();
    }
    if (!processed) return;
    const result = processed;
    if (cancelledTooLate) {
      notify('The model run was cancelled.');
      void releaseUnreferencedPixels();
      return;
    }
    if (documentId !== ownDocument || layerRevision !== ownRevision) {
      notify('The document changed while the model was running, so its result was not added.', 'error');
      void releaseUnreferencedPixels();
      return;
    }
    const placed = await runPanelPlan(() => panel.placeProcessed(result, source, `${source.name} (${model.name})`));
    if (placed) notify(`Added the result of ${model.name}. The original layer is hidden beneath it.`);
    else void releaseUnreferencedPixels();
  }

  const percent = (value: number) => `${Math.round(value * 100)}%`;

  async function openSettings() {
    settingsPage = 'general';
    settingsOpen = true;
    await tick();
    settingsCloseButton?.focus();
  }

  async function closeSettings() {
    if (settingsPage === 'components') componentConfigurationRevision += 1;
    if (settingsPage === 'workspace') shortcuts = loadShortcuts();
    settingsOpen = false;
    await tick();
    document.querySelector<HTMLButtonElement>('button[aria-label="Settings"]')?.focus();
  }

  function updateProfessionalView(view: { grid?: boolean; crosshair?: boolean; comparisonMode?: ComparisonMode; zoom?: number }) {
    if (view.grid !== undefined) gridOverlay = view.grid;
    if (view.crosshair !== undefined) crosshair = view.crosshair;
    if (view.zoom !== undefined) zoom = Math.max(25, Math.min(1600, view.zoom));
    if (view.comparisonMode) { comparisonMode = view.comparisonMode; comparison = true; }
  }

  function updateGuidedSetting(key: keyof GuidedSettings, value: boolean) {
    guidedSettings = { ...guidedSettings, [key]: value };
    saveGuidedSettings(guidedSettings);
  }

  function trapSettingsFocus(event: KeyboardEvent) {
    if (event.key !== 'Tab') return;
    const focusable = Array.from(
      settingsDialog.querySelectorAll<HTMLElement>(
        'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])'
      )
    );
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last?.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first?.focus();
    }
  }
</script>

<svelte:head>
  <title>{metadata ? `${metadata.filename} — PhotoForge` : 'PhotoForge'}</title>
</svelte:head>

<div class="app-shell" inert={settingsOpen || Boolean(smartEditing) || newDocumentOpen || Boolean(sourceDialog) || pluginModalOpen} aria-hidden={settingsOpen || Boolean(smartEditing) || newDocumentOpen || Boolean(sourceDialog) || pluginModalOpen}>
  <header class="topbar" inert={Boolean(textEdit)}>
    <div class="brand" aria-label="PhotoForge">
      <span class="brand-mark" aria-hidden="true"><b></b><i></i></span>
      <span><strong>Photo</strong>Forge</span>
      <em>LOCAL</em>
    </div>

    <nav class="primary-actions" aria-label="File actions">
      <ToolButton label="New" icon="□" disabled={fileMutationBusy} title="Create a blank linear-float document" onclick={openNewDocument} />
      <ToolButton label="Open" icon="＋" primary disabled={fileMutationBusy} onclick={chooseImage} />
      <ToolButton
        label={exporting ? 'Exporting' : 'Export'}
        icon="⇩"
        disabled={!metadata || fileMutationBusy || selectionBusy || geometryMutationBusy || Boolean(refineOriginalMask)}
        onclick={exportImage}
      />
      <select aria-label="Export profile" bind:value={exportProfile} title="Remembered export profile">
        <option value="web">Web</option>
        <option value="print">Print</option>
        <option value="archive">Archive</option>
        <option value="lossless">Lossless</option>
        <option value="high_jpeg">High JPEG</option>
        <option value="maximum_compression">Maximum compression</option>
      </select>
      <ToolButton
        label="Open project"
        icon="▤"
        disabled={fileMutationBusy}
        title="Open a PhotoForge project"
        onclick={openProject}
      />
      <ToolButton label="Commands" icon="⌘" title="Command palette (Ctrl+Shift+P)" onclick={() => (paletteOpen = true)} />
      {#if sourceBacking}
        <ToolButton
          label="Change Source Region…"
          icon="⛶"
          disabled={fileMutationBusy || selectionBusy || geometryMutationBusy}
          title={`Choose a different part of ${sourceBacking.filename}`}
          onclick={changeSourceRegion}
        />
      {/if}
      <ToolButton
        label={projectDirty ? 'Save project •' : 'Save project'}
        icon="⌸"
        disabled={!layerDocument || fileMutationBusy}
        title={projectPath ? `Save ${documentTitle}` : 'Save this document as an editable project'}
        onclick={() => saveProject(false)}
      />
    </nav>

    <div class="history-actions" aria-label="Edit history">
      <ToolButton label="Undo" icon="↶" disabled={!canUndo || selectionBusy || geometryMutationBusy || Boolean(refineOriginalMask)} title="Undo (Ctrl+Z)" onclick={undo} />
      <ToolButton label="Redo" icon="↷" disabled={!canRedo || selectionBusy || geometryMutationBusy || Boolean(refineOriginalMask)} title="Redo (Ctrl+Y)" onclick={redo} />
      <ToolButton label="Reset" icon="⌫" disabled={!metadata || !operations.length || selectionBusy || geometryMutationBusy || Boolean(refineOriginalMask)} onclick={reset} />
    </div>

    <div class="top-spacer"></div>
    <div class="privacy-chip" title="No cloud services"><span></span> Local-first</div>
    <ToolButton label="Settings" icon="⚙" onclick={openSettings} />
  </header>

  {#if recording.recording}
    <div class="recording-bar">
      <span class="recording-dot" aria-hidden="true"></span>
      <span role="status">Recording a macro.</span>
      <span aria-hidden="true">{recording.steps.length} step{recording.steps.length === 1 ? '' : 's'} so far{recording.notes.length ? `; ${recording.notes.length} thing${recording.notes.length === 1 ? '' : 's'} cannot be recorded` : ''}</span>
      <button type="button" on:click={stopRecording}>Stop recording</button>
      <button type="button" on:click={discardRecording}>Discard</button>
    </div>
  {/if}

  <main>
    <ImageStage
      {originalUrl}
      {previewUrl}
      filename={metadata?.filename ?? ''}
      {comparison}
      {comparisonPosition}
      splitComparison={comparisonUsesSplitView}
      {zoom}
      {comparisonMode}
      {gridOverlay}
      {crosshair}
      {processing}
      stale={!previewCurrent}
      onopen={chooseImage}
      oncomparisonchange={(value) => (comparisonPosition = value)}
      imageWidth={selectionCanvasWidth}
      imageHeight={selectionCanvasHeight}
      selectionTool={comparisonUsesSplitView || fileMutationBusy || geometryMutationBusy || transformActive || semanticTool !== 'none' || textEdit
        ? 'none'
        : selectionState.tool}
      activeMask={selectionState.activeMask}
      visibleMasks={selectionState.namedMasks.filter((mask) => mask.visible).map((mask) => mask.mask)}
      overlaySettings={selectionState.overlay}
      brushDiameter={selectionState.settings.brushDiameter}
      brushOpacity={selectionState.settings.brushOpacity}
      pressureEnabled={selectionState.settings.pressureEnabled}
      pressureAffectsSize={selectionState.settings.pressureAffectsSize}
      pressureAffectsOpacity={selectionState.settings.pressureAffectsOpacity}
      pressureMinSizeFactor={selectionState.settings.pressureMinSizeFactor}
      pressureMinOpacityFactor={selectionState.settings.pressureMinOpacityFactor}
      fixedAspect={selectionState.settings.fixedAspect}
      fromCenter={selectionState.settings.fromCenter}
      onselectiongesture={handleSelectionGesture}
      onselectioncancel={() => undefined}
    >
      <div slot="overlay" class="transform-slot">
        {#key documentId}
          {#if !comparisonUsesSplitView}
            <SemanticCanvas tool={semanticTool} canvasWidth={layerDocument?.canvasWidth ?? selectionCanvasWidth}
              canvasHeight={layerDocument?.canvasHeight ?? selectionCanvasHeight}
              disabled={fileMutationBusy || geometryMutationBusy || selectionBusy || Boolean(smartEditing)} edit={textEdit}
              ontext={beginText} onshape={addShape} oncommittext={commitCanvasText} oncanceltext={() => textEdit = null} />
          {/if}
        {/key}
        {#if transformActive && transformableLayer && displayedTransform && transformSize && !comparisonUsesSplitView}
          <TransformOverlay
            transform={displayedTransform}
            layerWidth={transformSize.width}
            layerHeight={transformSize.height}
            canvasWidth={layerDocument?.canvasWidth ?? selectionCanvasWidth}
            canvasHeight={layerDocument?.canvasHeight ?? selectionCanvasHeight}
            aspectLocked={transformAspectLocked}
            layerName={transformableLayer.name}
            disabled={fileMutationBusy || geometryMutationBusy || selectionBusy}
            onpreview={(next) => previewTransform(transformableLayer.id, next)}
            oncommit={(next) => commitTransform(transformableLayer.id, next, 'Transform layer')}
            oncancel={cancelTransformGesture}
          />
        {/if}
      </div>
    </ImageStage>

    <aside aria-label="Editing controls" inert={Boolean(textEdit)}>
      <div class="inspector-title">
        <div>
          <span>Adjustments</span>
          <small>Non-destructive pipeline</small>
        </div>
        <span class="count">{operations.length}</span>
      </div>

      {#if metadata}
        <div class="metadata-card">
          <div class="file-glyph">{metadata.format.slice(0, 3)}</div>
          <div>
            <strong title={metadata.filename}>{metadata.filename}</strong>
            <span>{metadata.width} × {metadata.height} · {formatBytes(metadata.fileSize)}</span>
          </div>
        </div>
        <details class="raw-card">
          <summary>Color and precision</summary>
          <p>Source: {metadata.colorSpace} · {metadata.bitDepth}-bit</p>
          <p>Working: {layerDocument?.precision === 'linear_srgb_f32' ? 'Linear sRGB · 32-bit float · straight alpha' : 'Legacy encoded sRGB · 8-bit'}</p>
          <p>Preview: 8-bit sRGB; Windows / WebView2 handles display color. No monitor proofing.</p>
          {#if layerDocument && layerDocument.precision !== 'linear_srgb_f32'}
            <button disabled={fileMutationBusy} on:click={() => layerDocument && commitLayers({ ...layerDocument, precision: 'linear_srgb_f32' }, 'Convert to linear float')}>Convert to linear float (appearance may change)</button>
          {/if}
          <label>Output color space <select aria-label="Output color space" bind:value={outputColorSpace}><option value="srgb">sRGB</option><option value="display_p3">Display P3</option><option value="adobe_rgb">Adobe RGB (1998)</option></select></label>
          <label>PNG bit depth <select aria-label="PNG bit depth" bind:value={outputBitDepth}><option value={16}>16-bit</option><option value={8}>8-bit</option></select></label>
          <label><input type="checkbox" bind:checked={outputDither} /> Deterministic dither for 8-bit output (16-bit unaffected)</label>
          <p>ICC profile embedded. JPEG and WebP are 8-bit.</p>
        </details>
        <details class="raw-card">
          <summary>Metadata</summary>
          {#each describeSource(metadata.sourceMetadata) as line}
            <p>{line}</p>
          {:else}
            <p>The source file carried no EXIF, XMP or IPTC.</p>
          {/each}
          <label>On export
            <select
              aria-label="Metadata on export"
              bind:value={$metadataPolicy}
            >
              {#each METADATA_POLICIES as policy}
                <option value={policy.value}>{policy.label}</option>
              {/each}
            </select>
          </label>
          <p>{policyHint($metadataPolicy)}</p>
          <p>Photoshop files keep all three; PNG and WebP have no place for IPTC.</p>
        </details>
        {#if layerDocument && activeLayerOf(layerDocument)?.raw}
          <RawSourcePanel source={activeLayerOf(layerDocument)!.raw!} disabled={fileMutationBusy} onapply={redevelopSelectedRaw} />
        {/if}
      {/if}

      {#if rawDevelopment && metadata?.raw}
        <section class="raw-card" aria-labelledby="raw-heading">
          <div class="raw-heading">
            <h3 id="raw-heading">Camera RAW</h3>
            <small>Developed from the original, which is never written to</small>
          </div>
          <dl>
            {#each metadataRows(metadata.raw, {
              sensorWidth: rawSource?.reference.width,
              sensorHeight: rawSource?.reference.height,
              bitsPerSample: metadata.bitDepth,
              cfaPattern: rawDevelopment.cfaPattern,
              sha256: rawSource?.reference.sha256,
              multipliers: rawDevelopment.multipliers,
              colorManaged: rawDevelopment.colorManaged
            }) as row (row.label)}
              <dt>{row.label}</dt>
              <dd>{row.value}</dd>
            {/each}
          </dl>
        </section>
      {/if}

      <div
        class="scroll-panel"
        class:disabled={!metadata || fileMutationBusy}
        inert={!metadata || fileMutationBusy}
        aria-disabled={!metadata || fileMutationBusy}
      >
        {#if layerDocument}
          <fieldset class="semantic-tools" disabled={fileMutationBusy || geometryMutationBusy || selectionBusy || Boolean(refineOriginalMask)} aria-label="Semantic layer tools">
            <legend>Text, shapes and smart objects</legend>
            <label>Canvas tool<select aria-label="Semantic canvas tool" value={semanticTool}
              on:change={(event) => chooseSemanticTool(event.currentTarget.value as typeof semanticTool)}>
              <option value="none">Select / other tools</option><option value="text">Text</option>
              <option value="rectangle">Rectangle / rounded rectangle</option><option value="ellipse">Ellipse</option>
              <option value="line">Line</option><option value="polygon">Polygon</option><option value="star">Star</option>
            </select></label>
            <p>Text: click to place. Shapes: drag to create. Use layer transforms to move, scale and rotate. Requires linear float precision.</p>
            <button on:click={() => placeSmart(false)}>Place embedded smart image</button>
            <button on:click={() => placeSmart(true)}>Place linked smart image</button>
          </fieldset>
          <LayersPanel
            document={panelDocument ?? layerDocument}
            thumbnails={layerThumbnails}
            {editTarget}
            {adjustmentTarget}
            disabled={!metadata || opening || exporting || selectionBusy || geometryMutationBusy || Boolean(refineOriginalMask)}
            busy={layerBusy}
            hasSelection={hasActiveSelection}
            selectedIds={selectedLayerIds}
            onselect={selectLayer}
            ontoggle={toggleLayerField}
            onrename={renameLayer}
            onopacity={setLayerOpacity}
            onopacityend={endLayerOpacity}
            onblend={setLayerBlendMode}
            onreorder={reorderLayer}
            oncreate={createLayer}
            onaction={handleLayerAction}
            {smartLinkStatuses}
            missingPlugins={missingPluginLayers}
            ontargetchange={(target) => (editTarget = target)}
            onadjustmenttargetchange={(target) => (adjustmentTarget = target)}
          />
          {#if selectedLayer?.content.type === 'text'}
            <TextPanel content={selectedLayer.content} layerId={selectedLayer.id}
              disabled={selectedLayer.locked || fileMutationBusy || selectionBusy || geometryMutationBusy}
              onchange={updateText} onrasterize={rasterizeSemantic} />
            <button disabled={selectedLayer.locked || fileMutationBusy} on:click={() => beginText()}>Edit text on canvas</button>
          {:else if selectedLayer?.content.type === 'shape'}
            <ShapePanel content={selectedLayer.content} disabled={selectedLayer.locked || fileMutationBusy || selectionBusy || geometryMutationBusy}
              onchange={(content) => updateShape(selectedLayer!.id, content)} onrasterize={() => rasterizeSemantic(selectedLayer!.id)} />
          {:else if selectedLayer?.content.type === 'smart_object'}
            <SmartObjectPanel document={layerDocument} layer={selectedLayer} disabled={selectionBusy || geometryMutationBusy} busy={fileMutationBusy}
              linkStatus={smartLinkStatuses.find((entry) => selectedLayer?.content.type === 'smart_object' && entry.sourceId === selectedLayer.content.sourceId) ?? null}
              onedit={() => editSmart(selectedLayer!.id)} onchecklinks={checkSmartLinks}
              onrelink={(accept) => relinkSmart(selectedLayer!.id, accept)} onrasterize={() => rasterizeSemantic(selectedLayer!.id)}
              onduplicateindependent={() => handleLayerAction('duplicate_smart_independent', selectedLayer!.id)} />
          {/if}
          {#if transformableLayer && transformSize}
            <TransformPanel
              transform={displayedTransform ?? transformableLayer.transform}
              layerWidth={transformSize.width}
              layerHeight={transformSize.height}
              canvasWidth={layerDocument.canvasWidth}
              canvasHeight={layerDocument.canvasHeight}
              layerName={transformableLayer.name}
              active={transformActive}
              disabled={!metadata || opening || exporting || selectionBusy || geometryMutationBusy || Boolean(refineOriginalMask)}
              busy={layerBusy}
              aspectLocked={transformAspectLocked}
              onchange={(next, label) => commitTransform(transformableLayer.id, next, label)}
              onaspectchange={(locked) => (transformAspectLocked = locked)}
              ontoggle={toggleTransformMode}
              onreset={() => handleLayerAction('reset_transform', transformableLayer.id)}
              onrasterize={() => handleLayerAction('rasterize_transform', transformableLayer.id)}
              onflip={(axis) => flipActiveLayer(axis, transformableLayer.id)}
            />
          {/if}
        {/if}

        <SelectionWorkspace
          state={selectionState}
          disabled={!metadata || fileMutationBusy || geometryMutationBusy}
          busy={selectionBusy}
          progress={maskProgress}
          canUndo={selectionPanelHistory.canUndo}
          canRedo={selectionPanelHistory.canRedo}
          onstatechange={updateSelectionState}
          onoperation={applyMaskOperation}
          onrefine={openRefineSelection}
          onnamedaction={handleNamedMaskAction}
          onimport={importSelectionMask}
          onundo={undoSelectionOnly}
          onredo={redoSelectionOnly}
          oncancel={cancelCurrentMaskOperation}
          {subjectModels}
          {subjectBlocked}
          onselectsubject={selectSubject}
        />

        <GuidedEditPanel
          {documentId}
          documentRevision={layerRevision}
          ready={Boolean(metadata && analysis && previewCurrent && !analyzing)}
          disabled={fileMutationBusy || selectionBusy || geometryMutationBusy || Boolean(refineOriginalMask)}
          settings={guidedSettings}
          configurationRevision={componentConfigurationRevision}
          onapply={applyGuidedPlan}
          onmessage={notify}
        />

        <PluginsPanel
          plugins={pluginsInstalled}
          document={layerDocument}
          unavailable={unavailablePlugins}
          busy={layerBusy || fileMutationBusy}
          onfilter={() => (filterDialogOpen = true)}
          onmanage={() => (pluginsOpen = true)}
          oncommand={startPluginCommand}
        />

        <ProfessionalWorkspace
          {documentId}
          {layerDocument}
          {layerRevision}
          {metadata}
          {operations}
          oncommit={commit}
          onworkflow={applyWorkflow}
          onmessage={notify}
          onviewchange={updateProfessionalView}
        />

        <section class="tool-section">
          <h2><span>☀</span> Light</h2>
          <SliderControl
            label="Brightness"
            value={valueFor(operations, 'brightness', 0)}
            min={-0.5}
            max={0.5}
            step={0.01}
            defaultValue={0}
            format={percent}
            onchange={(value) =>
              setNumeric('brightness', value, 0, (amount) => ({ type: 'brightness', amount }))}
          />
          <SliderControl
            label="Contrast"
            value={valueFor(operations, 'contrast', 0)}
            min={-0.75}
            max={0.75}
            step={0.01}
            defaultValue={0}
            format={percent}
            onchange={(value) =>
              setNumeric('contrast', value, 0, (amount) => ({ type: 'contrast', amount }))}
          />
          <SliderControl
            label="Gamma"
            value={valueFor(operations, 'gamma', 1)}
            min={0.3}
            max={2.5}
            step={0.01}
            defaultValue={1}
            format={(value) => value.toFixed(2)}
            onchange={(value) => setNumeric('gamma', value, 1, (input) => ({ type: 'gamma', value: input }))}
          />
        </section>

        <AnalysisPanel {analysis} {analyzing} />

        <RestorationPanel {operations} onset={setRestoration} />

        <section class="tool-section">
          <h2><span>◒</span> Color</h2>
          <SliderControl
            label="Saturation"
            value={valueFor(operations, 'saturation', 0)}
            min={-1}
            max={1}
            step={0.01}
            defaultValue={0}
            format={percent}
            onchange={(value) =>
              setNumeric('saturation', value, 0, (amount) => ({ type: 'saturation', amount }))}
          />
          <div class="toggle-grid">
            <button class:active={active('grayscale')} type="button" on:click={() => toggle({ type: 'grayscale' })}>
              <span>◐</span> Grayscale
            </button>
            <button class:active={active('sepia')} type="button" on:click={() => toggle({ type: 'sepia' })}>
              <span>◑</span> Sepia
            </button>
          </div>
        </section>

        <section class="tool-section">
          <h2><span>✦</span> Detail</h2>
          <SliderControl
            label="Blur"
            value={valueFor(operations, 'gaussian_blur', 0)}
            min={0}
            max={12}
            step={0.1}
            defaultValue={0}
            format={(value) => value.toFixed(1)}
            onchange={(value) =>
              setNumeric('gaussian_blur', value, 0, (radius) => ({ type: 'gaussian_blur', radius }))}
          />
          <SliderControl
            label="Sharpen"
            value={valueFor(operations, 'sharpen', 0)}
            min={0}
            max={2}
            step={0.02}
            defaultValue={0}
            format={percent}
            onchange={(value) =>
              setNumeric('sharpen', value, 0, (strength) => ({ type: 'sharpen', strength }))}
          />
          <p class="truth-note">Sharpening improves edge contrast; it does not recover missing detail.</p>
        </section>

        <section class="tool-section">
          <h2><span>⌘</span> Transform</h2>
          <div class="transform-grid">
            <button type="button" title="Rotate left" on:click={() => rotate(-90)}>↶<small>Left</small></button>
            <button type="button" title="Rotate right" on:click={() => rotate(90)}>↷<small>Right</small></button>
            <button
              type="button"
              class:active={active('reflect_horizontal')}
              title="Reflect horizontally"
              on:click={() => toggle({ type: 'reflect_horizontal' })}
            >⇋<small>Reflect</small></button>
          </div>
        </section>

        <section class="tool-section presets-section">
          <h2><span>▦</span> Presets</h2>
          <div class="preset-list">
            {#each presets as preset}
              <button type="button" on:click={() => applyPreset(preset.operations)}>
                <span><strong>{preset.name}</strong><small>{preset.description}</small></span>
                <b>›</b>
              </button>
            {/each}
          </div>
        </section>

        {#if operations.length}
          <section class="tool-section pipeline-section" aria-labelledby="pipeline-heading">
            <h2 id="pipeline-heading"><span>≡</span> Active Pipeline</h2>
            <ol class="pipeline-list">
              {#each operations as operation, index}
                <li><span>{index + 1}</span>{operationLabels[operationType(operation)]}{operation.type === 'masked' ? ` · ${operation.invert ? 'Outside mask' : 'Inside mask'}` : ''}</li>
              {/each}
            </ol>
          </section>
        {/if}
      </div>
    </aside>
  </main>

  <div class="viewbar" aria-label="Preview controls">
    <button type="button" class:active={comparison} disabled={!metadata || opening} on:click={() => (comparison = !comparison)}>
      ◫ <span>Compare</span>
    </button>
    <i></i>
    <button type="button" disabled={!metadata || opening} aria-label="Zoom out" on:click={() => (zoom = Math.max(25, zoom - 25))}>−</button>
    <span class="zoom-value">{zoom}%</span>
    <button type="button" disabled={!metadata || opening} aria-label="Zoom in" on:click={() => (zoom = Math.min(1600, zoom + (zoom >= 400 ? 100 : 25)))}>＋</button>
    <button type="button" disabled={!metadata || opening} on:click={() => (zoom = 100)}>Fit</button>
  </div>

  <StatusBar
    dimensions={metadata ? `${selectionCanvasWidth} × ${selectionCanvasHeight} · ${metadata.format}` : 'No image loaded'}
    {zoom}
    operationCount={operations.length}
    {processingTime}
    isCurrent={previewCurrent}
    rendering={processing && !opening}
    refining={refineBusy}
    {exporting}
    {opening}
  />
</div>

{#if refineOriginalMask}
  <RefineSelectionDialog
    originalMask={refineOriginalMask}
    previewMask={refinePreviewMask}
    originalImageUrl={previewUrl ?? originalUrl ?? ''}
    busy={refineBusy}
    error={refineError}
    parameters={refineParameters}
    onparameterschange={updateRefineParameters}
    onapply={applyRefineSelection}
    oncancel={cancelRefineSelection}
  />
{/if}

{#if recoveryOffer}
  <div class="recovery-banner" role="alertdialog" aria-label="Recovered work available">
    <div>
      <strong>PhotoForge found unsaved work</strong>
      <small>
        {recoveryOffer.documentName} · saved {recoveryOffer.savedAt} ·
        {formatBytes(recoveryOffer.bytes)}
        {#if recoveryOffer.projectPath}
          · from {recoveryOffer.projectPath.split(/[\\/]/).pop()}
        {/if}
      </small>
    </div>
    <div class="recovery-actions">
      <button type="button" disabled={layerBusy} on:click={acceptRecovery}>Recover</button>
      <button type="button" disabled={layerBusy} on:click={dismissRecovery}>Discard</button>
    </div>
  </div>
{/if}

<AdjustmentLayerDialog
  operation={adjustmentDraft}
  mode={adjustmentMode}
  layerName={adjustmentLayerId
    ? (layerDocument && findLayer(layerDocument, adjustmentLayerId)?.name) || 'adjustment layer'
    : ''}
  onchange={updateAdjustmentDraft}
  onconfirm={confirmAdjustment}
  oncancel={cancelAdjustment}
/>

{#if toast}
  <div class="toast" class:error={toastKind === 'error'} role="status">
    <span>{toastKind === 'error' ? '!' : '✓'}</span>{toast}
    <button type="button" aria-label="Dismiss message" on:click={() => (toast = '')}>×</button>
  </div>
{/if}

{#if smartEditing}
  {#key smartEditing.sourceId}
    <SmartContentsEditor parentDocument={smartEditing.document} sourceId={smartEditing.sourceId} {documentId}
      nextRequestId={() => ++requestId} onsave={saveSmartContents}
      oncancel={() => { smartEditing = null; schedulePreview(); }} />
  {/key}
{/if}

{#if closePrompt}
  <div class="modal-backdrop confirm-backdrop" role="presentation">
    <dialog open class="modal close-modal" aria-labelledby="close-prompt-title">
      <div class="modal-heading">
        <div>
          <span>Close PhotoForge</span>
          <h1 id="close-prompt-title">
            {closePrompt === 'busy' ? 'An operation is still running' : 'This document has unsaved changes'}
          </h1>
        </div>
        <button type="button" aria-label="Cancel closing PhotoForge" on:click={cancelClose}>×</button>
      </div>
      <p class="modal-footnote">
        {#if closePrompt === 'busy'}
          A file or layer operation has not finished. Closing now abandons it. If nothing appears to be
          happening, the operation has stalled and closing again from the title bar will quit immediately.
        {:else}
          Closing now discards every change since the last save. Recovery snapshots are taken
          periodically, so some work may be recoverable, but the unsaved document itself is not kept.
        {/if}
      </p>
      <div class="modal-actions">
        <button type="button" on:click={cancelClose}>Keep working</button>
        <button type="button" class="primary" on:click={confirmClose}>
          {closePrompt === 'busy' ? 'Close anyway' : 'Discard and close'}
        </button>
      </div>
    </dialog>
  </div>
{/if}

{#if modelRun}
  <ModelRunDialog {...modelRun} on:cancel={cancelModelRun} />
{/if}

{#if discardPrompt}
  <div class="modal-backdrop confirm-backdrop" role="presentation">
    <dialog open class="modal close-modal" aria-labelledby="discard-prompt-title">
      <div class="modal-heading">
        <div>
          <span>Unsaved changes</span>
          <h1 id="discard-prompt-title">Discard the changes to this document?</h1>
        </div>
        <button type="button" aria-label="Dismiss this question and keep working" on:click={() => answerDiscard(false)}>×</button>
      </div>
      <p class="modal-footnote">
        This document has changes that are not saved to a project. Continuing replaces it, and
        they are gone. Recovery snapshots are taken periodically, so some work may be
        recoverable, but the document itself is not kept.
      </p>
      <div class="modal-actions">
        <button type="button" use:focusOnMount on:click={() => answerDiscard(false)}>Keep working</button>
        <button type="button" class="primary" on:click={() => answerDiscard(true)}>Discard and continue</button>
      </div>
    </dialog>
  </div>
{/if}

{#if pluginsOpen}
  <PluginManager
    onclose={() => (pluginsOpen = false)}
    onmessage={notify}
    onchange={pluginsChanged}
  />
{/if}

{#if automationOpen}
  <AutomationDialog
    specs={operationSpecs}
    {macros}
    plugins={pluginsInstalled}
    selectedId={macroSelectedId}
    notices={macroNotices}
    hasDocument={Boolean(layerDocument)}
    onchange={persistMacros}
    oncheck={checkMacro}
    onrun={runMacro}
    onrecord={startRecording}
    onimport={importMacro}
    onexport={exportMacro}
    onclose={() => (automationOpen = false)}
  />
{/if}

{#if filterDialogOpen}
  <PluginFilterDialog
    plugins={runnableFilters}
    layer={selectedLayer
      ? { name: selectedLayer.name, pixel: selectedLayer.content.type === 'pixel', locked: selectedLayer.locked }
      : null}
    linearDocument={layerDocument?.precision === 'linear_srgb_f32'}
    remembered={pluginRememberedValues}
    onrun={runPluginFilter}
    oncancel={() => (filterDialogOpen = false)}
  />
{/if}

{#if psdReport}
  <PsdImportReportDialog
    report={psdReport.report}
    mode={psdReport.mode}
    fileName={psdReport.fileName}
    onclose={() => (psdReport = null)}
  />
{/if}

{#if commandDialog}
  <PluginCommandDialog
    plugin={commandDialog.plugin}
    command={commandDialog.command}
    operations={operationSpecs}
    remembered={commandDialog.remembered}
    onrun={(values) => commandDialog && void runPluginCommandNow(commandDialog.plugin, commandDialog.command.id, values)}
    oncancel={() => (commandDialog = null)}
  />
{/if}

{#if paletteOpen}
  <CommandPalette commands={paletteCommands} onclose={() => (paletteOpen = false)} />
{/if}

{#if sourceDialog}
  <OversizedSourceDialog
    admission={sourceDialog}
    startInRegion={Boolean(sourceDialogChange)}
    initialRect={sourceDialogChange?.initial ?? null}
    onopen={openSourceSelection}
    oncancel={closeSourceDialog}
  />
{/if}

{#if newDocumentOpen}
  <div
    class="modal-backdrop"
    role="presentation"
    on:click={(event) => event.target === event.currentTarget && closeNewDocument()}
  >
    <dialog open class="modal new-document-modal" aria-labelledby="new-document-title">
      <div class="modal-heading">
        <div><span>New document</span><h1 id="new-document-title">Start with a blank canvas</h1></div>
        <button type="button" aria-label="Close new document dialog" on:click={closeNewDocument}>×</button>
      </div>
      <p class="modal-footnote">The canvas is created as linear-float content so text, shapes, masks and smart objects remain editable.</p>
      <form on:submit|preventDefault={createNewDocument}>
        <label>Width (px)
          <input id="new-document-width" type="number" min="1" max="32768" step="1" bind:value={newDocumentWidth} />
        </label>
        <label>Height (px)
          <input type="number" min="1" max="32768" step="1" bind:value={newDocumentHeight} />
        </label>
        <div class="modal-actions">
          <button type="button" on:click={closeNewDocument}>Cancel</button>
          <button type="submit" class="primary">Create document</button>
        </div>
      </form>
    </dialog>
  </div>
{/if}

{#if settingsOpen}
  <div
    class="modal-backdrop"
    role="presentation"
    on:click={(event) => event.target === event.currentTarget && closeSettings()}
  >
    <dialog bind:this={settingsDialog} open class="modal" aria-labelledby="settings-title" on:keydown={trapSettingsFocus}>
      <div class="modal-heading">
        <div><span>Settings</span><h1 id="settings-title">Local by design</h1></div>
        <button bind:this={settingsCloseButton} type="button" aria-label="Close settings" on:click={closeSettings}>×</button>
      </div>
      <nav class="settings-tabs" aria-label="Settings pages">
        <button type="button" class:active={settingsPage === 'general'} on:click={() => (settingsPage = 'general')}>General</button>
        <button type="button" class:active={settingsPage === 'workspace'} on:click={() => (settingsPage = 'workspace')}>Workspace</button>
        <button type="button" class:active={settingsPage === 'memory'} on:click={() => (settingsPage = 'memory')}>Memory</button>
        <button type="button" class:active={settingsPage === 'components'} on:click={() => (settingsPage = 'components')}>Components</button>
        <button type="button" class:active={settingsPage === 'diagnostics'} on:click={() => (settingsPage = 'diagnostics')}>Diagnostics</button>
        <button type="button" class:active={settingsPage === 'privacy'} on:click={() => (settingsPage = 'privacy')}>Local AI Privacy</button>
      </nav>
      {#if settingsPage === 'general'}
        <div class="setting-row">
          <span class="setting-icon">⌂</span>
          <div><strong>On-device processing</strong><p>Images and edits never leave this computer.</p></div>
          <em>Always on</em>
        </div>
        <div class="setting-row">
          <span class="setting-icon">⌁</span>
          <div><strong>Interactive preview</strong><p>Uses a copy capped at 1600 pixels. Exports use full resolution.</p></div>
          <em>Balanced</em>
        </div>
        <div class="setting-row">
          <span class="setting-icon">◎</span>
          <div><strong>Analytics and telemetry</strong><p>PhotoForge includes no analytics, crash reporting, or remote logs.</p></div>
          <em>Off</em>
        </div>
        <div class="guided-settings" aria-labelledby="guided-settings-title">
          <h2 id="guided-settings-title">Guided Edit preferences</h2>
          <label>
            <span><strong>Show warnings</strong><small>Display conservative limitations in each proposed plan.</small></span>
            <input
              type="checkbox"
              checked={guidedSettings.showWarnings}
              on:change={(event) => updateGuidedSetting('showWarnings', event.currentTarget.checked)}
            />
          </label>
          <label>
            <span><strong>Show confidence</strong><small>Display heuristic rule-match strength.</small></span>
            <input
              type="checkbox"
              checked={guidedSettings.showConfidence}
              on:change={(event) => updateGuidedSetting('showConfidence', event.currentTarget.checked)}
            />
          </label>
          <label>
            <span><strong>Automatically open plan inspector</strong><small>Open operation editing immediately after planning.</small></span>
            <input
              type="checkbox"
              checked={guidedSettings.autoOpenPlanInspector}
              on:change={(event) => updateGuidedSetting('autoOpenPlanInspector', event.currentTarget.checked)}
            />
          </label>
          <label>
            <span><strong>Remember prompt history</strong><small>Keep up to 25 requests in local browser storage.</small></span>
            <input
              type="checkbox"
              checked={guidedSettings.rememberPromptHistory}
              on:change={(event) => updateGuidedSetting('rememberPromptHistory', event.currentTarget.checked)}
            />
          </label>
        </div>
        <p class="modal-footnote">The original file is never modified by default. Export always asks for a new location.</p>
      {:else if settingsPage === 'workspace'}
        <WorkspaceSettings />
      {:else if settingsPage === 'memory'}
        <ResourceSettings />
      {:else if settingsPage === 'components'}
        <ComponentsSettings />
      {:else if settingsPage === 'diagnostics'}
        <DiagnosticsSettings />
        <ModelManager
          runBlocked={modelRunBlocked}
          onrun={runModelOnLayer}
          onstatus={(status) => (inferenceStatus = status)}
        />
      {:else}
        <LocalAiPrivacy />
      {/if}
    </dialog>
  </div>
{/if}
