/**
 * Select subject from the app window: when it is offered, what is sent, that the answer becomes one
 * undoable selection, and that an answer to a picture that has since changed is not applied.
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
const sent = (index = 0) => calls('select_subject')[index][1] as Record<string, any>;

const selectionModel = (id: string, name: string, change: Record<string, unknown> = {}) => ({
  id, name, version: '1', architecture: 'test', capability: 'segmentation', format: 'onnx',
  colorSpace: 'encodedSrgb', normalization: 'unitRange', preprocessing: 'imageNet', inputChannels: 3,
  outputChannels: 1, scale: 1, tileSize: 320, tileOverlap: 0, fileBytes: 4096, sha256: 'a'.repeat(64),
  license: '', source: '', ...change
});

/** What the model store reports; a test changes it before or after the window opens. */
let store: { runtimeCompiled: boolean; installed: ReturnType<typeof selectionModel>[] };
/** What the selection command does; a test replaces it to fail or to wait. */
let answer: (args: Record<string, any>) => Promise<unknown>;

const found = (args: Record<string, any>, coverage = 0.5) => ({
  mask: { version: 1, width: 16, height: 12, encoding: 'base64_u8', data: '_w', checksum: `fnv1a64:${String(args.requestId).padStart(16, '0')}` },
  diagnostics: { width: 16, height: 12, selectedPixels: 96, fullySelectedPixels: 96, averageCoverage: coverage, bounds: [0, 0, 8, 12], memoryBytes: 192 },
  documentId: args.documentId,
  requestId: args.requestId,
  processingTimeMs: 5,
  isCurrent: true
});

function project() {
  const layer = createPixelLayer('Image', 'px1', 16, 12);
  return {
    documentId: 9100,
    isCurrent: true,
    metadata: {
      filename: 'shot.exr', width: 16, height: 12, format: 'OpenEXR', fileSize: 1024, colorSpace: 'Linear sRGB',
      bitDepth: 32, hasAlpha: true, createdAt: null, modifiedAt: null, cameraModel: null, exifAvailable: false
    },
    originalPreviewDataUrl: previewUrl,
    previewDataUrl: previewUrl,
    document: createDocument(16, 12, [layer], 'linear_srgb_f32'),
    operations: [],
    canvasWidth: 16,
    canvasHeight: 12,
    applicationVersion: '0.16.0',
    createdAt: '2026-12-30T00:00:00.000Z',
    modifiedAt: '2026-12-30T00:00:00.000Z',
    processingTimeMs: 3,
    pluginRequirements: []
  };
}

