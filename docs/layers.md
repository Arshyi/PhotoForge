# Layers

PhotoForge 0.13.0 turns the editor into a layer-based, non-destructive system.
This document describes the layer model, what each layer type does, how existing
tools interact with layers, and what is deliberately out of scope.

For the rendering mathematics see [compositing.md](compositing.md); for the
on-disk format see [project-format.md](project-format.md).

## 2026-09-11 continuation — 0.13.0 working source

This guide includes the current Phase 13 source continued from the previous
handoffs. The available 0.12.0 packages and earlier browser records do not
contain or verify all of these changes. Current source-level evidence is the
complete offline Rust suite (1,068 library tests plus all integration suites),
clean Rust formatting and Clippy, and clean TypeScript and direct Svelte-parser
gates. The frontend Vite/Vitest/svelte-check/build commands are blocked in this
sandbox by esbuild's directory-access denial before test execution. That
evidence is source-level, not packaged-app acceptance. Native Windows GUI/DPI
acceptance, elevated MSI testing, and trusted signing are not claimed.

Automated real-App tests with mocked Tauri calls now cover correct backend
project identities, zero-operation project compositing, replacement-buffer
previews, Save As and asynchronous-layer operation locks, scoped recovery
cleanup, and atomic layer-aware workflow replay/Undo/Redo. These are integration
regressions, not hands-on packaged-app evidence. Current-layer sampling now
resolves the active document's immutable composite with document/revision
guards, and mask-target shape/brush gestures map into pixel-layer mask space
before committing one history entry. Rust IPC tests and frontend lifecycle/
component tests cover the stale and routing paths; no native GUI claim follows.

## The document model

```text
LayerDocument
├── schemaVersion      1
├── canvasWidth/Height document canvas, independent of any layer's size
├── layers[]           root stack; index 0 is the BOTTOM
├── smartSources       shared source stacks for smart-object instances
└── activeLayerId      stable identifier, never an index
```

Four things are kept strictly separate:

| Concept | Meaning |
| --- | --- |
| Document canvas | The output size. Only document geometry changes it. |
| Layer dimensions | Each layer's own pixel grid. It need not match the canvas. |
| Layer transform | Where that grid sits in the canvas. Non-destructive. |
| Viewport | Zoom and pan. Presentation only; never affects rendering. |

Layers may be smaller than the canvas, larger than it, or partially or wholly
outside it. The renderer computes each layer's bounding box, clips it to the
canvas, and skips layers that miss entirely.

## Layer types

### Pixel layer

Raster content. The layer holds a `pixelId` referring to an immutable buffer in
the session pixel store, plus that buffer's dimensions. The tree itself never
carries pixels, which is what makes cloning, undo, and serialization cheap.

### Group layer

