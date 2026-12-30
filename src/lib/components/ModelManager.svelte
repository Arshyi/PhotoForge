<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { errorMessage, formatBytes } from '../utils/format';
  import {
    CAPABILITY_LABELS,
    SELECTION_PRESETS,
    importDefaults,
    importModel,
    importRequest,
    runRefusal,
    type ModelImportRequest
  } from '../inference';
  import type { InferenceModel, InferenceStatus } from '../types/editor';

  /** Runs a model on the selected layer. Absent where there is no editor to run it in. */
  export let onrun: ((model: InferenceModel) => void) | undefined = undefined;
  /** Why no model can be run right now, such as no layer being selected; empty when one can. */
  export let runBlocked = '';
  /** Told whenever the installed models are read or changed here. */
  export let onstatus: ((status: InferenceStatus) => void) | undefined = undefined;

  let status: InferenceStatus | null = null;
  let error = '';
  let busy = false;
  let form: ModelImportRequest | null = null;
  // Asked only of a selection model.
  let presetId = SELECTION_PRESETS[0].id;
  let inputSize = SELECTION_PRESETS[0].inputSize;

  function choosePreset(id: string) {
    presetId = id;
    inputSize = preset(id).inputSize;
  }

  const preset = (id: string) => SELECTION_PRESETS.find((item) => item.id === id) ?? SELECTION_PRESETS[0];

  function show(next: InferenceStatus) {
    status = next;
    onstatus?.(next);
  }

  onMount(() => void refresh());

  async function refresh() {
    error = '';
    try {
      show(await invoke<InferenceStatus>('inference_status'));
    } catch (reason) {
      error = errorMessage(reason);
    }
  }

  async function remove(id: string) {
    if (busy) return;
    busy = true;
    error = '';
    try {
      show(await invoke<InferenceStatus>('remove_inference_model', { id }));
    } catch (reason) {
      error = errorMessage(reason);
    } finally {
      busy = false;
    }
  }

  async function chooseFile() {
    if (busy) return;
    error = '';
    try {
      const path = await open({ multiple: false, filters: [{ name: 'ONNX model', extensions: ['onnx'] }] });
      if (typeof path !== 'string') return;
      choosePreset(SELECTION_PRESETS[0].id);
      form = importDefaults(path);
    } catch (reason) {
      error = errorMessage(reason);
    }
  }

  async function add() {
    if (busy || !form) return;
    busy = true;
    error = '';
    try {
      await importModel(importRequest(form, preset(presetId), inputSize));
      form = null;
      await refresh();
    } catch (reason) {
      error = errorMessage(reason);
    } finally {
      busy = false;
    }
  }
</script>

