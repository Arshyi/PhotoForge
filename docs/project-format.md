# PhotoForge project format

PhotoForge 0.8.0 introduces a real editable document format. A project stores
the layer tree, not a flattened image.

```text
Extension:      .photoforge
Container:      PhotoForge Container v2 (magic "PFORGE\r\n")
Format version: 2 or 3 (version 1 remains readable)
```

## Which version a project is written as

A project is written as the **lowest** version that holds what it contains.

* **Version 2** is what every build since 0.9 reads. A document that uses nothing newer is still
  written as version 2, byte for byte as before.
* **Version 3** is written when the document uses state that only Phase 15 and later know: a
  layer **clipped** to the one beneath it, or one of the ten **Photoshop blend modes**
  (Linear Burn, Linear Dodge, Darker Color, Lighter Color, Vivid Light, Linear Light, Pin Light,
  Hard Mix, Subtract, Divide), or a RAW layer that records the **orientation it was turned by**
  (`orientationApplied`) or the **crop** it was cut to (`crop`), below. A Phase 14 build
  refuses a version 3 project **by name**
  ("version 3 is not supported"). Before this rule such a project was version 2: a Phase 14 build
  read it, dropped the clip flags without a word, and destroyed the clipping when it saved.

Source metadata (EXIF, XMP, IPTC) is not a reason for version 3: it is stored as extra entries
that an older build skips.

## Why not ZIP

The suggested layout for a project of this kind is an archive with a manifest
and directories for layers and masks. PhotoForge implements exactly that
structure, but as its own bounded container rather than a ZIP file.

The reason is the threat model. A project file is untrusted input, and a general
archive format brings decompression bombs, entry-name traversal, duplicate
entries, and multi-gigabyte declared sizes along with it. PhotoForge's container
has no general-purpose archive decompression stage. Byte pixels/masks use
bounded PNG; float pixels use exact little-endian RGBA f32 payloads. Declared
dimensions, aggregate decoded bytes and mask scratch are admitted before
allocation. Float payloads must have exactly width × height × 16 bytes.

The trade-off is honest: a `.photoforge` file cannot be opened with a ZIP tool.
It is a PhotoForge format, not an interchange format.

## Byte layout

All integers are little-endian.

```text
offset  size  field
0       8     magic  "PFORGE\r\n"
8       4     u32  container format version (1 or 2)
12      8     u64  manifest length in bytes
20      N     manifest JSON (UTF-8)
+       4     u32  entry count
        ...   entries
+       8     u64  FNV-1a-64 of every byte before this trailer
```

Each entry:

```text
2   u16  name length
N        name (UTF-8)
1   u8   encoding: 0 = raw, 1 = PNG, 2 = linear RGBA f32 little-endian (v2 only)
8   u64  payload length
8   u64  FNV-1a-64 of the payload
N        payload
```

The trailing CR/LF inside the magic makes a file mangled by a text-mode transfer
fail immediately instead of decoding into nonsense.

## Manifest

```json
{
  "formatVersion": 2,
  "application": "PhotoForge",
  "applicationVersion": "0.13.0",
  "createdAt": "...",
  "modifiedAt": "...",
  "document": { "schemaVersion": 1, "canvasWidth": 0, "canvasHeight": 0,
                "layers": [], "smartSources": {}, "activeLayerId": null },
  "masks":  [ { "layerId": "...", "entry": "masks/....png",
                "width": 0, "height": 0, "enabled": true, "inverted": false } ],
  "pixels": [ { "pixelId": "...", "entry": "layers/....png",
                "width": 0, "height": 0 } ],
  "documentOperations": [ ]
}
```

The manifest carries the complete layer tree **with masks removed**; coverage
bitmaps live in their own PNG entries so the manifest stays small enough to
parse eagerly. Masks are reattached to their layers on load, and a mask
referencing an unknown layer is rejected.

`documentOperations` preserves the document-level pipeline: global adjustments
plus crop, straighten, perspective, and lens correction.

The manifest is parsed with `deny_unknown_fields`, so an unexpected key is a
rejection rather than something silently ignored.

## What a project preserves

Canvas dimensions; the full layer tree including nesting; every layer's stable
identifier, name, type, visibility, lock, opacity, blend mode, transform, mask
(with its enabled and inverted flags), collapse state, timestamps, and custom
metadata; adjustment-layer parameters; the active layer; the document operation
pipeline; the writing application version; and creation and modification times.

Since 0.13.0 it also preserves **semantic layer content**: a shape layer's
geometry, fill, stroke and fill rule, and a text layer's characters, requested
font family, size, weight, style, alignment, line height, letter spacing,
origin, wrapping width and paint. Smart-object instances preserve their source
identifier, while `smartSources` preserves each source's native dimensions,
editable layer stack, and optional inert local link (path, byte count, and
SHA-256 digest).