A named, nestable container. Groups have their own visibility, lock, opacity,
blend mode, optional mask, and collapse state, plus a choice between **isolated**
and **pass-through** compositing — see [compositing.md](compositing.md#groups).
Isolated is the default and is what every pre-0.8.0 project restores as.

### Adjustment layer

Parametric, non-destructive colour and tone. The layer stores an `EditOperation`
and re-evaluates it on every render; it never stores baked pixels. Changing a
parameter recomputes the result.

Supported adjustments: exposure/brightness, contrast, levels, curves, HSL,
temperature/tint, selective colour, auto white balance, local contrast, sharpen,
edge-aware sharpen, denoise, deblock, mild deblur, uneven-lighting correction,
blur, black-and-white, and sepia — the restoration operations from Phases 2-3
included.

Every one of them is editable after the fact. Double-clicking an adjustment
layer reopens its controls: sliders for scalar parameters, numeric fields plus a
gamma slider for levels, per-band sliders for HSL, and a direct-manipulation
curve editor with an RGB/R/G/B channel selector where points can be dragged,
added by clicking the grid, removed with Alt-click or Delete, and nudged with
the arrow keys.

### Shape layer (0.13.0)

Vector content: parametric geometry, an optional fill and an optional stroke,
rasterised on demand into whatever rectangle is being rendered. A shape layer
never holds pixels, so scaling one redraws it rather than resampling it. See
[vector-layers.md](vector-layers.md).

### Text layer (0.13.0)

Editable text: the characters, the font requested and the setting. Shaped and
outlined on demand, never stored as pixels and never as glyph indices, so the
words stay words across a save and reopen. See [text-layers.md](text-layers.md).

Both are first-class layers rather than decorations painted onto the raster.
They carry the same identifier, visibility, lock, opacity, blend mode, transform
and mask as every other layer, they nest in groups, and they composite through
the same path. Neither becomes pixels except through an explicit rasterize.

### Smart-object layer (0.13.0)

A smart-object layer is an instance of an editable source stack held in the
document's `smartSources` registry. The source is composed at its native size
and the instance's transform is applied to a fresh immutable composite on every
render, so scaling down and back up does not resample the source. Several
instances may share one source; editing the source updates all of them while
each instance keeps its own placement, opacity, blend mode, visibility, lock,
and mask. Use **Independent copy** when a separate source is wanted. A source
may carry an inert local-file link for explicit hash checking and relinking;
opening a project never reads that path. See [smart-objects.md](smart-objects.md).

The model is shaped so that adding future kinds means adding a `LayerContent`
variant and a compositor branch, without changing the tree, mask model,
transforms, history, or project container. Procedural and neural layers remain
out of scope.

## Layer properties

Every layer carries: a stable identifier, display name, type, visibility, lock,
opacity, blend mode, transform, optional mask, collapse state, whether it is clipped to
the layer below (`clipped`; see [compositing.md](compositing.md#clipping)), creation and
modification timestamps, and bounded custom metadata. Parent and ordering come
from the layer's position in the tree.

Identifiers are random and stable. The UI, history, and project format preserve
those identifiers rather than treating mutable array positions as identity.
Workflows may also resolve a unique layer name or a relative selector; ambiguous
names and missing targets fail closed.

## Tree operations and invalid states

Supported: reorder, move into and out of groups, move whole groups, duplicate,
rename, delete, visibility, lock, opacity, blend mode, collapse, and grouping or
ungrouping siblings.

Clipping follows the tree operations rather than fighting them:

- **Moving a base moves the layers clipped to it**, and they keep their flags. Moving a clipped
  layer moves only that layer.
- **Deleting a base promotes** the first layer clipped to it to be the new base, so the group
  stays together instead of attaching itself to whatever lies beneath.
- **A copy of a base** is placed above its clipping group; **a copy of a clipped layer** stays in it.
- **Grouping** releases the lowest layer of the new group, which has nothing beneath it there.
- **Merge Down and Convert to Smart Object** keep the picture or are refused. Merging a clipped
  layer into its base, or into another layer clipped to the same base, leaves it in the group and
  the layers above it clipped as they were. Merging a base that has layers clipped to it, or into
  a layer that is itself clipped, would change what is drawn, so it is refused with a message:
  merge from the top of the group down, or release the clipping first. A clipped layer converted
  to a smart object stays clipped.
- The bottom layer of any stack is never clipped: the engine clears the flag after every step.

The following are rejected rather than tolerated:

- a layer parented to itself
- a group moved into one of its own descendants (a cycle)
- duplicate identifiers, including a group whose children collide with existing
  layers
- a missing parent or a missing layer
- nesting deeper than 16 or more than 512 layers in one document
- a non-finite, zero, or out-of-range transform
- an opacity outside 0…1, or a blank or overlong name
- a mask whose dimensions do not match its layer's space
- an adjustment layer holding a geometry operation

A rejected operation leaves the tree exactly as it was. Validation runs
iteratively with an explicit stack, so a hostile or malformed tree cannot
exhaust the stack before its depth is checked, and it runs again in Rust at the
trust boundary on every command.

## Layer masks

Layer masks reuse the Phase 7 mask engine unchanged. A mask is a `MaskSnapshot`
— the same versioned, checksummed, run-length-encoded 8-bit coverage bitmap that
selections use. **There is no second mask representation in PhotoForge.**

A mask supports partial coverage, an enabled flag, and an inverted flag.
Supported operations: create from the active selection, create white (reveal
all), create black (hide all), invert, disable, delete, apply (bake into the
layer's pixels), replace from selection, and load as selection. Mask-target
painting/routing is implemented in the working source for shape and brush
gestures. The stroke is mapped through the layer transform, respects inverted
masks, and commits atomically; colour-range and magic-wand sampling remain
Selection-target operations by design, after which the selection can be turned
into a mask.

A pixel layer's mask lives in that layer's own pixel space, so it moves, scales,
rotates, and flips with the layer automatically. Group and adjustment layer
masks live in canvas space. Converting between a canvas selection and a layer
mask maps through the layer transform in both directions; a non-invertible
transform fails closed rather than producing garbage.

## Layer transforms

Each pixel layer supports translate, scale, rotate, flip horizontal, and flip
vertical. The transform is stored, not applied, so repeated edits accumulate no
resampling loss. `Reset Transform` returns to identity; `Rasterize` bakes the
current transform into a new canvas-sized buffer and returns the layer to
identity.

The 0.8.2 working source exposes numeric Center X/Y, Width/Height, Scale X/Y,
Rotation, and Keep proportions controls, plus an on-canvas move/resize/rotate
box for an unlocked pixel layer. A gesture stages a preview and commits one
history change when completed; cancellation discards its staged transform.
Controls expose off-canvas bounds, flips, reset, and rasterization.

`Ctrl+T` toggles transform mode. While it is active, arrow keys nudge and Shift
uses the larger nudge, Enter finishes, and Escape cancels. `Ctrl+Shift+H` and
`Ctrl+Shift+U` flip horizontally and vertically; `Ctrl+Shift+R` resets. Text
fields keep their own typing/arrow behavior. These routes have automated
coverage, not native Windows pointer/DPI acceptance.

Bilinear remains the backward-compatible default; nearest-neighbour preserves
hard edges. The sampling choice is saved in the transform and applied to both
artwork and its mask. Regression tests check their texel alignment and preserve
byte-equivalence for whole-pixel placements. Groups and adjustment layers do
not expose these interactive pixel-transform controls.

Per-layer transforms are entirely separate from document crop, straighten,
perspective, and lens correction, which continue to reshape the whole canvas
exactly as they did in Phase 6 and 7.

## The active editing target

PhotoForge makes the target of the next brush stroke explicit. The Layers panel
carries a three-way selector and a sentence stating what will change:

- **Layer** — the selected layer is the target. No tool paints pixels yet, so
  brush and shape tools make a selection here, as they do under *Selection*, and
  the panel says so
- **Mask** — tools change the selected layer's mask (highlighted, because
  painting into a mask when you meant to select is an easy mistake)
- **Selection** — tools change the document selection and no layer

The Mask target is only available when the selected layer has a mask, and
selecting an adjustment layer moves the target off Layer automatically.

## How existing tools map onto layers

| Tool group | Operates on |
| --- | --- |
| Selection tools (rectangle, ellipse, lasso, brush, wand, colour range) | The document selection, in canvas space |
| Selection refinement, named masks, mask import/export | The document selection |
| Crop, straighten, perspective, lens correction, rotate, reflect | Document geometry, applied to the finished composite |
| Global adjustments (brightness, contrast, saturation, gamma, blur, sharpen, restoration) | Routed by the **Adjustments go to** selector |
| Curves, levels, HSL, selective colour in the Professional workspace | The document pipeline, as before |
| Generated Guided and Ollama plans | Document operations; current generators emit no layer steps |
| Imported/manually edited layer workflows | Staged layer tree plus document pipeline, committed together |
| Export | The visible composite |

### Preserving existing behaviour

The **Adjustments go to** selector defaults to **The whole document (as
before)**, and in that mode every existing control behaves exactly as it did in
0.7.1. Nothing about an existing workflow changes unless the user explicitly
chooses another target:

- **The selected layer, applied directly** — bakes the adjustment into that
  pixel layer, producing a new immutable buffer.
- **A new adjustment layer** — creates a non-destructive layer instead.

Returning a slider to its default always goes to the document pipeline, so a
control still works as its own reset regardless of the selected target.

A document that is still one plain full-canvas pixel layer backed by the exact
originally opened pixel buffer keeps the original render/export path. A loaded
project or a replaced/flattened buffer uses the compositor even when it also has
one plain layer, so it cannot fall back to stale original pixels. Automated
tests assert the pixel-equivalent fast path and the correct lifecycle routing.

## Merge and flatten

- **Merge Down** merges the selected layer into the one beneath it.
- **Merge Selected** is available by grouping and then flattening that group.
- **Flatten Image** replaces every layer with one composited background layer.

All three are destructive document operations and all three are undoable. Merged
results are canvas-sized with an identity transform, because a merged layer no
longer has the individual placements of the layers that produced it. Merging
preserves the document's own bottom-to-top order rather than the order
identifiers were listed in, so a merge can never reorder pixels. Merge Down also
requires a contiguous sibling range and fails closed when an omitted backdrop
could affect the result through a non-Normal blend, adjustment layer, or
pass-through group, or when it would split a clipping group; the same guard runs
in the frontend workflow, the Rust IPC boundary and the operation engine.

## Undo and redo

Layer changes have their own undo stack, tracked on the same shared history
timeline as edit and selection history, so one Ctrl+Z always undoes the most
recent action of any kind.

Every listed operation is undoable: create, delete, rename, duplicate, reorder,
group, ungroup, visibility, lock, opacity, blend mode, transform, create mask,
edit mask, delete mask, apply mask, create adjustment layer, change adjustment
parameters, merge, and flatten.

History stores whole document trees rather than diffs. This is affordable
because the tree carries no pixels and because untouched subtrees are shared by
reference between entries — editing one layer never deep-copies the rest. A
continuous slider drag and a drag-and-drop reorder each coalesce into a single
logical undo step through a coalescing key. Trivial metadata changes therefore
cost a few hundred bytes, not a document snapshot.

Selecting a different layer is a view change, not an edit: it never enters
history and never marks the project as modified.

## Memory model

- Pixel buffers are immutable and reference-counted. Several layers may share
  one buffer, so **duplicating a layer costs one reference, not a pixel copy**.
- Any edit that changes pixels registers a new buffer instead of overwriting the
  old one — copy-on-write, which is what makes undo cheap.
- Buffers stay alive while any document in the undo or redo stacks still
  references them, so an undone merge can still be redone. Everything else is
  released.
- Opening an image or loading a project rebinds the store and drops every
  previous buffer, so editing images in sequence cannot accumulate memory.
- The store is bounded at 1 GiB total and 1,024 distinct buffers. Exceeding
  either fails the edit rather than the process.
- Preview buffers are generated once per buffer at the canvas's preview scale.
- Thumbnails use a bounded 96-entry least-recently-used cache keyed by
  everything that can change a thumbnail. Renaming, locking, or selecting a
  layer does not invalidate it.

## Limits

| Limit | Value |
| --- | --- |
| Layers per document | 512 |
| Group nesting depth | 16 |
| Distinct pixel buffers | 1,024 |
| Total pixel memory | 1 GiB |
| Canvas and layer dimensions | 20,000 px per side, 40 MP |
| Layer name | 120 characters |
| Layer metadata | 16 entries, 512 characters each |

## Autosave and recovery

While a document has unsaved changes, PhotoForge writes a bounded recovery
snapshot to `%LOCALAPPDATA%\PhotoForge\recovery` every 90 seconds. Snapshots
use the `.photoforge-recovery` extension so they can never be mistaken for, or
overwrite, a project the user saved; at most three are kept, oldest pruned
first; and each is written atomically.

A snapshot is an ordinary project container plus a small sidecar recording where
it came from, so restoring one goes through exactly the same validated,
checksummed reader a project does - a corrupt snapshot is rejected rather than
half-read.

On startup, if a snapshot is present, PhotoForge offers to recover it. Recovered
work is marked unsaved until the user saves it somewhere they chose. Restoring
or failing a save does not delete the source snapshot. A successful save clears
only snapshots tracked for that working document, not unrelated documents'
snapshots. Nothing is uploaded and no cloud autosave exists.

## Layer-aware workflows

Workflows can carry layer steps at schema version 2: select layer, set
visibility, set opacity, set blend mode, create adjustment layer, apply
operations to a layer, create a mask from the selection, merge down, flatten,
and export the composite. Version 1 files carry none and still load without
rewriting their source files; new exports use version 2.

Steps name layers through deterministic selectors - an exact identifier, the
active layer, the layer a previous step created, a unique name, the bottom, or
the top. A selector that cannot be resolved, or a name that matches more than
one layer, fails the replay rather than retargeting silently, and the whole
workflow is structurally checked before worker execution. Steps then resolve
against staged intermediate trees; visible state is published only after the
replay succeeds. Global operations and layer changes enter one Undo/Redo action.
Failed worker operations leave the visible tree and document pipeline unchanged.

The workflow library supports layer-aware import/export and a validated
layer-step JSON editor. Recording captures only document operations; it does
not automatically record layer actions. Export is allowed once as the final
layer step and asks the user for a destination. Batch intentionally rejects
workflows containing layer steps before it writes outputs.

Planner schema validation supports layer steps and restricts prospective
planner selectors to the active/last-created layer, rejecting merge, flatten,
export, and fabricated identifiers. Both current backend planners still emit
empty layer-step lists. Automatic natural-language layer-action generation is
not implemented; validation/application support is not generation support.

## Known limitations, including the 0.13.0 continuation

- **Blending is not linear-light and PhotoForge is not colour managed.** See
  [compositing.md](compositing.md#colour-space-honestly).
- **Compositing is CPU-only.** There is no GPU acceleration in this release.
- **Many translucent or blended layers have recorded latency.** See
  [phase-8-results.md](phase-8-results.md) for historical measurements; the
  current 0.13.0 source has not yet been benchmarked as a packaged release.
- **Photoshop documents are opened and written, with a report each way.** PhotoForge opens PSD and
  PSB files with a report of what did not come across ([psd-import.md](psd-import.md)) and writes
  them with a report of what did not go into the file ([psd-export.md](psd-export.md)). The
  written files have been read back by this program and by an independent parser, and have not
  been opened in Photoshop.
- **SVG and OpenEXR files are opened and written, with a report each way.** An SVG opens as shape
  layers and the shape layers are written as SVG ([svg.md](svg.md)); an OpenEXR file opens as a
  high-precision document and the composite is written as scene-linear float
  ([openexr.md](openexr.md)). Neither has been opened in the applications that use them
  (Inkscape, Illustrator; Nuke, Blender, Photoshop); both were read back by this program and
  checked against an independent renderer or reader.
- **The system clipboard carries pictures, not layers.** Copy puts a layer or the merged picture
  (8-bit sRGB, as PNG and CF_DIBV5) on the Windows clipboard, and paste places a clipboard picture
  as a new layer or opens it as a document ([clipboard.md](clipboard.md)). Copying a layer *as a
  layer* between documents (with its text, shape, smart-object or adjustment content) is not done.
- **High-dynamic-range values under the blend modes.** In a high-precision document Normal,
  Multiply, Screen, Darken, Lighten, Difference and Exclusion are evaluated without a ceiling (they
  map 0 to 1 into itself, so the arithmetic is the same inside the range and is simply extended).
  Every other mode (Overlay, Soft Light, Hard Light, Color Dodge, Color Burn, Linear Burn and
  Dodge, Vivid, Linear and Pin Light, Hard Mix, Subtract, Divide, the four component modes, Darker
  and Lighter Color) is defined on 0 to 1: it pivots on mid-grey, or clamps its own result. It is
  applied to the operands clamped to that range, as it always was, and **what the backdrop held
  above white is added back**, so a highlight passes through it instead of being flattened to
  white, and a neutral source (mid-grey under Overlay) leaves any backdrop alone. A **source**
  above white counts as white under these modes. In range nothing changed. Photoshop's own 32-bit
  mode offers only a subset of the modes for the same reason. The import report does not say so.
- Procedural and neural layers are not implemented.
- Multiple selection is limited to siblings: Ctrl-, Cmd-, or Shift-clicking adds
  a layer to the selection, and a selection that would span different parents is
  trimmed back, because only siblings can be grouped.
- No complete native Windows GUI/DPI matrix, elevated all-users MSI lifecycle,
  trusted signing, or process-tree zero-network verification is claimed.
