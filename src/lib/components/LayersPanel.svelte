<script lang="ts">
  import MaskThumbnail from './MaskThumbnail.svelte';
  import {
    activeLayer,
    childrenOf,
    clippedRunOf,
    countLayers,
    displayRows,
    isPassThrough,
    isSemanticLayer
  } from '../layers/tree';
  import {
    blendModes,
    layerKindIcons,
    layerKindLabels,
    type AdjustmentTarget,
    type BlendMode,
    type EditTarget,
    type Layer,
    type LayerDocument,
    type LayerPanelAction,
    type LayerRow,
    type SmartLinkStatus
  } from '../layers/types';

  export let document: LayerDocument;
  export let thumbnails: Record<string, string> = {};
  export let editTarget: EditTarget = 'layer';
  export let adjustmentTarget: AdjustmentTarget = 'document';
  export let disabled = false;
  export let busy = false;
  export let hasSelection = false;
  /** Layers selected alongside the active one, for acting on several at once. */
  export let selectedIds: string[] = [];
  /** Only explicit link checks populate this; opening a project never probes its paths. */
  export let smartLinkStatuses: SmartLinkStatus[] = [];
  /** Layers whose plugin cannot be used, by layer id, with what to tell the person. */
  export let missingPlugins: Record<string, string> = {};

  export let onselect: (id: string, additive: boolean) => void;
  export let ontoggle: (id: string, field: 'visible' | 'locked' | 'collapsed') => void;
  export let onrename: (id: string, name: string) => void;
  /** Called on every step of the slider, so the change can be drawn as it is dragged. */
  export let onopacity: (id: string, value: number) => void;
  /** Called when the slider is released, so the change can be made for good. */
  export let onopacityend: ((id: string) => void) | undefined = undefined;
  export let onblend: (id: string, mode: BlendMode) => void;
  export let onreorder: (id: string, parentId: string | null, index: number) => void;
  export let oncreate: (kind: 'pixel' | 'group' | 'adjustment' | 'import') => void;
  export let onaction: (action: LayerPanelAction, id?: string) => void;
  export let ontargetchange: (target: EditTarget) => void;
  export let onadjustmenttargetchange: (target: AdjustmentTarget) => void;

  /** Pointer travel, in CSS pixels, before a press on a row is a drag rather than a click. */
  const dragThreshold = 4;
  /** A drag this close to the top or bottom of the list scrolls it, this far per movement. */
  const scrollEdge = 24;
  const scrollStep = 8;

  let renamingId: string | null = null;
  let renameValue = '';
  let listElement: HTMLUListElement;
  /** A press on a row that may yet become a drag. */
  let press: { id: string; pointerId: number; x: number; y: number; cancelled: boolean } | null = null;
  /** Set for the one click a browser raises after the release that ended a drag. */
  let swallowClick = false;
  let draggingId: string | null = null;
  let dropHint: { id: string; position: 'above' | 'below' | 'inside' } | null = null;

  $: rows = displayRows(document);
  $: selected = activeLayer(document);
  $: selectedIsGroup = selected?.content.type === 'group';
  $: selectedIsPassThrough = Boolean(selected && isPassThrough(selected));
  $: selectedIsAdjustment = selected?.content.type === 'adjustment';
  $: selectedIsSemantic = Boolean(selected && isSemanticLayer(selected));
  $: selectedHasMask = Boolean(selected?.mask);
  /** The bottom layer of a stack has nothing beneath it to be clipped to. */
  $: selectedRow = rows.find((row) => row.layer.id === selected?.id) ?? null;
  $: selectedCanClip = Boolean(selectedRow && selectedRow.index > 0);
  $: selectedIsClipped = Boolean(selected?.clipped && selectedCanClip);
  $: totalLayers = countLayers(document);
  $: locked = Boolean(selected?.locked);
  $: multiSelection = selectedIds.length > 1;
  $: if (disabled) cancelDrag();

  function isSelected(id: string): boolean {
    return document.activeLayerId === id || selectedIds.includes(id);
  }

  function beginRename(layer: Layer) {
    if (disabled) return;
    renamingId = layer.id;
    renameValue = layer.name;
  }

  /**
   * Focuses the rename field as soon as it appears and selects its text.
   *
   * Without this the field renders unfocused, so typing straight after pressing
   * Rename goes nowhere and Enter and Escape never reach its key handler.
   */
  function autoFocus(node: HTMLInputElement) {
    node.focus();
    // Selecting on the next frame, once the click that opened the field has
    // finished, so the existing name is replaced by what the user types rather
    // than appended to.
    const select = () => node.select();
    if (typeof requestAnimationFrame === 'function') requestAnimationFrame(select);
    else select();
  }

  function commitRename() {
    if (renamingId && renameValue.trim()) onrename(renamingId, renameValue.trim());
    renamingId = null;
  }

  function renameKeys(event: KeyboardEvent) {
    if (event.key === 'Enter') {
      event.preventDefault();
      commitRename();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      renamingId = null;
    }
  }

  function opacityPercent(layer: Layer | null): number {
    return Math.round((layer?.opacity ?? 1) * 100);
  }

  /*
   * Rows are reordered with pointer events, not HTML5 drag and drop. The window takes
   * files dropped onto it through the host's native handler, and on Windows that handler
   * keeps HTML5 drag events from ever reaching the page.
   */
  function handlePointerDown(event: PointerEvent, row: LayerRow) {
    swallowClick = false;
    // A finger on the list scrolls it; the Move up / down buttons reorder by touch.
    if (event.button !== 0 || event.pointerType === 'touch' || disabled || row.layer.locked) return;
    if ((event.target as Element).closest('.twisty, .visibility, .lock, .rename-input')) return;
    press = { id: row.layer.id, pointerId: event.pointerId, x: event.clientX, y: event.clientY, cancelled: false };
  }

  /**
   * Chooses between dropping above, below, or inside a row from where the
   * pointer sits in it. The middle band of a group row means "into the group".
   */
  function dropPosition(clientY: number, target: Element, row: LayerRow): 'above' | 'below' | 'inside' {
    const bounds = target.getBoundingClientRect();
    const offset = bounds.height > 0 ? (clientY - bounds.top) / bounds.height : 0.5;
    if (row.layer.content.type === 'group' && offset > 0.3 && offset < 0.7) return 'inside';
    return offset < 0.5 ? 'above' : 'below';
  }

  /** The row of this list under a point, if there is one. */
  function rowAt(x: number, y: number): { element: Element; row: LayerRow } | null {
    // `document` is the layer document here, so the page's has to be named in full.
    const element = window.document.elementFromPoint(x, y)?.closest('[data-layer-id]');
    if (!element || !listElement.contains(element)) return null;
    const row = rows.find((entry) => entry.layer.id === element.getAttribute('data-layer-id'));
    return row ? { element, row } : null;
  }

  function handlePointerMove(event: PointerEvent) {
    if (!press || press.cancelled || event.pointerId !== press.pointerId) return;
    // The button was released somewhere this window never heard of it.
    if ((event.buttons & 1) === 0) {
      cancelDrag();
      return;
    }
    if (!draggingId) {
      if (Math.hypot(event.clientX - press.x, event.clientY - press.y) < dragThreshold) return;
      draggingId = press.id;
    }
    event.preventDefault();
    const bounds = listElement.getBoundingClientRect();
    if (event.clientY < bounds.top + scrollEdge) listElement.scrollTop -= scrollStep;
    else if (event.clientY > bounds.bottom - scrollEdge) listElement.scrollTop += scrollStep;
    const target = rowAt(event.clientX, event.clientY);
    dropHint =
      target && target.row.layer.id !== draggingId
        ? { id: target.row.layer.id, position: dropPosition(event.clientY, target.element, target.row) }
        : null;
  }

  function handlePointerUp(event: PointerEvent) {
    if (!press || event.pointerId !== press.pointerId) return;
    if (draggingId || press.cancelled) {
      // Releasing over the row the drag began on would otherwise also click it.
      swallowClick = true;
      setTimeout(() => (swallowClick = false), 0);
    }
    if (draggingId && !disabled) {
      const target = rowAt(event.clientX, event.clientY);
      if (target) applyDrop(draggingId, target.row, dropPosition(event.clientY, target.element, target.row));
    }
    cancelDrag();
  }

  function handleDragKey(event: KeyboardEvent) {
    if (event.key !== 'Escape' || !draggingId || !press) return;
    event.preventDefault();
    event.stopPropagation();
    press.cancelled = true;
    draggingId = null;
    dropHint = null;
  }

  function swallowDragClick(event: MouseEvent) {
    if (!swallowClick) return;
    swallowClick = false;
    event.preventDefault();
    event.stopPropagation();
  }

  function cancelDrag() {
    press = null;
    draggingId = null;
    dropHint = null;
  }

  /**
   * Translates a display-order drop onto a stack-order insertion. The panel
   * lists the top layer first, so dropping "above" a row means a higher index
   * in the underlying bottom-first stack.
   */
  function applyDrop(id: string, row: LayerRow, position: 'above' | 'below' | 'inside') {
    if (id === row.layer.id) return;
    if (position === 'inside' && row.layer.content.type === 'group') {
      onreorder(id, row.layer.id, withoutDragged(id, row.layer.id, childrenOf(row.layer).length));
      return;
    }
    const parentId = row.parentId;
    const gap = position === 'above' ? row.index + 1 : row.index;
    onreorder(id, parentId, withoutDragged(id, parentId, gap));
  }

  /**
   * A move's index counts the siblings that are left once the layer — and any layers
   * clipped to it, which travel with it — have been taken out. A drop is described
   * against the stack as it stands, so the ones that sit below the drop position are
   * taken off it; without that, dropping a layer onto a row above it lands one place
   * too high.
   */
  function withoutDragged(id: string, parentId: string | null, gap: number): number {
    const dragged = rows.find((entry) => entry.layer.id === id);
    if (!dragged || dragged.parentId !== parentId) return gap;
    const leaving = 1 + clippedRunOf(document, id).length;
    return gap - Math.min(Math.max(gap - dragged.index, 0), leaving);
  }

  function moveBy(id: string, delta: number) {
    const path = rows.find((row) => row.layer.id === id);
    if (!path) return;
    onreorder(id, path.parentId, Math.max(0, path.index + delta));
  }

  function canMove(row: LayerRow, delta: number): boolean {
    const siblings = row.parentId
      ? childrenOf(rows.find((entry) => entry.layer.id === row.parentId)?.layer as Layer)
      : document.layers;
    const next = row.index + delta;
    return next >= 0 && next < siblings.length;
  }
