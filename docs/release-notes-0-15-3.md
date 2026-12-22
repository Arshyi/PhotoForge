# PhotoForge 0.15.3 — release notes

PhotoForge 0.15.3 is an unsigned Windows pre-release that fixes four problems found in 0.15.2.
**Installing and the four fixes were tested on these files; much else was not. Read "What was and
was not checked" before relying on it.**

## Fixed since 0.15.2

- **An export name you type keeps the profile's format.** With *High JPEG* or *Maximum
  compression*, the Save dialog preselected *PNG image*, so a name typed without an extension was
  saved as a PNG.
- **A crashed session's unsaved work is no longer deleted by the next one.** Editing something else
  without recovering first could remove it within minutes.
- **A recovered document keeps its name** instead of taking the recovery file's.
- **Workspace settings: *Export layouts & shortcuts* writes the file**, through the Save dialog. In
  0.15.2 it wrote nothing.

## Known problem

- After you recover or discard a crashed session's newest autosave, its older autosaves can still be
  offered at a later start. 0.15.2 does the same.

## Installers

- **Portable ZIP**: the executable, a short read-me and third-party notices. Nothing is installed.
- **`*-setup.exe` (NSIS)**: installs for the current user. It upgrades 0.15.2.
- **MSI**: installs for all users under `Program Files` (administrator consent), upgrades the 0.15.2
  MSI and refuses downgrades. **Remove an MSI of 0.15.1 or earlier first**; this one refuses to
  upgrade over it.

WebView2 is required. All files are **unsigned**, so Windows SmartScreen can warn. Verify the
downloads against the attached `SHA256SUMS.txt`.

## What was and was not checked

Checked on these files, in Windows Sandbox (a clean, temporary copy of Windows 11):

- **NSIS setup:** installs, opens from the Start menu and uninstalls; only a `diagnostics` folder
  stays in `%LOCALAPPDATA%\PhotoForge`. Run over an installed 0.15.2, it upgrades it to 0.15.3.
- **MSI:** installs to `Program Files`, opens from its Desktop shortcut and uninstalls. Run over the
  0.15.2 MSI, it leaves one entry, 0.15.3.
- **Portable ZIP:** extracts, opens and closes.
- **In the portable executable:**
  - exports with *High JPEG*, *Maximum compression* and *Lossless*, with the suggested name and with
    a typed one, were JPEG, WebP and PNG;
  - a killed session's autosave survived three autosaves of other work, and the recovered document
    had its own name;
  - exporting the workspace settings wrote the file, and an edited copy imported and was still
    there after a restart;
  - dragging a layer reorders it and one Undo restores it; choosing another picture over unsaved
    work asks first, and *Keep working* keeps the work; F5 keeps the document.

Also checked:

- Hosted Windows CI: all five jobs passed on the source these files were built from
  ([run 51176231995](https://github.com/Arshyi/PhotoForge/actions/runs/51176231995)).
- The MSI's policy tables pass, and the program it installs matches the build.
- On an **earlier 0.15.2 build only**: Windows scaling 125 / 150 / 175 %, the 760 x 560 minimum
  window, clipboard copy and paste, rectangle selection with invert/undo/redo, mask from
  selection, and project save/open through the real file dialogs.

**Not checked:**

- The installers' wizard pages and the administrator prompt: installs were run silently and
  already elevated.
- The SmartScreen warning: the tested files carried no downloaded-from-the-web mark.
- Feature checks on the installed copies: they were run on the portable executable.
- Two copies of the app open at once (unit tests only).
- The 0.15.2 checks listed above have not been repeated on these files.
- PSD, EXR, SVG and TIFF through the native file dialogs; brush and lasso; workflows and batch;
  200 % scaling; a second monitor; opening exports in third-party editors.

There is no project licence file. No neural model is bundled or downloaded. Known PSD, SVG, EXR
and DNG limits are documented in the repository; see the
[0.15.3 record](https://github.com/Arshyi/PhotoForge/blob/main/docs/release-0-15-3.md).

Built from `813c9f8`; the tagged commit after it changes documentation and checksums only.
