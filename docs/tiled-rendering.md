# Phase 11 tiled CPU rendering

The high-precision layer compositor now has a bounded CPU execution path. It
does not change the Phase 10 float semantics: straight-alpha linear-sRGB f32
buffers remain authoritative, composition and resampling remain premultiplied,
and the old full-frame renderer remains the correctness oracle and fallback.

## Tile geometry

Tiles use render-space (already-scaled document) coordinates. The default edge
is **256 px**; callers may use 64–2048 px. The default was selected from the
repository benchmark: 128 px paid too much scheduling/copy overhead, while
512 px repeated too much halo work. A `TileGrid` uses checked `u64` products for
tile indices and returns partial right/bottom tiles, including one-pixel edges.
Every output pixel is written exactly once; edge regions are clipped to the
canvas and are never left uninitialised.

Each request has a valid tile rectangle and, for neighbourhood work, an
expanded halo rectangle. Only the valid rectangle is copied to the output or
cache. A cache entry never contains a halo, so halo size changes cannot make an
old overlap look like a new tile.

## Halo rules

The halo is derived from the implementation, not the control label:

| Operation | Dependency used by the plan |
| --- | --- |
| Gaussian blur | `ceil(3 × sigma) + 1` for the bilinear taps |
| Sharpen | the fixed 1.2-sigma blur reach plus one tap |
| Edge-aware sharpen / mild deblur | their validated sigma reach plus one tap |
| Denoise | the chroma radius, which is wider than the luma radius |
| Dust & hot pixels | one pixel, the ring it reads |
| Deconvolution | twice the kernel reach per iteration, so usually global |
| Local contrast | half the validated local window, at least one |
| Uneven lighting | the validated radius |
| Decontaminate Colors | the validated integer radius |
| Shape and text layers | none — they rasterise into the rectangle and read no neighbouring pixels |

Sequential neighbourhood adjustments accumulate their dependency radius.
Independent branches in an isolated group take the maximum instead, because a
sibling does not read another sibling's intermediate. A halo larger than 64
pixels, an origin-anchored filter, or a global statistic is deliberately marked
global and rendered once by the oracle. Clamping an unsafe halo would create
seams, so the renderer refuses that shortcut.

The seam tests compare blurred, sharpened and sequential-neighbourhood output
against the full-frame renderer at several tile sizes and thread counts. They
also exercise transformed layers, pass-through groups, transparency and
partial-edge tiles.

## Scheduler and cancellation

The scheduler uses a fixed worker pool capped at eight threads. Whole-frame
renders claim horizontal tile-row bands; streaming exports keep rows ordered and
parallelise tiles inside one band. No OS thread is created per tile, and nested
operation parallelism is suppressed while a tile worker is active. This is a
per-render ceiling; the existing application job gate still serialises large
decode/render/export jobs and batch remains sequential.

Cancellation is checked before each tile, between layer rows and before a band
is emitted. A cancelled or stale render returns `RenderCancelled`/a stale
request result; partially filled output is never published as a successful
image.

`peak_region_bytes` is the largest single expanded tile/intermediate reported
by the plan. It is not a process working-set measurement and does not include
the full output returned by the non-streaming API, the webview, allocator
overhead or several in-flight worker tiles. The streaming API is the bounded
memory route for direct exports.

## What an 8-bit source costs

An 8-bit layer is stored as 4 bytes a pixel and drawn from a linear float copy
of 16 bytes a pixel. Each distinct source is converted once per render, whole,
and the copy is kept until the render ends. Workers that ask for a source while
it is being converted wait for that copy.

Through 0.16.0 each worker made its own, up to eight at once. Opening, sampling
with a mask tool and exporting all render this way, so a 19.7 MP JPEG
(4096 x 4800) held about 2.5 GB of float copies. Measured on 2026-12-30, release
builds, 24-thread machine, peak working set of the application's own process
(WebView2 not counted):

| | 0.16.0 | converted once |
| --- | --- | --- |
| Opening the picture | 486 MB | 267 MB |
| Magic wand, current rendered image | 3,040 MB | 823 MB |
| Color range, current rendered image | 3,025 MB | 823 MB |

And the heap held by the render alone, above the opened document:

| | 0.16.0 | converted once |
| --- | --- | --- |
| Whole frame, one layer | 2,840 MB | 638 MB |
| Streamed (direct export), one layer | 2,542 MB | 340 MB |
| Whole frame, three layers | 3,469 MB | 1,267 MB |

`tests/render_memory.rs` holds a tiled render to one copy and one canvas.

Still true, and not covered by the resource budget:

* The tiled compositor does not price its own render. Smart objects are priced
  and the canvas-size limit applies, but otherwise a render on this path is not
  refused for being over the budget, and the sampling commands behind the mask
  tools do not price themselves either.
* One float copy is held for **each** distinct 8-bit source (the three layers
  above). `PixelSource::promotion_bytes` counts only the largest, which is right
  for the full-frame renderer and too low for this one.
* A layer mask is decoded whole for every tile. The same one-layer render took
  0.4 s and 638 MB without a mask and 6.6 s and 996 MB with one.

## What is and is not tiled

Layer compositing, masks, transforms, isolated groups and pass-through groups
are evaluated per requested region. A high-precision render with no global
dependency can therefore avoid full-frame group/adjustment intermediates. The
non-streaming API still materialises its final `FloatImage` because callers
need an image object.

Document-level operations applied after the layer composite, global reductions,
and operations whose coordinate system cannot be reproduced on a sub-region
fall back to the full-frame oracle. The current command path streams a direct
linear-document PNG export with no document operations; PNG/JPEG/WebP exports
that require later operations retain the existing full-frame encoder contract.

## Equivalence evidence

Rust tests cover ordinary and RAW-backed sources, masks, all blend modes,
opacity, transformed and partially off-canvas layers, nested/isolated and
pass-through groups, sequential halos, cancellation, cache reuse and
streaming. Since 0.13.0 the random layer-tree generator also produces vector
shapes and text, so the equivalence and staleness properties cover rasterised
content as well as sampled content. Doing that found a real cache defect: see
[vector-layers.md](vector-layers.md#caching) for the pass-through group bug it
exposed. The `tiled_pipeline` integration suite asserts the streamed PNG is
the same file as the whole-frame export and that changing tile size does not
change the result. The CPU full-frame path remains in-tree and is used as the
comparison reference rather than comparing a new implementation with itself.