</script>

<svelte:window
  on:pointermove={handlePointerMove}
  on:pointerup={handlePointerUp}
  on:pointercancel={cancelDrag}
  on:blur={cancelDrag}
  on:keydown|capture={handleDragKey}
  on:click|capture={swallowDragClick}
/>

<section class="tool-section layers-panel" aria-labelledby="layers-heading">
  <div class="layers-heading">
    <div>
      <h2 id="layers-heading"><span aria-hidden="true">▤</span> Layers</h2>
      <small>
        {totalLayers} {totalLayers === 1 ? 'layer' : 'layers'}{multiSelection
          ? ` · ${selectedIds.length} selected`
          : ''}
      </small>
    </div>
    <div class="create-actions">
      <button
        type="button"
        title="New pixel layer (Ctrl+Shift+N)"
        aria-label="New pixel layer"
        {disabled}
        on:click={() => oncreate('pixel')}>＋</button
      >
      <button
        type="button"
        title="New group (Ctrl+G groups the selection)"
        aria-label="New group"
        {disabled}
        on:click={() => oncreate('group')}>▤</button
      >
      <button
        type="button"
        title="New adjustment layer"
        aria-label="New adjustment layer"
        {disabled}
        on:click={() => oncreate('adjustment')}>◐</button
      >
      <button
        type="button"
        title="Place an image as a new layer"
        aria-label="Place image as layer"
        {disabled}
        on:click={() => oncreate('import')}>⇪</button
      >
    </div>
  </div>

  <div class="target-row" role="group" aria-label="Active editing target">
    <span>Editing</span>
    <div class="segmented">
      <button
        type="button"
        class:active={editTarget === 'layer'}
        aria-pressed={editTarget === 'layer'}
        disabled={disabled || selectedIsAdjustment || selectedIsSemantic}
        title="Brush and shape tools make a selection. Painting a layer's pixels is not available yet."
        on:click={() => ontargetchange('layer')}>Layer</button
      >
      <button
        type="button"
        class:active={editTarget === 'mask'}
        aria-pressed={editTarget === 'mask'}
        disabled={disabled || !selectedHasMask}
        title="Tools paint into the selected layer's mask"
        on:click={() => ontargetchange('mask')}>Mask</button
      >
      <button
        type="button"
        class:active={editTarget === 'selection'}
        aria-pressed={editTarget === 'selection'}
        {disabled}
        title="Tools change the document selection"
        on:click={() => ontargetchange('selection')}>Selection</button
      >
    </div>
  </div>
  <p class="target-note" data-target={editTarget}>
    {#if editTarget === 'mask'}
      Painting changes the mask on <strong>{selected?.name ?? 'this layer'}</strong>, not its pixels.
    {:else if editTarget === 'layer' && selectedIsSemantic}
      This layer keeps editable content. Edit its contents to change it, or rasterize it to turn it into pixels.
    {:else if editTarget === 'layer'}
      Brush and shape tools make a selection. Painting the pixels of
      <strong>{selected?.name ?? 'the selected layer'}</strong> is not available yet.
    {:else}
      Painting changes the document selection, not any layer.
    {/if}
  </p>

  <div class="adjustment-target" role="group" aria-label="Where adjustments are applied">
    <label for="adjustment-target-select">Adjustments go to</label>
    <select
      id="adjustment-target-select"
      value={adjustmentTarget}
      {disabled}
      on:change={(event) =>
        onadjustmenttargetchange(
          (event.currentTarget as HTMLSelectElement).value as AdjustmentTarget
        )}
    >
      <option value="document">The whole document (as before)</option>
      <option value="layer" disabled={selectedIsSemantic}>The selected layer, applied directly</option>
      <option value="adjustmentLayer">A new adjustment layer</option>
    </select>
  </div>

  {#if selected}
    <div class="layer-properties" class:disabled={disabled || locked}>
      {#if selectedIsGroup}
        <div class="property-row checkbox">
          <label for="layer-passthrough">Pass through</label>
          <input
            id="layer-passthrough"
            type="checkbox"
            checked={selectedIsPassThrough}
            disabled={disabled || locked}
            on:change={() => onaction('toggle_pass_through', selected?.id)}
          />
          <small>
            {selectedIsPassThrough
              ? 'Adjustments inside this group also affect the layers below it.'
              : 'This group is isolated: its adjustments stay inside it.'}
          </small>
        </div>
      {/if}
      <div class="property-row checkbox">
        <label for="layer-clipped">Clip to layer below</label>
        <input
          id="layer-clipped"
          type="checkbox"
          checked={selectedIsClipped}
          disabled={disabled || locked || !selectedCanClip}
          on:change={() => onaction('toggle_clipped', selected?.id)}
        />
        <small>
          {#if !selectedCanClip}
            There is no layer beneath this one to clip it to.
          {:else if selectedIsClipped}
            Shows only where the layer beneath it does, and takes that layer's blend mode and opacity as one.
          {:else}
            Off: this layer paints wherever it has pixels.
          {/if}
        </small>
      </div>
      <div class="property-row">
        <label for="layer-blend-select">Blend</label>
        <select
          id="layer-blend-select"
          value={selected.blendMode}
          disabled={disabled || locked || selectedIsPassThrough}
          title={selectedIsPassThrough
            ? 'A pass-through group always uses Normal; switch it to isolated to choose a blend mode.'
            : undefined}
          on:change={(event) =>
            onblend(
              selected?.id ?? '',
              (event.currentTarget as HTMLSelectElement).value as BlendMode
            )}
        >
          {#each blendModes as mode}
            <option value={mode.id}>{mode.label}</option>
          {/each}
        </select>
      </div>
      <div class="property-row range">
        <label for="layer-opacity-range">Opacity</label>
        <input
          id="layer-opacity-range"
          type="range"
          min="0"
          max="100"
          step="1"
          value={opacityPercent(selected)}
          disabled={disabled || locked}
          on:input={(event) =>
            onopacity(selected?.id ?? '', Number((event.currentTarget as HTMLInputElement).value) / 100)}
          on:change={() => onopacityend?.(selected?.id ?? '')}
        />
        <output>{opacityPercent(selected)}%</output>
      </div>
    </div>
  {/if}

  <ul
    class="layer-list"
    class:reordering={draggingId !== null}
    role="tree"
    aria-label="Layer stack"
    bind:this={listElement}
  >
    {#each rows as row (row.layer.id)}
      <li
        role="treeitem"
        aria-selected={isSelected(row.layer.id)}
        aria-expanded={row.layer.content.type === 'group' ? !row.layer.collapsed : undefined}
        aria-level={row.depth + 1}
        class:selected={isSelected(row.layer.id)}
        class:active={document.activeLayerId === row.layer.id}
        class:dimmed={!row.layer.visible || row.hiddenByAncestor}
        class:locked={row.layer.locked}
        class:clipped={Boolean(row.layer.clipped) && row.index > 0}
        class:dragging={draggingId === row.layer.id}
        class:drop-above={dropHint?.id === row.layer.id && dropHint.position === 'above'}
        class:drop-below={dropHint?.id === row.layer.id && dropHint.position === 'below'}
        class:drop-inside={dropHint?.id === row.layer.id && dropHint.position === 'inside'}
        style={`--layer-depth: ${row.depth}`}
        data-layer-id={row.layer.id}
        data-testid={`layer-row-${row.layer.id}`}
        on:pointerdown={(event) => handlePointerDown(event, row)}
      >
        <div class="row-main">
          {#if row.layer.content.type === 'group'}
            <button
              type="button"
              class="twisty"
              aria-label={row.layer.collapsed ? `Expand ${row.layer.name}` : `Collapse ${row.layer.name}`}
              {disabled}
              on:click|stopPropagation={() => ontoggle(row.layer.id, 'collapsed')}
              >{row.layer.collapsed ? '▸' : '▾'}</button
            >
          {:else}
            <span class="twisty-spacer" aria-hidden="true"></span>
          {/if}

          <button
            type="button"
            class="visibility"
            aria-label={`${row.layer.visible ? 'Hide' : 'Show'} ${row.layer.name}`}
            aria-pressed={row.layer.visible}
            {disabled}
            on:click|stopPropagation={() => ontoggle(row.layer.id, 'visible')}
            >{row.layer.visible ? '◉' : '◌'}</button
          >

          <button
            type="button"
            class="select-layer"
            aria-label={`Select ${row.layer.name}`}
            {disabled}
            on:click={(event) => onselect(row.layer.id, event.ctrlKey || event.metaKey || event.shiftKey)}
            on:dblclick={() =>
              row.layer.content.type === 'adjustment'
                ? onaction('edit_adjustment', row.layer.id)
                : row.layer.content.type === 'text'
                  ? onaction('edit_text', row.layer.id)
                  : row.layer.content.type === 'smart_object'
                    ? onaction('edit_smart', row.layer.id)
                    : beginRename(row.layer)}
          >
            <span class="thumbnail" data-kind={row.layer.content.type}>
              {#if thumbnails[row.layer.id]}
                <img src={thumbnails[row.layer.id]} alt="" draggable="false" />
              {:else}
                <em aria-hidden="true">{layerKindIcons[row.layer.content.type]}</em>
              {/if}
            </span>
            <span class="row-text">
              {#if renamingId === row.layer.id}
                <input
                  class="rename-input"
                  use:autoFocus
                  aria-label={`Rename ${row.layer.name}`}
                  bind:value={renameValue}
                  on:click|stopPropagation
                  on:blur={commitRename}
                  on:keydown={renameKeys}
                />
              {:else}
                <strong title={row.layer.name}>{row.layer.name}</strong>
              {/if}
              <small>
                <i aria-hidden="true">{layerKindIcons[row.layer.content.type]}</i>
                {layerKindLabels[row.layer.content.type]}
                {#if row.layer.content.type === 'smart_object' && document.smartSources?.[row.layer.content.sourceId]?.link}
                  {@const status = smartLinkStatuses.find((entry) => row.layer.content.type === 'smart_object' && entry.sourceId === row.layer.content.sourceId)}
                  <span title={status?.detail ?? 'Stored content is used until you explicitly check or update the link.'}>
                    · Linked{status ? ` (${status.state})` : ' (not checked)'}
                  </span>
                {/if}
                {#if missingPlugins[row.layer.id]}
                  <span class="plugin-missing" title={missingPlugins[row.layer.id]}>· Plugin unavailable — left out of the preview</span>
                {/if}
                {#if row.layer.clipped && row.index > 0}
                  · Clipped
                {/if}
                {#if row.layer.blendMode !== 'normal'}
                  · {blendModes.find((mode) => mode.id === row.layer.blendMode)?.label}
                {/if}
                {#if row.layer.opacity < 1}
                  · {Math.round(row.layer.opacity * 100)}%
                {/if}
              </small>
            </span>
          </button>

          {#if row.layer.mask}
            <span
              class="mask-cell"
              class:disabled-mask={!row.layer.mask.enabled}
              title={`Layer mask${row.layer.mask.enabled ? '' : ' (disabled)'}${row.layer.mask.inverted ? ', inverted' : ''}`}
            >
              <MaskThumbnail
                mask={row.layer.mask.snapshot}
                label={`Mask on ${row.layer.name}`}
                targetWidth={26}
                targetHeight={26}
              />
            </span>
          {/if}

          <button
            type="button"
            class="lock"
            aria-label={`${row.layer.locked ? 'Unlock' : 'Lock'} ${row.layer.name}`}
            aria-pressed={row.layer.locked}
            {disabled}
            on:click|stopPropagation={() => ontoggle(row.layer.id, 'locked')}
            >{row.layer.locked ? '🔒' : '🔓'}</button
          >
        </div>

        {#if document.activeLayerId === row.layer.id}
          <div class="row-actions">
            <button
              type="button"
              aria-label="Move layer up"
              title="Move up"
              disabled={disabled || !canMove(row, 1)}
              on:click={() => moveBy(row.layer.id, 1)}>▲</button
            >
            <button
              type="button"
              aria-label="Move layer down"
              title="Move down"
              disabled={disabled || !canMove(row, -1)}
              on:click={() => moveBy(row.layer.id, -1)}>▼</button
            >
            <button
              type="button"
              aria-label="Rename layer"
              title="Rename"
              {disabled}
              on:click={() => beginRename(row.layer)}>✎</button
            >
            <button
              type="button"
              aria-label="Duplicate layer"
              title="Duplicate (Ctrl+J)"
              {disabled}
              on:click={() => onaction('duplicate', row.layer.id)}>⧉</button
            >
            <button
              type="button"
              aria-label="Delete layer"
              title="Delete"
              {disabled}
              on:click={() => onaction('delete', row.layer.id)}>🗑</button
            >
          </div>
        {/if}
      </li>
    {:else}
      <li class="empty-state">
        <p>No layers yet. Open an image or add a layer to begin.</p>
      </li>
    {/each}
  </ul>

  {#if selected}
    <div class="mask-actions" role="group" aria-label="Layer mask">
      <strong>Mask</strong>
      <div class="button-grid">
        {#if selectedHasMask}
          <button type="button" {disabled} on:click={() => onaction('mask_toggle', selected?.id)}>
            {selected.mask?.enabled ? 'Disable' : 'Enable'}
          </button>
          <button type="button" {disabled} on:click={() => onaction('mask_invert', selected?.id)}
            >Invert</button
          >
          <button
            type="button"
            title="Replace the mask with the current selection"
            disabled={disabled || !hasSelection}
            on:click={() => onaction('mask_from_selection', selected?.id)}>From selection</button
          >
          <button
            type="button"
            {disabled}
            title="Load the mask as the document selection"
            on:click={() => onaction('mask_load_selection', selected?.id)}>To selection</button
          >
          <button
            type="button"
            title="Bake the mask into the layer's pixels"
            disabled={disabled || selectedIsAdjustment || selectedIsSemantic}
            on:click={() => onaction('mask_apply', selected?.id)}>Apply</button
          >
          <button type="button" {disabled} on:click={() => onaction('mask_delete', selected?.id)}
            >Delete</button
          >
        {:else}
          <button type="button" {disabled} on:click={() => onaction('mask_white', selected?.id)}
            >Reveal all</button
          >
          <button type="button" {disabled} on:click={() => onaction('mask_black', selected?.id)}
            >Hide all</button
          >
          <button
            type="button"
            disabled={disabled || !hasSelection}
            title={hasSelection ? 'Create a mask from the current selection' : 'Make a selection first'}
            on:click={() => onaction('mask_from_selection', selected?.id)}>From selection</button
          >
        {/if}
      </div>
    </div>

    <div class="layer-actions" role="group" aria-label="Layer actions">
      <button
        type="button"
        disabled={disabled || (selectedIsGroup && !multiSelection)}
        title={multiSelection
          ? `Group the ${selectedIds.length} selected layers (Ctrl+G)`
          : 'Group the selected layer (Ctrl+G)'}
        on:click={() => onaction('group', selected?.id)}
        >{multiSelection ? `Group ${selectedIds.length}` : 'Group'}</button
      >
      <button
        type="button"
        disabled={disabled || !selectedIsGroup}
        title="Ungroup (Ctrl+Shift+G)"
        on:click={() => onaction('ungroup', selected?.id)}>Ungroup</button
      >
      <button
        type="button"
        disabled={disabled || busy}
        title="Merge this layer into the one below it"
        on:click={() => onaction('merge_down', selected?.id)}>Merge down</button
      >
      <button
        type="button"
        disabled={disabled || busy}
        title="Flatten every visible layer into one"
        on:click={() => onaction('flatten')}>Flatten</button
      >
      {#if selectedIsAdjustment}
        <button type="button" {disabled} on:click={() => onaction('edit_adjustment', selected?.id)}
          >Edit adjustment</button
        >
      {/if}
      {#if selected.content.type === 'text'}
        <button type="button" disabled={disabled || locked} on:click={() => onaction('edit_text', selected?.id)}>Edit text</button>
      {/if}
      {#if selected.content.type === 'smart_object'}
        <button type="button" disabled={disabled || busy || locked} on:click={() => onaction('edit_smart', selected?.id)}>Edit contents</button>
        <button type="button" disabled={disabled || busy || locked} on:click={() => onaction('duplicate_smart_independent', selected?.id)}>Independent copy</button>
      {:else}
        <button type="button" disabled={disabled || busy || locked} title="Keep the selected stack editable inside a shared source" on:click={() => onaction('convert_smart', selected?.id)}>Convert to smart object</button>
      {/if}
      <button
        type="button"
        disabled={disabled || selectedIsAdjustment}
        title="Return this layer to an untransformed position"
        on:click={() => onaction('reset_transform', selected?.id)}>Reset transform</button
      >
      <button
        type="button"
        disabled={disabled || busy || selectedIsAdjustment}
        title={selectedIsSemantic ? 'Explicitly replace editable content with rendered pixels (undoable)' : "Bake the transform into the layer's pixels"}
        on:click={() => onaction(selectedIsSemantic ? 'rasterize_semantic' : 'rasterize_transform', selected?.id)}>Rasterize</button
      >
    </div>
  {/if}
</section>

<style>
  .layers-panel { display: grid; gap: 9px; }
  .layers-heading { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .layers-heading > div:first-child { display: flex; align-items: baseline; gap: 7px; }
  .layers-heading h2 { margin: 0; }
  .layers-heading small { color: var(--ink-faint); font-size: .58rem; }
  .create-actions { display: flex; gap: 4px; }
  .create-actions button { min-width: 26px; padding: 5px 6px; }
  .target-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .target-row > span { color: var(--ink-soft); font-size: .6rem; font-weight: 700; }
  .segmented { display: flex; }
  .segmented button { min-width: 0; padding: 5px 9px; border-radius: 0; font-size: .6rem; }
  .segmented button:first-child { border-radius: 6px 0 0 6px; }
  .segmented button:last-child { border-radius: 0 6px 6px 0; }
  button.active { border-color: var(--accent); color: var(--accent); background: rgba(192,231,126,.1); }
  .target-note { margin: 0; padding: 6px 8px; border-left: 2px solid var(--line); color: var(--ink-faint); font-size: .58rem; line-height: 1.4; }
  .target-note[data-target='mask'] { border-left-color: #e2b96f; color: #e8ca94; background: rgba(226,185,111,.06); }
  .target-note strong { color: var(--ink); }
  .adjustment-target { display: grid; gap: 4px; }
  .adjustment-target label { color: var(--ink-soft); font-size: .6rem; font-weight: 700; }
  /* font: inherit alone gave a select the panel's 16px; the cards' controls are 0.6rem. */
  select, .rename-input { min-width: 0; padding: 6px; border: 1px solid var(--line); border-radius: 6px; color: var(--ink); background: var(--surface-raised); font: inherit; font-size: .6rem; }
  .layer-properties { display: grid; gap: 6px; padding: 8px; border: 1px solid var(--line); border-radius: 7px; background: rgba(255,255,255,.02); }
  .layer-properties.disabled { opacity: .6; }
  .property-row { display: grid; grid-template-columns: 54px 1fr; align-items: center; gap: 7px; color: var(--ink-soft); font-size: .6rem; }
  .property-row.range { grid-template-columns: 54px 1fr 42px; }
  .property-row.checkbox { grid-template-columns: 74px auto 1fr; }
  .property-row.checkbox small { color: var(--ink-faint); font-size: .58rem; line-height: 1.3; }
  .property-row.checkbox input { justify-self: start; }
  .property-row output { color: var(--ink); font-family: var(--font-mono); font-size: .6rem; text-align: right; }
  .property-row input[type='range'] { width: 100%; }
  .layer-list { display: grid; gap: 3px; max-height: 340px; margin: 0; padding: 0; overflow-y: auto; list-style: none; }
  .layer-list li { position: relative; padding: 4px; border: 1px solid transparent; border-radius: 7px; background: rgba(255,255,255,.015); user-select: none; }
  .layer-list.reordering, .layer-list.reordering :is(li, button) { cursor: grabbing; }
  .rename-input { user-select: text; }
  /* A clipped layer paints only where the layer beneath it does; the bar says it hangs from that layer. */
  .layer-list li.clipped { border-left: 3px solid rgba(192,231,126,.4); }
  .layer-list li.selected { border-color: rgba(192,231,126,.5); background: rgba(192,231,126,.05); }
  .layer-list li.active { border-color: var(--accent); background: rgba(192,231,126,.08); }
  .layer-list li.dimmed .row-main { opacity: .45; }
  .layer-list li.locked { background: rgba(255,255,255,.03); }
  .layer-list li.dragging { opacity: .5; }
  .layer-list li.drop-above::before, .layer-list li.drop-below::after { content: ''; position: absolute; left: 4px; right: 4px; height: 2px; background: var(--accent); }
  .layer-list li.drop-above::before { top: -2px; }
  .layer-list li.drop-below::after { bottom: -2px; }
  .layer-list li.drop-inside { border-color: var(--accent); border-style: dashed; }
  .row-main { display: flex; align-items: center; gap: 4px; padding-left: calc(var(--layer-depth, 0) * 14px); }
  .twisty, .visibility, .lock { min-width: 22px; padding: 3px 4px; border: 0; background: none; color: var(--ink-soft); font-size: .72rem; cursor: pointer; }
  .twisty-spacer { display: inline-block; min-width: 22px; }
  .visibility[aria-pressed='true'] { color: var(--accent); }
  .select-layer { display: flex; flex: 1; align-items: center; gap: 7px; min-width: 0; padding: 3px; border: 0; background: none; text-align: left; cursor: pointer; }
  .thumbnail { display: grid; place-items: center; width: 34px; height: 34px; overflow: hidden; border: 1px solid var(--line); border-radius: 5px; background-color: var(--surface-raised); background-image: linear-gradient(45deg, rgba(255,255,255,.06) 25%, transparent 25%, transparent 75%, rgba(255,255,255,.06) 75%), linear-gradient(45deg, rgba(255,255,255,.06) 25%, transparent 25%, transparent 75%, rgba(255,255,255,.06) 75%); background-position: 0 0, 5px 5px; background-size: 10px 10px; }
  .thumbnail img { width: 100%; height: 100%; object-fit: contain; }
  .thumbnail em { color: var(--ink-faint); font-size: .9rem; font-style: normal; }
  .row-text { display: grid; gap: 1px; min-width: 0; }
  .row-text strong { overflow: hidden; color: var(--ink); font-size: .66rem; text-overflow: ellipsis; white-space: nowrap; }
  .row-text small { display: flex; align-items: center; gap: 4px; overflow: hidden; color: var(--ink-faint); font-size: .58rem; text-overflow: ellipsis; white-space: nowrap; }
  .plugin-missing { color: #e0795a; font-weight: 700; }
  .row-text small i { font-style: normal; }
  .rename-input { width: 100%; padding: 3px 5px; font-size: .66rem; }
  .mask-cell { display: grid; place-items: center; padding: 1px; border: 1px solid var(--line); border-radius: 4px; }
  .mask-cell.disabled-mask { opacity: .4; }
  .row-actions { display: flex; gap: 3px; margin-top: 4px; padding-left: calc(var(--layer-depth, 0) * 14px + 22px); }
  .row-actions button { min-width: 24px; padding: 3px 5px; font-size: .6rem; }
  .empty-state { padding: 14px 8px; border: 1px dashed var(--line); border-radius: 7px; text-align: center; }
  .empty-state p { margin: 0; color: var(--ink-faint); font-size: .6rem; }
  .mask-actions { display: grid; gap: 5px; padding: 8px; border: 1px solid var(--line); border-radius: 7px; }
  .mask-actions strong { color: var(--ink-soft); font-size: .6rem; }
  .button-grid, .layer-actions { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; }
  .button-grid button, .layer-actions button { min-width: 0; padding: 6px 3px; font-size: .6rem; }
</style>
