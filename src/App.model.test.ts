/**
 * Running an installed local model from the app window: what is sent, where the result goes,
 * and what the person is told when it cannot or will not happen.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import App from './App.svelte';
import registry from '../src-tauri/tests/fixtures/operation_registry.json';
import { createDocument, createPixelLayer } from './lib/layers/tree';
import type { LayerDocument } from './lib/layers/types';
import type { OperationSpec, TransactionRequest } from './lib/operations/types';
import { statusFixture } from './lib/plugins/testing';

vi.setConfig({ testTimeout: 30_000 });
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async () => () => undefined })
}));
vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({ onCloseRequested: async () => () => undefined })
}));

const previewUrl = 'data:image/png;base64,b3JpZ2luYWw=';
const calls = (command: string) => vi.mocked(invoke).mock.calls.filter(([name]) => name === command);
const requests = () => calls('apply_transaction').map(([, args]) => (args as { request: TransactionRequest }).request);

let scale = 1;
/** What the run command does; a test replaces it to fail or to wait. */
let run: () => Promise<unknown>;

function project(name: string, width: number, height: number, documentId = 9100) {
  const layer = createPixelLayer('Image', 'px1', width, height);
  const document = createDocument(width, height, [layer], 'linear_srgb_f32');
  return {
    documentId,
    isCurrent: true,
    metadata: {
      filename: name, width, height, format: 'OpenEXR', fileSize: 1024, colorSpace: 'Linear sRGB',
      bitDepth: 32, hasAlpha: true, createdAt: null, modifiedAt: null, cameraModel: null, exifAvailable: false
    },
    originalPreviewDataUrl: previewUrl,
    previewDataUrl: previewUrl,
    document,
    operations: [],
    canvasWidth: width,
    canvasHeight: height,
    applicationVersion: '0.15.4',
    createdAt: '2026-12-28T00:00:00.000Z',
    modifiedAt: '2026-12-28T00:00:00.000Z',
    processingTimeMs: 3,
    pluginRequirements: []
  };
}

const model = () => ({
  id: 'clean', name: 'Cleaner', version: '1', architecture: 'test',
  capability: scale > 1 ? 'superResolution' : 'denoise', format: 'onnx', colorSpace: 'encodedSrgb',
  normalization: 'unitRange', inputChannels: 3, outputChannels: 3, scale, tileSize: 128, tileOverlap: 16,
  fileBytes: 4096, sha256: 'a'.repeat(64), license: '', source: ''
});

