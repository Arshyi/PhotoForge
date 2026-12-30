/** Installing a local model and running it: the commands, and the rules the interface shares with them. */
import { invoke } from '@tauri-apps/api/core';
import type { InferenceModel, InferenceStatus } from './types/editor';
import type { LayerPixelsResult, ProjectLoadResult } from './layers/types';

export const CAPABILITY_LABELS: Record<string, string> = {
  superResolution: 'Super Resolution',
  denoise: 'Denoise',
  deblur: 'Deblur',
  artifactRemoval: 'Artifact Removal',
  segmentation: 'Select subject',
  faceRestoration: 'Face Restoration',
  inpainting: 'Inpainting'
};

export interface ModelImportRequest {
  path: string;
  id: string;
  name: string;
  version: string;
  architecture: string;
  capability: string;
  colorSpace: 'encodedSrgb' | 'linearSrgb';
  normalization: 'unitRange' | 'signedUnitRange';
  inputChannels: number;
  outputChannels: number;
  scale: number;
  tileSize: number;
  tileOverlap: number;
  license: string;
  source: string;
  /** Selection models only. */
  preprocessing?: Preprocessing;
}

export type Preprocessing = 'none' | 'imageNet';

/** How a family of selection models is fed. The file does not say, so the person picks one. */
export interface SelectionPreset {
  id: string;
  label: string;
  preprocessing: Preprocessing;
  normalization: ModelImportRequest['normalization'];
  /** The square the model was made for. */
  inputSize: number;
}

export const SELECTION_PRESETS: readonly SelectionPreset[] = [
  { id: 'u2net', label: 'U²-Net (u2netp, u2net)', preprocessing: 'imageNet', normalization: 'unitRange', inputSize: 320 },
  { id: 'modnet', label: 'MODNet (portraits)', preprocessing: 'none', normalization: 'signedUnitRange', inputSize: 512 },
  { id: 'unit', label: 'Values 0 to 1 (MediaPipe selfie)', preprocessing: 'none', normalization: 'unitRange', inputSize: 256 }
];

export interface RunProgress {
  running: boolean;
  tilesDone: number;
  tilesTotal: number;
}

/** A file name as a model id: the characters an id may hold, and nothing that steers a path. */
export function modelIdFrom(path: string): string {
  const file = path.split(/[\\/]/).pop() ?? '';
  const id = file
    .replace(/\.onnx$/i, '')
    .replace(/[^A-Za-z0-9._-]+/g, '-')
    .replace(/^[.-]+|-+$/g, '')
    .slice(0, 64);
  return id || 'model';
}

/** What the form starts with. The model file does not say these things, so the person can change them. */
export function importDefaults(path: string): ModelImportRequest {
  const id = modelIdFrom(path);
  return {
    path,
    id,
    name: id,
    version: '1',
    architecture: 'unknown',
    capability: 'denoise',
    colorSpace: 'encodedSrgb',
    normalization: 'unitRange',
    inputChannels: 3,
    outputChannels: 3,
    scale: 1,
    tileSize: 128,
    tileOverlap: 16,
    license: '',
    source: ''
  };
}

/**
 * What is sent to install the model the form describes. A selection model takes three channels,
 * returns one and is shown the whole picture at its own input size; the form asks only for the
 * family and that size.
 */
export function importRequest(form: ModelImportRequest, preset: SelectionPreset, inputSize: number): ModelImportRequest {
  if (form.capability !== 'segmentation') {
    // Only super resolution may make the picture larger.
    return { ...form, scale: form.capability === 'superResolution' ? form.scale : 1 };
  }
  return {
    ...form,
    preprocessing: preset.preprocessing,
    normalization: preset.normalization,
    inputChannels: 3,
    outputChannels: 1,
    scale: 1,
    tileSize: inputSize,
    tileOverlap: 0
  };
}

/** Why a model cannot make a selection, or null. The backend refuses the same ones. */
export function selectionRefusal(model: InferenceModel): string | null {
  if (model.capability !== 'segmentation') return 'Only a selection model can select a subject.';
  if (model.inputChannels !== 3 || model.outputChannels !== 1) {
    return 'Only selection models that take three colour channels and return one can be run. Remove it and add it again.';
  }
  if (!model.preprocessing) {
    return 'This model was added without saying how to prepare the picture for it. Remove it and add it again.';
  }
  return null;
}

/** The installed models that Select subject can use. */
export function selectionModels(status: InferenceStatus | null): InferenceModel[] {
  return (status?.installed ?? []).filter((model) => selectionRefusal(model) === null);
}

/** Why Select subject cannot be used, or empty when it can. */
export function selectionBlocked(status: InferenceStatus | null): string {
  if (!status) return 'Reading the installed models…';
  if (!status.runtimeCompiled) return 'Select subject needs the inference runtime, which this build does not have.';
  if (selectionModels(status).length) return '';
  return (status.installed ?? []).some((model) => model.capability === 'segmentation')
    ? 'The installed selection model cannot be run. Remove it and add it again in Settings → Diagnostics.'
    : 'Add a selection model in Settings → Diagnostics to select a subject. PhotoForge downloads none.';
}

/** Why a model cannot be run on a layer, or null. The backend refuses the same ones. */
export function runRefusal(model: InferenceModel): string | null {
  if (model.capability === 'segmentation') {
    return selectionRefusal(model) ?? 'Run it with Select subject, in the Selections panel.';
  }
  if (model.capability === 'inpainting') return 'Inpainting models cannot be run yet.';
  if (model.inputChannels !== 3 || model.outputChannels !== 3) {
    return 'Only models that take and return three colour channels can be run yet.';
  }
  return null;
}

export function importModel(request: ModelImportRequest): Promise<InferenceModel> {
  return invoke<InferenceModel>('import_inference_model', { request });
}

export function runModel(modelId: string, pixelId: string, documentId: number): Promise<LayerPixelsResult> {
  return invoke<LayerPixelsResult>('run_inference_model', { modelId, pixelId, documentId });
}

export function openModelResult(
  modelId: string,
  pixelId: string,
  documentId: number,
  name: string,
  requestId: number
): Promise<ProjectLoadResult> {
  return invoke<ProjectLoadResult>('open_inference_result', { modelId, pixelId, documentId, name, requestId });
}

export function runProgress(): Promise<RunProgress> {
  return invoke<RunProgress>('inference_run_progress');
}

export function cancelRun(): Promise<void> {
  return invoke<void>('cancel_inference_run');
}
