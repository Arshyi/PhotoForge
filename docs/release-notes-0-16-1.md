# PhotoForge 0.16.1 — release notes

PhotoForge 0.16.1 is an unsigned Windows pre-release. **Installing, Select subject with one model
and the memory fix were tested; much else was not. Read "What was and was not checked" before
relying on it.**

## New: Select subject

**Selections panel → ✦ Select subject** selects the main subject of the picture. It needs a
segmentation model that you add. PhotoForge includes none and downloads none.

Add one in **Settings → Diagnostics → Local inference models → Add a model…**: choose the `.onnx`
file on your computer, set *What it does* to **Select subject**, and pick its *Model family*. The
result is an ordinary selection: combine it with others, undo it, or turn it into a layer mask. No
layer is changed.

Three published models were tried:

| Model | Size | Model family to pick |
| --- | --- | --- |
| [MODNet](https://huggingface.co/Xenova/modnet), `onnx/model.onnx` | 26 MB | MODNet (portraits) |
| `u2netp.onnx` from [rembg](https://github.com/danielgatis/rembg/releases/tag/v0.0.0) | 4.6 MB | U²-Net |
| [MediaPipe selfie](https://huggingface.co/onnx-community/mediapipe_selfie_segmentation), `onnx/model.onnx` | 0.5 MB | Values 0 to 1 (MediaPipe selfie) |

Know these before using it:

- **MODNet did best**, on people near the camera. None of the three gave a usable selection of a
  group of small, distant figures. On one full-length figure MODNet cut off the lower legs and
  u2netp took in the doorway behind.
- The three were tried on six photographs of people, judged by eye. Animals and objects were not
  tried.
- Edges are only as fine as the model's input size.
- The wrong family gives a poor mask with no error.
- It runs on the CPU. *Cancel* cannot interrupt the model's single run; its answer is thrown away.

Details:
[Select subject](https://github.com/Arshyi/PhotoForge/blob/main/docs/local-inference.md#select-subject)
and [what it did on real photographs](https://github.com/Arshyi/PhotoForge/blob/main/docs/select-subject-results.md).

## Fixed since 0.16.0

- **Opening a large photo and using the mask tools on it take far less memory.** Up to eight workers
  each made their own working copy of the picture. On a 19.7-megapixel JPEG, Magic wand and Color
  range peaked at about 3 GB; they now peak at about 820 MB, and opening it went from 486 MB to
  267 MB (PhotoForge's own process, measured on a 24-thread machine).
- **One unreadable entry in the model list no longer hides every installed model.**

## Installers

- **Portable ZIP**: the executable, a short read-me and third-party notices. Nothing is installed.
- **`*-setup.exe` (NSIS)**: installs for the current user. It upgrades 0.16.0.
- **MSI**: installs for all users under `Program Files` (administrator consent), upgrades the 0.16.0
  MSI and refuses downgrades. **Remove an MSI of 0.15.1 or earlier first**; this one refuses to
  upgrade over it.

WebView2 is required. All files are **unsigned**, so Windows SmartScreen can warn. Verify the
downloads against the attached `SHA256SUMS.txt`.

## What was and was not checked

Checked on these files, in Windows Sandbox (a clean, temporary copy of Windows 11):

- **NSIS setup:** installs, opens from the Start menu and uninstalls; only a `diagnostics` folder
  stays in `%LOCALAPPDATA%\PhotoForge`. Run over an installed 0.16.0, it upgrades it to 0.16.1.
- **MSI:** installs to `Program Files`, opens from its Desktop shortcut and uninstalls. Run over the
  0.16.0 MSI, it leaves one entry, 0.16.1.
- **Portable ZIP:** extracts, opens and closes.
- **In the portable executable:**
  - MODNet was added from the interface and run on a 2798 × 4198 portrait; the exported mask was
    byte for byte the one made outside the Sandbox;
  - one Magic wand click on a 19.7-megapixel test picture peaked at 880 MB; 0.16.0 peaked at
    3,085 MB on the same click, and both selected the same pixels;
  - an upscaler added by 0.16.0 is still listed and gives an identical result, and 0.16.0 still
    reads the model list after 0.16.1 has added a selection model;
  - exports with *High JPEG*, *Maximum compression* and *Lossless*, with the suggested name and with
    a typed one, were JPEG, WebP and PNG;
  - a killed session's autosave survived three autosaves of other work, and the recovered document
    had its own name;
  - the workspace settings exported, and an edited copy imported and was still there after a
    restart;
  - dragging a layer reorders it and one Undo restores it; choosing another picture over unsaved
    work asks first and keeps the work; F5 keeps the document.

Checked outside the Sandbox:

- The MSI's policy tables pass, and the program it installs matches the build.
- The Rust and frontend tests run in hosted Windows CI on
  [pull request 27](https://github.com/Arshyi/PhotoForge/pull/27), and this version is not
  published unless they pass.

**Not checked:**

- The installers' wizard pages and the administrator prompt: installs were run silently and already
  elevated.
- The SmartScreen warning: the tested files carried no downloaded-from-the-web mark.
- Feature checks on the installed copies: they were run on the portable executable.
- In these files: u2netp and the selfie model, cancelling Select subject, combining it with an
  earlier selection, and adjustments or hidden layers. Automated tests cover the last three.
- Select subject on animals or objects, and on any other computer.
- Two copies of the app open at once.
- PSD, EXR, SVG and TIFF through the native file dialogs; brush and lasso; workflows and batch;
  Windows scaling and the minimum window size; a second monitor; opening exports in third-party
  editors.

There is no project licence file. No neural model is bundled or downloaded. Known PSD, SVG, EXR
and DNG limits are documented in the repository; see the
[0.16.1 record](https://github.com/Arshyi/PhotoForge/blob/main/docs/release-0-16-1.md).

Built from `b7b27d7`; later commits before the tag change documentation and checksums, nothing that
is built into the app.