beforeEach(() => {
  localStorage.clear();
  scale = 1;
  run = async () => ({ pixelId: 'px-model', width: 16, height: 12, filename: null, raw: null, origin: null });
  vi.mocked(open).mockReset();
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
    () =>
      ({
        createImageData: (width: number, height: number) => ({ data: new Uint8ClampedArray(width * height * 4), width, height }),
        putImageData: vi.fn(),
        clearRect: vi.fn()
      }) as unknown as CanvasRenderingContext2D
  );
  vi.mocked(invoke).mockReset().mockImplementation(async (command, options) => {
    const args = (options ?? {}) as Record<string, any>;
    switch (command) {
      case 'list_plugins': return statusFixture([]);
      case 'document_plugin_status': return [];
      case 'list_operations': return registry as unknown as OperationSpec[];
      case 'import_exr_document':
        return {
          project: project('shot.exr', 16, 12),
          report: { format: 'OpenEXR', width: 16, height: 12, bitDepth: 32, colorMode: 'RGB', layersImported: 1, groupsImported: 0, entries: [] }
        };
      case 'inference_status':
        return {
          runtimeCompiled: true, runtime: 'tract (pure Rust, CPU)', modelDirectory: 'C:\\models',
          installed: [model()], capabilities: [], classicalOnly: false
        };
      case 'run_inference_model': return run();
      case 'open_inference_result': return project(args.name, 32, 24, 9200);
      case 'inference_run_progress': return { running: true, tilesDone: 1, tilesTotal: 4 };
      case 'apply_transaction': {
        const request = args.request as TransactionRequest;
        const document = structuredClone(request.document) as LayerDocument;
        for (const step of request.steps) {
          if (step.op !== 'core.layer.place_pixels') continue;
          const place = (step.params ?? {}) as Record<string, any>;
          const placed = createPixelLayer(place.name, place.pixelId, place.width, place.height);
          document.layers.push(placed);
          document.activeLayerId = placed.id;
        }
        return { document, revision: 'r'.repeat(64), label: request.label, steps: [], createdPixelIds: [], lastCreated: null };
      }
      case 'render_layer_composite':
      case 'render_preview':
        return { requestId: args.requestId, isCurrent: true, previewDataUrl: previewUrl, processingTime: 1, processingTimeMs: 1, operationCount: 0, missingPlugins: [] };
      case 'render_layer_thumbnail': return { layerId: args.layerId, previewDataUrl: previewUrl, width: 16, height: 12 };
      case 'list_recovery_snapshots': return { snapshots: [] };
      case 'analyze_image': return { isCurrent: false };
      case 'get_component_snapshot':
        return { configuration: { activePlanner: 'rule', ollamaSelectedModel: null, ollamaMaxOperations: 8 } };
      case 'get_ollama_diagnostics': return { connected: false };
      // The rest of the Diagnostics page is not under test: it says it cannot read these.
      case 'get_component_diagnostics':
      case 'render_diagnostics':
      case 'get_render_backend_mode':
      case 'default_render_cache_budget':
        throw new Error('not part of this test');
      default: return {};
    }
  });
});

afterEach(() => vi.restoreAllMocks());

async function openDocument() {
  render(App);
  vi.mocked(open).mockResolvedValueOnce(String.raw`C:\renders\shot.exr`);
  await fireEvent.click(screen.getByRole('button', { name: 'Open' }));
  const dialog = await screen.findByRole('dialog', { name: /shot\.exr/ });
  await fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
  await waitFor(() => expect(screen.queryByRole('dialog', { name: /shot\.exr/ })).toBeNull());
  await screen.findByRole('button', { name: 'Select Image' });
}

async function openModels() {
  await fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
  await fireEvent.click(await screen.findByRole('button', { name: 'Diagnostics' }));
}