beforeEach(() => {
  localStorage.clear();
  store = { runtimeCompiled: true, installed: [selectionModel('select', 'Cutter')] };
  answer = async (args) => found(args);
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
          project: project(),
          report: { format: 'OpenEXR', width: 16, height: 12, bitDepth: 32, colorMode: 'RGB', layersImported: 1, groupsImported: 0, entries: [] }
        };
      case 'inference_status':
        return { ...store, runtime: 'tract (pure Rust, CPU)', modelDirectory: 'C:\\models', capabilities: [], classicalOnly: false };
      case 'select_subject': return answer(args);
      case 'get_mask_progress': return null;
      case 'cancel_mask_operation': return true;
      case 'apply_transaction': {
        const request = args.request as TransactionRequest;
        const document = structuredClone(request.document) as LayerDocument;
        for (const step of request.steps) {
          if (step.op !== 'core.layer.set_opacity') continue;
          document.layers[0].opacity = (step.params as { opacity: number }).opacity;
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
      // The rest of the Diagnostics page is not under test.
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

const button = () => screen.getByRole('button', { name: 'Select subject' }) as HTMLButtonElement;
const undo = () => screen.getByRole('button', { name: 'Undo selection' }) as HTMLButtonElement;
const nothingSelected = () => screen.queryByText(/No active selection/) !== null;
const ready = () => waitFor(() => expect(button().disabled).toBe(false));

describe('Select subject', () => {
  it('makes the model’s answer the selection, as one undo step', async () => {
    await openDocument();
    await ready();
    expect(button().title).toBe('Select the subject with Cutter');
    expect(screen.queryByLabelText('Selection model')).toBeNull();
    await fireEvent.click(button());

    expect(await screen.findByText('50.0%')).toBeTruthy();
    expect(sent()).toMatchObject({ modelId: 'select', mode: 'replace', base: null, operations: [], documentId: 9100 });
    // The picture as shown, whatever the tools' sampling setting is.
    expect(sent().layerDocument.layers).toHaveLength(1);
    expect(sent().requestId).toBeGreaterThan(0);

    await fireEvent.click(undo());
    await waitFor(() => expect(nothingSelected()).toBe(true));
    await fireEvent.click(screen.getByRole('button', { name: 'Redo selection' }));
    expect(await screen.findByText('50.0%')).toBeTruthy();
    expect(calls('select_subject')).toHaveLength(1);
  });

  it('combines with the selection already there by the chosen mode', async () => {
    await openDocument();
    await ready();
    await fireEvent.click(button());
    await screen.findByText('50.0%');
    await fireEvent.click(screen.getByRole('button', { name: 'Add' }));
    await ready();
    await fireEvent.click(button());
    await waitFor(() => expect(calls('select_subject')).toHaveLength(2));
    expect(sent(1).mode).toBe('add');
    expect(sent(1).base.checksum).toBe(`fnv1a64:${String(sent(0).requestId).padStart(16, '0')}`);
  });

  it('keeps what was selected and says why when the model finds nothing', async () => {
    answer = async () => {
      throw { code: 'invalid_operation', message: 'the model found no subject, so the selection is unchanged' };
    };
    await openDocument();
    await ready();
    await fireEvent.click(button());
    expect(await screen.findByText(/found no subject/)).toBeTruthy();
    expect(nothingSelected()).toBe(true);
    expect(undo().disabled).toBe(true);
    await ready();
  });

  it('refuses layer edits while the model looks, so the mask is of what is there', async () => {
    let finish: () => void = () => undefined;
    answer = (args) => new Promise((resolve) => (finish = () => resolve(found(args))));
    await openDocument();
    await ready();
    await fireEvent.click(button());
    await waitFor(() => expect(calls('select_subject')).toHaveLength(1));
    await fireEvent.click(screen.getByRole('button', { name: 'Hide Image' }));
    expect(await screen.findByText(/Wait for the current selection/)).toBeTruthy();
    expect(calls('apply_transaction')).toHaveLength(0);

    finish();
    expect(await screen.findByText('50.0%')).toBeTruthy();
  });

  it('makes a slider change that is still settling before the model looks', async () => {
    await openDocument();
    await ready();
    const opacity = document.querySelector('#layer-opacity-range') as HTMLInputElement;
    await fireEvent.input(opacity, { target: { value: '40' } });
    expect(calls('apply_transaction')).toHaveLength(0);
    await fireEvent.click(button());

    await waitFor(() => expect(calls('select_subject')).toHaveLength(1));
    expect(sent().layerDocument.layers[0].opacity).toBe(0.4);
    expect(calls('apply_transaction')).toHaveLength(1);
    expect(await screen.findByText('50.0%')).toBeTruthy();
  });

  it('can be cancelled from the panel, and an answer that still arrives is dropped', async () => {
    let finish: () => void = () => undefined;
    answer = (args) => new Promise((resolve) => (finish = () => resolve(found(args))));
    await openDocument();
    await ready();
    await fireEvent.click(button());
    await fireEvent.click(await screen.findByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(calls('cancel_mask_operation')).toHaveLength(1));
    finish();
    await ready();
    expect(nothingSelected()).toBe(true);
    expect(undo().disabled).toBe(true);
  });

  it('lets the person choose between two models', async () => {
    store.installed = [selectionModel('a-first', 'First'), selectionModel('b-second', 'Second')];
    await openDocument();
    await ready();
    await fireEvent.change(screen.getByLabelText('Selection model'), { target: { value: 'b-second' } });
    await fireEvent.click(button());
    await waitFor(() => expect(calls('select_subject')).toHaveLength(1));
    expect(sent().modelId).toBe('b-second');
  });

  it.each([
    ['no model is installed', () => (store.installed = []), /Add a selection model in Settings/],
    [
      'the installed one does not say how to prepare the picture',
      () => (store.installed = [selectionModel('old', 'Old', { preprocessing: null })]),
      /Remove it and add it again/
    ],
    ['the build has no runtime', () => (store.runtimeCompiled = false), /needs the inference runtime/]
  ])('is not offered when %s, and says so', async (_when, change, said) => {
    change();
    await openDocument();
    expect(await screen.findByText(said)).toBeTruthy();
    expect(button().disabled).toBe(true);
  });

  it('is offered as soon as a model is added in Settings', async () => {
    const later = store.installed;
    store.installed = [];
    await openDocument();
    expect(await screen.findByText(/Add a selection model/)).toBeTruthy();

    store.installed = later;
    await fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Diagnostics' }));
    await screen.findByRole('button', { name: 'Remove Cutter' });
    await fireEvent.click(screen.getByRole('button', { name: 'Close settings' }));
    await ready();
    expect(screen.queryByText(/Add a selection model/)).toBeNull();
  });
});
