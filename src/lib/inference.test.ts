import { describe, expect, it } from 'vitest';
import { importDefaults, modelIdFrom, runRefusal } from './inference';
import type { InferenceModel } from './types/editor';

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
    expect(runRefusal(model('segmentation'))).toMatch(/cannot be run yet/);
    expect(runRefusal(model('inpainting'))).toMatch(/cannot be run yet/);
    expect(runRefusal(model('denoise', 1))).toMatch(/three colour channels/);
  });
});
