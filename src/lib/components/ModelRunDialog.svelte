<script lang="ts">
  import { createEventDispatcher } from 'svelte';

  export let name: string;
  export let tilesDone = 0;
  export let tilesTotal = 0;
  export let cancelling = false;

  const dispatch = createEventDispatcher<{ cancel: void }>();
</script>

<div class="modal-backdrop" role="presentation">
  <dialog open class="modal close-modal" aria-labelledby="model-run-title">
    <div class="modal-heading">
      <div>
        <span>Local model</span>
        <h1 id="model-run-title">Running {name}</h1>
      </div>
    </div>
    <progress aria-label="Tiles processed" max={tilesTotal || 1} value={tilesTotal ? tilesDone : undefined}></progress>
    <p class="modal-footnote" role="status">
      {#if cancelling}
        Stopping after the current tile…
      {:else if tilesTotal}
        Tile {tilesDone} of {tilesTotal}
      {:else}
        Loading the model…
      {/if}
    </p>
    <div class="modal-actions">
      <button type="button" disabled={cancelling} on:click={() => dispatch('cancel')}>Cancel</button>
    </div>
  </dialog>
</div>

<style>
  progress {
    display: block;
    width: calc(100% - 42px);
    margin: 18px 21px 0;
    accent-color: var(--accent);
  }
</style>