Text is stored as characters, never as glyph indices and never as a rendered
bitmap. A glyph index names a slot in one font file on one machine, so a project
holding them would reopen as nonsense elsewhere. The requested font family is
likewise stored verbatim and is never rewritten to whatever a machine
substituted for it, so opening the project somewhere that has the font restores
the intended setting rather than a record of another machine's gap. A project
names the fonts it wants; it does not carry them.

A project never stores only flattened pixels. Exporting a flattened image does
not flatten the project, and rendering a document never rasterizes its text,
shape, or smart-object layers. Smart source composites are render-time buffers,
not replacement content in the manifest.

## Entry names

Entry names are container-internal labels; they are never used as filesystem
paths. They are nevertheless validated as if they were:

- no absolute root (`/name`) and no trailing slash
- no backslashes, so a Windows path or drive letter cannot appear
- no empty segments (`a//b`), no `.` and no `..` segments
- characters restricted to `A–Z a–z 0–9 . - _ /`
- at most 128 characters
- duplicate names rejected

Traversal is therefore structurally impossible *and* explicitly rejected, and
the rejection is tested with `../escape.png`, `/absolute.png`,
`layers/../../escape.png`, `layers\windows.png`, `C:/absolute.png`,
`layers//double.png`, and `layers/./same.png`.

## Bounds

| Limit | Value |
| --- | --- |
| Whole file | 1 GiB |
| Manifest | 32 MiB |
| Entries | 4,096 |
| Single entry payload | 1 GiB |
| Entry name | 128 characters |
| Decoded image | 20,000 px per side, 67,108,864 pixels; legacy PNG decoder limit 256 MiB |
| Aggregate stored pixel decode | 1 GiB |
| Decode/save job estimate | 4 GiB including aggregate mask/scratch estimates |

Every structural field is bounds-checked against the bytes actually present
before any allocation follows it, so a declared length larger than the file
cannot drive a large allocation.

## Integrity

Two levels of checksum, both FNV-1a-64:

- each entry payload, checked before it is decoded
- the whole file before the trailer

A single flipped byte anywhere is detected. Tests corrupt bytes at four
positions across the file and assert each is rejected, and truncation is tested
at four cut points.

## Rejections

A project is rejected, safely and with a typed error, when it has a wrong magic,
an unsupported format version, a manifest larger than its ceiling, an unreadable
or unknown-field manifest, an out-of-range entry count, an entry declaring more
bytes than the file holds or than the ceiling allows, a failed checksum, trailing
data after the last entry, a disallowed or duplicate entry name, an unsupported
encoding byte, a missing referenced entry, an embedded image whose decoded size
disagrees with the manifest, impossible declared dimensions, a payload that is
not a readable image, a mask for an unknown layer, a document referencing pixels
the file omits, or a layer tree that fails validation.

Reading a project file causes **no** network access, executable loading, script
execution, plugin loading, or shell command. RAW layers may contain local linked
source paths and hashes; these are data, not executable commands. Opening
restores cached pixels without silently re-developing from those paths.

## Render cache is not project state

Phase 11 render tiles are transient. The default cache is an in-memory bounded
LRU. An explicitly enabled optional disk tier stores only checksummed,
versioned f32 tile payloads under a local PhotoForge cache directory; its files
are disposable and are never embedded in `.photoforge` containers. Deleting the
cache, changing the cache budget, or opening the project on another machine
must leave the editable layer tree, source pixels, masks and document
operations unchanged. A missing or corrupt tile is simply recomputed.

## Atomic saving

A save writes to a temporary file beside the destination, flushes it to disk,
and then renames it over the destination. A failure part way through therefore
never truncates an existing project. Encoding validates the document and pulls
pixel buffers from the session store *before* the temporary file is created, so
an invalid save fails before touching the filesystem. A test asserts that a
failed save leaves the previous project byte-identical and leaves no temporary
file behind.

Saving requires the `.photoforge` extension and an absolute local path without
parent traversal.

## Versioning and migration

`formatVersion` (the container) and `schemaVersion` (the layer tree) are
separate and both checked. A version newer than this build supports is rejected
with `unsupported_project_version` or `unsupported_layer_schema` rather than
being partially read.

