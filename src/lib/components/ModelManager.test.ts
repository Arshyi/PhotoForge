import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import ModelManager from './ModelManager.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
const invokeMock = vi.mocked(invoke);

// Braces matter: mockReset() returns the mock, and a value returned from
// beforeEach is treated by vitest as a teardown callback.
beforeEach(() => {
  invokeMock.mockReset();
});

const capabilities = (available: boolean, reason: string) =>
  [
    'superResolution',
    'denoise',
    'deblur',
    'artifactRemoval',
    'segmentation',
    'faceRestoration',
    'inpainting'
  ].map((capability) => ({ capability, available, models: [], reason }));

const emptyStatus = {
  runtimeCompiled: true,
  runtime: 'tract (pure Rust, CPU)',
  modelDirectory: 'C:\\Local\\PhotoForge\\inference-models',
  installed: [],
  capabilities: capabilities(false, 'No model for this capability is installed.'),
  classicalOnly: true
};

const model = {
  id: 'upscale-2x',
  name: 'Test Upscaler',
  version: '1.0',
  architecture: 'test',
  capability: 'superResolution',
  format: 'onnx',
  colorSpace: 'encodedSrgb',
  normalization: 'unitRange',
  inputChannels: 3,
  outputChannels: 3,
  scale: 2,
  tileSize: 128,
  tileOverlap: 16,
  fileBytes: 4096,
  sha256: 'a'.repeat(64),
  license: 'CC0',
  source: 'authored for tests'
};