<section class="model-manager" aria-label="Local inference models">
  <h3>Local inference models</h3>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}

  {#if status}
    <dl class="summary">
      <dt>Runtime</dt>
      <dd>{status.runtime}</dd>
      <dt>Model folder</dt>
      <dd class="path">{status.modelDirectory}</dd>
    </dl>

    <p class="note">
      PhotoForge never downloads models. Nothing here runs unless you install a model yourself,
      and the editor is complete without one.
    </p>

    {#if status.classicalOnly}
      <p class="note classical" data-testid="classical-only">
        No local model is in use. Every restoration tool in PhotoForge is deterministic and
        runs without one.
      </p>
    {/if}

    <h4>Installed</h4>
    {#if status.installed.length === 0}
      <p class="empty">No models installed.</p>
    {:else}
      <ul class="installed">
        {#each status.installed as model (model.id)}
          <li>
            <div class="identity">
              <strong>{model.name}</strong>
              <span class="meta">{CAPABILITY_LABELS[model.capability] ?? model.capability}</span>
              <span class="meta">v{model.version}</span>
              {#if model.scale > 1}<span class="meta">{model.scale}x</span>{/if}
            </div>
            <div class="meta-row">
              <span>{formatBytes(model.fileBytes)}</span>
              <span>
                {model.capability === 'segmentation'
                  ? `Input ${model.tileSize} × ${model.tileSize} px`
                  : `Tile ${model.tileSize} px, overlap ${model.tileOverlap} px`}
              </span>
              <span>Licence: {model.license || 'not stated'}</span>
              <span>Source: {model.source || 'not stated'}</span>
            </div>
            <code class="hash" title="SHA-256 of the installed file">{model.sha256}</code>
            <div class="actions">
              {#if onrun && status.runtimeCompiled}
                {#if runRefusal(model)}
                  <span class="reason">{runRefusal(model)}</span>
                {:else}
                  <button type="button" disabled={busy || !!runBlocked} on:click={() => onrun?.(model)}>
                    {model.scale > 1
                      ? `Upscale the selected layer ${model.scale}x into a new document`
                      : `Run ${model.name} on the selected layer`}
                  </button>
                  {#if runBlocked}<span class="reason">{runBlocked}</span>{/if}
                {/if}
              {/if}
              <button type="button" disabled={busy} on:click={() => remove(model.id)}>
                Remove {model.name}
              </button>
            </div>
          </li>
        {/each}
      </ul>
    {/if}

    {#if form}
      <form class="add" aria-label="Add a model" on:submit|preventDefault={add}>
        <p class="path">{form.path}</p>
        <p class="note">
          The file does not say what it expects. Take these from wherever you got the model; a wrong
          value gives a refused run or a wrong-looking picture, and never changes your image file.
        </p>
        <label>Name <input bind:value={form.name} required maxlength="200" /></label>
        <label>Id <input bind:value={form.id} required maxlength="64" pattern="[A-Za-z0-9._\-]+" /></label>
        <label>
          What it does
          <select bind:value={form.capability}>
            {#each Object.entries(CAPABILITY_LABELS).filter(([key]) => key !== 'inpainting') as [key, label]}
              <option value={key}>{label}</option>
            {/each}
          </select>
        </label>
        {#if form.capability === 'superResolution'}
          <label>Scale factor <input type="number" bind:value={form.scale} min="1" max="8" required /></label>
        {/if}
        {#if form.capability === 'segmentation'}
          <label>
            Model family
            <select value={presetId} on:change={(event) => choosePreset(event.currentTarget.value)}>
              {#each SELECTION_PRESETS as item (item.id)}
                <option value={item.id}>{item.label}</option>
              {/each}
            </select>
          </label>
          <label>Input size (pixels) <input type="number" bind:value={inputSize} min="32" max="2048" required /></label>
          <p class="note">
            The size the model was made for. A larger one does not give a finer selection; it usually
            gives a worse one.
          </p>
        {:else}
          <label>Tile size (pixels) <input type="number" bind:value={form.tileSize} min="32" max="2048" required /></label>
          <label>Tile overlap (pixels) <input type="number" bind:value={form.tileOverlap} min="0" max="1023" required /></label>
        {/if}
        <label>
          Colour the model expects
          <select bind:value={form.colorSpace}>
            <option value="encodedSrgb">Ordinary sRGB (most models)</option>
            <option value="linearSrgb">Linear light</option>
          </select>
        </label>
        {#if form.capability !== 'segmentation'}
          <label>
            Value range
            <select bind:value={form.normalization}>
              <option value="unitRange">0 to 1 (most models)</option>
              <option value="signedUnitRange">-1 to 1</option>
            </select>
          </label>
        {/if}
        <label>Version <input bind:value={form.version} required maxlength="200" /></label>
        <label>Licence <input bind:value={form.license} maxlength="200" placeholder="not stated" /></label>
        <label>Where it came from <input bind:value={form.source} maxlength="200" placeholder="not stated" /></label>
        <div class="actions">
          <button type="submit" disabled={busy}>{busy ? 'Adding…' : 'Add model'}</button>
          <button type="button" disabled={busy} on:click={() => (form = null)}>Cancel</button>
        </div>
      </form>
    {:else}
      <div class="actions">
        <button type="button" disabled={busy} on:click={chooseFile}>Add a model…</button>
      </div>
    {/if}

    <h4>Capabilities</h4>
    <ul class="capabilities">
      {#each status.capabilities as capability (capability.capability)}
        <li class:available={capability.available}>
          <span class="name">{CAPABILITY_LABELS[capability.capability] ?? capability.capability}</span>
          <span class="state">{capability.available ? 'Available' : 'Unavailable'}</span>
          {#if !capability.available}
            <span class="reason">{capability.reason}</span>
          {/if}
        </li>
      {/each}
    </ul>
  {:else if !error}
    <p class="empty">Reading the model store…</p>
  {/if}
</section>

<style>
  .model-manager {
    display: grid;
    gap: 0.6rem;
    padding: 16px 21px;
  }
  input,
  select {
    min-width: 0;
    padding: 6px 8px;
    border: 1px solid var(--line-strong);
    border-radius: 7px;
    color: var(--ink);
    background: var(--surface-soft);
    font: inherit;
  }
  button {
    padding: 6px 10px;
    border: 1px solid var(--line-strong);
    border-radius: 7px;
    color: var(--ink-soft);
    background: var(--surface-raised);
    font-size: 0.7rem;
    font-weight: 700;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  input:focus-visible,
  select:focus-visible,
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  h3,
  h4 {
    margin: 0;
  }
  .summary {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0.2rem 0.8rem;
    margin: 0;
  }
  .summary dt {
    opacity: 0.75;
  }
  .summary dd {
    margin: 0;
  }
  .path {
    word-break: break-all;
    font-family: ui-monospace, monospace;
    font-size: 0.8rem;
  }
  .note {
    margin: 0;
    font-size: 0.82rem;
    opacity: 0.8;
  }
  .classical {
    opacity: 1;
  }
  .empty {
    margin: 0;
    opacity: 0.7;
  }
  .installed,
  .capabilities {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.5rem;
  }
  .installed li,
  .add {
    display: grid;
    gap: 0.25rem;
    padding: 0.5rem;
    border: 1px solid var(--line);
    border-radius: 0.35rem;
  }
  .add label {
    display: grid;
    grid-template-columns: 11rem minmax(0, 1fr);
    gap: 0.5rem;
    align-items: center;
    font-size: 0.85rem;
  }
  .add p {
    margin: 0;
  }
  .actions {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    flex-wrap: wrap;
  }
  .identity {
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
    flex-wrap: wrap;
  }
  .meta,
  .meta-row {
    font-size: 0.8rem;
    opacity: 0.78;
  }
  .meta-row {
    display: flex;
    gap: 0.8rem;
    flex-wrap: wrap;
  }
  .hash {
    font-size: 0.7rem;
    word-break: break-all;
    opacity: 0.65;
  }
  .capabilities li {
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
    flex-wrap: wrap;
    font-size: 0.85rem;
  }
  .capabilities .name {
    min-width: 9rem;
  }
  .capabilities .state {
    opacity: 0.7;
  }
  .capabilities li.available .state {
    opacity: 1;
    font-weight: 600;
  }
  .reason {
    flex: 1 1 12rem;
    font-size: 0.8rem;
    opacity: 0.7;
  }
  .error {
    margin: 0;
    color: var(--error, #ff8080);
  }
</style>
