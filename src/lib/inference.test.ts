import { describe, expect, it } from 'vitest';
import {
  SELECTION_PRESETS,
  importDefaults,
  importRequest,
  modelIdFrom,
  runRefusal,
  selectionBlocked,
  selectionModels,
  selectionRefusal
} from './inference';
import type { InferenceModel, InferenceStatus } from './types/editor';

describe('a model file name as an id', () => {
  it.each([
    [String.raw`C:\models\realesr-general x4.onnx`, 'realesr-general-x4'],
    ['/tmp/DnCNN_3.onnx', 'DnCNN_3'],
    ['..hidden.onnx', 'hidden'],
    ['модель.onnx', 'model'],
    [`${'a'.repeat(90)}.onnx`, 'a'.repeat(64)]
  ])('%s', (path, id) => {
    expect(modelIdFrom(path)).toBe(id);
    // The backend's rule: letters, digits, dash, underscore and dot, not starting with a dot.
    expect(id).toMatch(/^[A-Za-z0-9_-][A-Za-z0-9._-]*$/);
  });

  it('starts the form with the common case', () => {
    expect(importDefaults('a.onnx')).toMatchObject({
      id: 'a', name: 'a', capability: 'denoise', scale: 1, inputChannels: 3, outputChannels: 3
    });
  });
});

describe('which models can be run', () => {
  const model = (capability: string, channels = 3) =>
    ({ capability, inputChannels: channels, outputChannels: channels }) as InferenceModel;

  it('runs picture-to-picture colour models', () => {
    for (const capability of ['superResolution', 'denoise', 'deblur', 'artifactRemoval', 'faceRestoration']) {
      expect(runRefusal(model(capability))).toBeNull();
    }
  });

  it('refuses what the backend refuses', () => {
    // A three-channel segmentation model cannot select, and is not run on a layer either.
    expect(runRefusal(model('segmentation'))).toMatch(/return one/);
    expect(runRefusal(model('inpainting'))).toMatch(/cannot be run yet/);
    expect(runRefusal(model('denoise', 1))).toMatch(/three colour channels/);
  });
});

const selecting = {
  id: 'select',
  capability: 'segmentation',
  inputChannels: 3,
  outputChannels: 1,
  preprocessing: 'imageNet'
} as InferenceModel;

describe('which models can select a subject', () => {
  it('takes a selection model that says how to prepare the picture', () => {
    expect(selectionRefusal(selecting)).toBeNull();
    expect(selectionRefusal({ ...selecting, preprocessing: 'none' })).toBeNull();
    // It is run from the Selections panel, not on a layer, and the list says so.
    expect(runRefusal(selecting)).toMatch(/Select subject/);
  });

  it.each([
    [{ capability: 'denoise' }, /Only a selection model/],
    [{ outputChannels: 3 }, /return one/],
    [{ inputChannels: 1 }, /three colour channels/],
    [{ preprocessing: null }, /add it again/],
    [{ preprocessing: undefined }, /add it again/]
  ])('refuses %o', (change, why) => {
    expect(selectionRefusal({ ...selecting, ...change })).toMatch(why);
  });

  const status = (installed: InferenceModel[], runtimeCompiled = true) =>
    ({ runtimeCompiled, installed }) as InferenceStatus;

  it('says what is missing when Select subject cannot be used', () => {
    expect(selectionBlocked(null)).toMatch(/Reading/);
    expect(selectionBlocked(status([selecting], false))).toMatch(/runtime/);
    expect(selectionBlocked(status([]))).toMatch(/Add a selection model/);
    expect(selectionBlocked(status([{ ...selecting, preprocessing: null }]))).toMatch(/add it again/);
    expect(selectionBlocked(status([selecting]))).toBe('');
  });

  it('lists only the models that can', () => {
    const other = { ...selecting, id: 'old', preprocessing: null };
    expect(selectionModels(status([other, selecting])).map((model) => model.id)).toEqual(['select']);
    expect(selectionModels(null)).toEqual([]);
    // A reply without the list is not a crash.
    expect(selectionModels({} as InferenceStatus)).toEqual([]);
  });
});

describe('what is sent to install a model', () => {
  const form = { ...importDefaults('m.onnx'), tileSize: 200, tileOverlap: 20, scale: 4 };

  it.each([
    ['u2net', 'imageNet', 'unitRange', 320],
    ['modnet', 'none', 'signedUnitRange', 512],
    ['unit', 'none', 'unitRange', 256]
  ])('gives the %s family its preparation, three channels in and one out', (id, preprocessing, normalization, size) => {
    const preset = SELECTION_PRESETS.find((item) => item.id === id)!;
    expect(preset.inputSize).toBe(size);
    expect(importRequest({ ...form, capability: 'segmentation' }, preset, 384)).toMatchObject({
      preprocessing,
      normalization,
      inputChannels: 3,
      outputChannels: 1,
      scale: 1,
      tileSize: 384,
      tileOverlap: 0
    });
  });

  it('leaves other kinds as the form has them, with a scale only for super resolution', () => {
    const preset = SELECTION_PRESETS[0];
    const denoise = importRequest(form, preset, 384);
    expect(denoise).toMatchObject({ scale: 1, tileSize: 200, tileOverlap: 20, outputChannels: 3 });
    expect(denoise).not.toHaveProperty('preprocessing');
    expect(importRequest({ ...form, capability: 'superResolution' }, preset, 384).scale).toBe(4);
  });
});