describe('ModelManager', () => {
  it('says plainly that the editor works with no model installed', async () => {
    invokeMock.mockResolvedValue(emptyStatus as never);
    const view = render(ModelManager);
    expect(await view.findByText('No models installed.')).toBeTruthy();
    expect(view.getByTestId('classical-only')).toBeTruthy();
    expect(view.getByText(/never downloads models/)).toBeTruthy();
  });

  it('reports why each capability is unavailable rather than hiding it', async () => {
    invokeMock.mockResolvedValue(emptyStatus as never);
    const view = render(ModelManager);
    await view.findByText('No models installed.');
    const states = view.getAllByText('Unavailable');
    expect(states).toHaveLength(7);
    expect(view.getAllByText(/No model for this capability is installed/)).toHaveLength(7);
  });

  it('shows an installed model with the hash it was installed under', async () => {
    invokeMock.mockResolvedValue({
      ...emptyStatus,
      installed: [model],
      classicalOnly: false,
      capabilities: emptyStatus.capabilities.map((capability) =>
        capability.capability === 'superResolution'
          ? { ...capability, available: true, models: ['upscale-2x'], reason: '' }
          : capability
      )
    } as never);
    const view = render(ModelManager);
    expect(await view.findByText('Test Upscaler')).toBeTruthy();
    expect(view.getByText('a'.repeat(64))).toBeTruthy();
    expect(view.getByText('Licence: CC0')).toBeTruthy();
    expect(view.getByText('Available')).toBeTruthy();
    expect(view.queryByTestId('classical-only')).toBeNull();
  });

  it('reports a missing licence as unknown rather than as permissive', async () => {
    invokeMock.mockResolvedValue({
      ...emptyStatus,
      installed: [{ ...model, license: '' }],
      classicalOnly: false
    } as never);
    const view = render(ModelManager);
    expect(await view.findByText('Licence: not stated')).toBeTruthy();
  });

  it('removes a model by id and shows the result', async () => {
    invokeMock.mockImplementation((command) => {
      if (command === 'remove_inference_model') return Promise.resolve(emptyStatus) as never;
      return Promise.resolve({
        ...emptyStatus,
        installed: [model],
        classicalOnly: false
      }) as never;
    });
    const view = render(ModelManager);
    await fireEvent.click(await view.findByRole('button', { name: 'Remove Test Upscaler' }));
    await waitFor(() => expect(view.getByText('No models installed.')).toBeTruthy());
    expect(invokeMock).toHaveBeenCalledWith('remove_inference_model', { id: 'upscale-2x' });
  });

  it('adds a model from a chosen file, with a scale only for super resolution', async () => {
    invokeMock.mockResolvedValue(emptyStatus as never);
    vi.mocked(open).mockResolvedValue(String.raw`C:\models\clean up.onnx` as never);
    const view = render(ModelManager);
    await fireEvent.click(await view.findByRole('button', { name: 'Add a model…' }));
    const form = await view.findByRole('form', { name: 'Add a model' });
    expect((view.getByLabelText('Id') as HTMLInputElement).value).toBe('clean-up');
    expect(view.queryByLabelText('Scale factor')).toBeNull();

    await fireEvent.change(view.getByLabelText('What it does'), { target: { value: 'superResolution' } });
    await fireEvent.input(view.getByLabelText('Scale factor'), { target: { value: '4' } });
    await fireEvent.change(view.getByLabelText('What it does'), { target: { value: 'denoise' } });
    await fireEvent.submit(form);

    await waitFor(() => expect(view.queryByRole('form', { name: 'Add a model' })).toBeNull());
    const [, args] = invokeMock.mock.calls.find(([name]) => name === 'import_inference_model') as [
      string,
      { request: Record<string, unknown> }
    ];
    expect(args.request).toMatchObject({
      path: String.raw`C:\models\clean up.onnx`,
      id: 'clean-up',
      capability: 'denoise',
      scale: 1,
      tileSize: 128,
      colorSpace: 'encodedSrgb'
    });
  });

  it('adds a selection model by its family and input size', async () => {
    invokeMock.mockResolvedValue(emptyStatus as never);
    vi.mocked(open).mockResolvedValue(String.raw`C:\models\u2netp.onnx` as never);
    const onstatus = vi.fn();
    const view = render(ModelManager, { onstatus });
    await fireEvent.click(await view.findByRole('button', { name: 'Add a model…' }));
    const form = await view.findByRole('form', { name: 'Add a model' });
    await fireEvent.change(view.getByLabelText('What it does'), { target: { value: 'segmentation' } });

    // What a picture-to-picture model is asked does not apply.
    expect(view.queryByLabelText('Tile size (pixels)')).toBeNull();
    expect(view.queryByLabelText('Tile overlap (pixels)')).toBeNull();
    expect(view.queryByLabelText('Value range')).toBeNull();
    const size = () => (view.getByLabelText('Input size (pixels)') as HTMLInputElement).value;
    expect(size()).toBe('320');
    await fireEvent.change(view.getByLabelText('Model family'), { target: { value: 'modnet' } });
    expect(size()).toBe('512');
    await fireEvent.input(view.getByLabelText('Input size (pixels)'), { target: { value: '448' } });
    onstatus.mockClear();
    await fireEvent.submit(form);

    await waitFor(() => expect(view.queryByRole('form', { name: 'Add a model' })).toBeNull());
    const [, args] = invokeMock.mock.calls.find(([name]) => name === 'import_inference_model') as [
      string,
      { request: Record<string, unknown> }
    ];
    expect(args.request).toMatchObject({
      capability: 'segmentation',
      preprocessing: 'none',
      normalization: 'signedUnitRange',
      inputChannels: 3,
      outputChannels: 1,
      scale: 1,
      tileSize: 448,
      tileOverlap: 0
    });
    // The rest of the window is told what is installed now.
    await waitFor(() => expect(onstatus).toHaveBeenCalledWith(emptyStatus));
  });

  it('keeps the form and shows the reason when the model is refused', async () => {
    invokeMock.mockImplementation((command) =>
      command === 'import_inference_model'
        ? (Promise.reject(new Error('this is not an ONNX file')) as never)
        : (Promise.resolve(emptyStatus) as never)
    );
    vi.mocked(open).mockResolvedValue('bad.onnx' as never);
    const view = render(ModelManager);
    await fireEvent.click(await view.findByRole('button', { name: 'Add a model…' }));
    await fireEvent.submit(await view.findByRole('form', { name: 'Add a model' }));
    expect(await view.findByText(/not an ONNX file/)).toBeTruthy();
    expect(view.getByRole('form', { name: 'Add a model' })).toBeTruthy();
  });

  it('surfaces a failure instead of rendering nothing', async () => {
    invokeMock.mockRejectedValue(new Error('the model store is unreadable') as never);
    const view = render(ModelManager);
    expect(await view.findByRole('alert')).toBeTruthy();
    expect(view.getByText(/unreadable/)).toBeTruthy();
  });
});
