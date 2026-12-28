/** Installing a local model and running it: the commands, and the rules the interface shares with them. */
import { invoke } from '@tauri-apps/api/core';
import type { InferenceModel } from './types/editor';
import type { LayerPixelsResult, ProjectLoadResult } from './layers/types';

export const CAPABILITY_LABELS: Record<string, string> = {
  superResolution: 'Super Resolution',
  denoise: 'Denoise',
  deblur: 'Deblur',
  artifactRemoval: 'Artifact Removal',
  segmentation: 'Segmentation',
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
}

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

/** Why a model cannot be run yet, or null. The backend refuses the same ones. */
export function runRefusal(model: InferenceModel): string | null {
  if (model.capability === 'segmentation' || model.capability === 'inpainting') {
    return 'Segmentation and inpainting models cannot be run yet.';
  }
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