describe('running a model on the selected layer', () => {
  it('puts the result in the layer’s place as one undo step, keeping the original hidden', async () => {
    await openDocument();
    await openModels();
    await fireEvent.click(await screen.findByRole('button', { name: 'Run Cleaner on the selected layer' }));
    await waitFor(() => expect(requests()).toHaveLength(1));

    const [, args] = calls('run_inference_model')[0] as [string, Record<string, any>];
    expect(args).toEqual({ modelId: 'clean', pixelId: 'px1', documentId: 9100 });
    const [place, hide] = requests()[0].steps as Array<{ op: string; params: Record<string, any> }>;
    expect(place.op).toBe('core.layer.place_pixels');
    expect(place.params).toMatchObject({ pixelId: 'px-model', width: 16, height: 12, name: 'Image (Cleaner)' });
    expect(hide.op).toBe('core.layer.set_visible');
    expect(hide.params.visible).toBe(false);
    expect(place.params.over).toEqual(hide.params.selector);
    expect(requests()[0].steps).toHaveLength(2);
    expect(await screen.findByText(/Added the result of Cleaner/)).toBeTruthy();
  });

  it('shows progress while it runs and can be cancelled, adding nothing', async () => {
    let stop: (reason: Error) => void = () => undefined;
    run = () => new Promise((_resolve, reject) => (stop = reject));
    await openDocument();
    await openModels();
    await fireEvent.click(await screen.findByRole('button', { name: 'Run Cleaner on the selected layer' }));

    const dialog = await screen.findByRole('dialog', { name: 'Running Cleaner' });
    expect(await within(dialog).findByText('Tile 1 of 4')).toBeTruthy();
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    expect(calls('cancel_inference_run')).toHaveLength(1);
    expect(within(dialog).getByText(/Stopping after the current tile/)).toBeTruthy();

    stop(new Error('Rendering was cancelled'));
    expect(await screen.findByText('The model run was cancelled.')).toBeTruthy();
    expect(screen.queryByRole('dialog', { name: 'Running Cleaner' })).toBeNull();
    expect(requests()).toHaveLength(0);
  });

  it('adds nothing when Cancel was pressed too late to stop the last tile', async () => {
    let finish: (result: unknown) => void = () => undefined;
    run = () => new Promise((resolve) => (finish = resolve));
    await openDocument();
    await openModels();
    await fireEvent.click(await screen.findByRole('button', { name: 'Run Cleaner on the selected layer' }));
    const dialog = await screen.findByRole('dialog', { name: 'Running Cleaner' });
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    finish({ pixelId: 'px-model', width: 16, height: 12, filename: null, raw: null, origin: null });
    expect(await screen.findByText('The model run was cancelled.')).toBeTruthy();
    expect(requests()).toHaveLength(0);
  });

  it('says why a run failed and leaves the document alone', async () => {
    run = async () => {
      throw new Error('This step needs more memory than the budget allows.');
    };
    await openDocument();
    await openModels();
    await fireEvent.click(await screen.findByRole('button', { name: 'Run Cleaner on the selected layer' }));
    expect(await screen.findByText(/more memory than the budget allows/)).toBeTruthy();
    expect(requests()).toHaveLength(0);
    expect(screen.queryByRole('dialog', { name: 'Running Cleaner' })).toBeNull();
  });

  it('opens a larger result as a new document instead of shrinking it into this one', async () => {
    scale = 2;
    await openDocument();
    await openModels();
    await fireEvent.click(
      await screen.findByRole('button', { name: 'Upscale the selected layer 2x into a new document' })
    );
    await waitFor(() => expect(calls('open_inference_result')).toHaveLength(1));
    const [, args] = calls('open_inference_result')[0] as [string, Record<string, any>];
    expect(args).toMatchObject({ modelId: 'clean', pixelId: 'px1', documentId: 9100, name: 'Image (2x)' });
    expect(args.requestId).toBeGreaterThan(0);
    expect(await screen.findByText(/Opened the 32 × 24 result as a new document/)).toBeTruthy();
    expect(calls('run_inference_model')).toHaveLength(0);
    expect(requests()).toHaveLength(0);

    // The result exists nowhere but in memory, so replacing it has to ask.
    await fireEvent.click(screen.getByRole('button', { name: 'New' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Create document' }));
    expect(await screen.findByRole('heading', { name: 'Discard the changes to this document?' })).toBeTruthy();
  });

  it('asks about unsaved changes with Settings out of the way, and keeps the work on refusal', async () => {
    scale = 2;
    await openDocument();
    await fireEvent.click(screen.getByRole('button', { name: 'Hide Image' }));
    await waitFor(() => expect(requests()).toHaveLength(1));
    await openModels();
    await fireEvent.click(
      await screen.findByRole('button', { name: 'Upscale the selected layer 2x into a new document' })
    );
    await screen.findByRole('heading', { name: 'Discard the changes to this document?' });
    // Both are drawn at the same depth, so an open Settings window would cover the question.
    expect(screen.queryByRole('heading', { name: 'Local by design' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Keep working' }));
    expect(calls('open_inference_result')).toHaveLength(0);
  });

  it('cannot be started with no picture open', async () => {
    render(App);
    await openModels();
    const button = await screen.findByRole('button', { name: 'Run Cleaner on the selected layer' });
    expect((button as HTMLButtonElement).disabled).toBe(true);
    expect(screen.getByText('Open a picture first.')).toBeTruthy();
  });
});