The JSON example above describes a historical v1 manifest. Version 2 writes
`formatVersion: 2`, `applicationVersion: 0.10.0`, and a document `precision` of
`legacy_srgb8` or `linear_srgb_f32`. Each pixel has explicit `format` metadata:
sample representation, transfer function, color space and alpha representation.
The only accepted combinations are sRGB/D65 encoded unorm8 straight RGBA and
sRGB/D65 linear float32 straight RGBA. Encodings and metadata must agree.
Float channels must be finite and alpha must be in [0,1].

Missing precision/format metadata means legacy, never linear. V1 files cannot
declare float entries. Tests construct an actual v1 container without the new
fields and retain exact original pixels. New saves use v2; simply opening an
old file does not modify it. RGB source precision survives bit-exact float
serialization, including negative and above-one values. Recovery uses the same
typed v2 payload and bounded reader. Entries borrow the input container while
decoding instead of duplicating its entire payload.

Opening ordinary PNG, JPEG, and WebP images continues to work exactly as before
and produces a document with one background pixel layer. Phase 6 and 7 workflow
files, mask files, and selection sessions are unchanged and are still read by
0.8.0 — none of them are wrapped, rewritten, or migrated by the project format.

## Recovery

While a layer document has unsaved changes, 0.8.0 writes a recovery snapshot
every 90 seconds under `%LOCALAPPDATA%\PhotoForge\recovery`. The snapshot uses
the distinct `.photoforge-recovery` extension and contains an ordinary validated
project payload; a small JSON sidecar records its display name, timestamp, and
source project path when one exists.

Each running copy keeps its own three newest snapshots; the file name carries a
session identifier. It also keeps the newest snapshot of up to two other
sessions (a copy that crashed, or a second window), so one copy's autosaves do
not delete another's unrecovered work. Snapshots written before 0.15.3 carry no
identifier and count together as one session.

The project payload is written through a temporary file and synchronized before
it is persisted. A missing or unreadable sidecar is skipped, and a corrupt
snapshot is rejected by the same checksummed reader as an ordinary project. On
startup PhotoForge offers the newest readable snapshot, under the document name
in its sidecar; an older one is offered on a later start once the newer ones are
gone. Recovered work remains
unsaved until the user saves it, while saving a project, accepting a recovery,
or explicitly discarding it removes the applicable recovery data. Each file name
also says which document of its session it holds, so removing one removes the
earlier snapshots of that document with it, and no other document's. After a
*Recover* that fails, *Discard* removes only the file that would not open. The user's
project file is never overwritten by recovery and nothing is uploaded.

## What 0.14.0 adds

The container and `formatVersion` (2) are unchanged. Three things may now appear in the
manifest, each only when used, so a project that uses none of them is written as before
(with the new `applicationVersion`):

* **`origin` on a pixel layer** — which file and which part of it the pixels are, when
  they are a region or a reduced copy of a larger source: the file's path, size, kind,
  dimensions and **SHA-256**, and either `{"view": "region", "rect": …}` or
  `{"view": "reduced", "width": …, "height": …}`. It is provenance, not a dependency:
  the pixels are in the project as for any layer, and a project whose source is missing
  opens and edits exactly as one without. The stored path is inert text; it is checked
  (absolute, local, no traversal, stream or device syntax) only when the person asks to
  check or reopen it. A camera-RAW layer's `source` gains an optional `view` rectangle in
  sensor coordinates, an optional `orientationApplied` (2 to 8): the EXIF orientation the
  raster was turned by when it was developed (absent when it was not turned; present with a
  `view` too, for a region chosen on the upright picture, which is turned the way a whole sensor
  is), and an optional `crop` rectangle: the part of the sensor, in sensor coordinates, the
  raster was cut to when it was developed whole (the default crop inside the active area; absent
  when the picture is the whole sensor, and never present with a `view`: a region is the cut).
  A `view` is always in sensor coordinates, whatever it was chosen on. A project that records
  either a turn or a crop is written as format version 3; a region that is not turned is as it
  was.
* **A `plugin_filter` edit** in an adjustment layer or a layer's edits — the plugin's id,
  exact version, content hash, filter, declared locality and parameters. The plugin
  itself is **not** stored in the project. Opening a project never runs a plugin and
  never needs one: a plugin that is missing, turned off, damaged or a different version
  leaves the reference in the project untouched, the layer is hidden in the preview and
  marked, and anything that would write pixels out (export, merge, flatten, rasterize)
  refuses and names the plugin. See [plugins.md](plugins.md).
* Nothing else. Macros, plugin settings and the memory budget are **not** part of a
  project; they are application settings.

The manifest is parsed strictly, so a PhotoForge older than 0.14.0 refuses a project that
uses any of the above with a parse error rather than ignoring the fields and showing a
document that is not the one that was saved. That is by construction of the strict
parser; it has not been tested against a 0.13.0 build.
