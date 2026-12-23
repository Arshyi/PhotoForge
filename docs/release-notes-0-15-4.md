# PhotoForge 0.15.4 — release notes

PhotoForge 0.15.4 is an unsigned Windows pre-release. **Installing, the autosave fix and the DNG
change were tested; much else was not. Read "What was and was not checked" before relying on it.**

## Fixed since 0.15.3

- **Older autosaves no longer come back.** After you recover and save, or discard, a crashed
  session's newest autosave, the older autosaves of that document are no longer offered at a later
  start. Autosaves written by 0.15.3 or earlier do not say which document they hold, so those are
  still removed one at a time. Another document's autosave is still offered, on purpose.
- **Some DNG files open with the right black level.** A DNG that declares no black level but marks
  masked (optically black) pixels now has the level measured from them. Before, it was developed
  with a black level of zero and came out washed out with a colour cast. Files that declare a black
  level develop as before. This was tried on an edited copy of a Canon DNG, not on a file straight
  from a camera that needs it.

## Also changed

- Importing and removing models is stricter: names that differ only in letter case or that Windows
  reserves are refused, the installed copy is checked again, and a failed step leaves nothing
  half done. PhotoForge still includes no model and does not yet run one from the interface.

## Installers

- **Portable ZIP**: the executable, a short read-me and third-party notices. Nothing is installed.
- **`*-setup.exe` (NSIS)**: installs for the current user. It upgrades 0.15.3.
- **MSI**: installs for all users under `Program Files` (administrator consent), upgrades the 0.15.3
  MSI and refuses downgrades. **Remove an MSI of 0.15.1 or earlier first**; this one refuses to
  upgrade over it.

WebView2 is required. All files are **unsigned**, so Windows SmartScreen can warn. Verify the
downloads against the attached `SHA256SUMS.txt`.

## What was and was not checked

Checked on these files, in Windows Sandbox (a clean, temporary copy of Windows 11):

- **NSIS setup:** installs, opens from the Start menu and uninstalls; only a `diagnostics` folder
  stays in `%LOCALAPPDATA%\PhotoForge`. Run over an installed 0.15.3, it upgrades it to 0.15.4.
- **MSI:** installs to `Program Files`, opens from its Desktop shortcut and uninstalls. Run over the
  0.15.3 MSI, it leaves one entry, 0.15.4.
- **Portable ZIP:** extracts, opens and closes.
- **In the portable executable:**
  - after a killed session, *Discard* and *Recover* then *Save project* no longer bring back the
    older autosaves that 0.15.3 offers in the same steps;
  - exports with *High JPEG*, *Maximum compression* and *Lossless*, with the suggested name and with
    a typed one, were JPEG, WebP and PNG;
  - a killed session's autosave survived three autosaves of other work, and the recovered document
    had its own name;
  - exporting the workspace settings wrote the file, and an edited copy imported and was still
    there after a restart;
  - dragging a layer reorders it and one Undo restores it; choosing another picture over unsaved
    work asks first and keeps the work if you say so; F5 keeps the document.

Checked outside the Sandbox:

- The built executable, on an isolated profile: the edited DNG exported almost the same as the
  original file (average difference 0.13 of 255). 0.15.3 differed by 72.
- Rust tests including the real camera files (2,051), frontend tests (1,429), type checks and
  tooling tests passed.
- The MSI's policy tables pass, and the program it installs matches the build.
- Hosted Windows CI: all five jobs passed on the source these files were built from
  ([run 51233952345](https://github.com/Arshyi/PhotoForge/actions/runs/51233952345)).

**Not checked:**

- The installers' wizard pages and the administrator prompt: installs were run silently and
  already elevated.
- The SmartScreen warning: the tested files carried no downloaded-from-the-web mark.
- Feature checks on the installed copies: they were run on the portable executable.
- The model store changes in the built app (automated tests only).
- Two copies of the app open at once.
- PSD, EXR, SVG and TIFF through the native file dialogs; brush and lasso; workflows and batch;
  Windows scaling and the minimum window size; a second monitor; opening exports in third-party
  editors.

There is no project licence file. No neural model is bundled or downloaded. Known PSD, SVG, EXR
and DNG limits are documented in the repository; see the
[0.15.4 record](https://github.com/Arshyi/PhotoForge/blob/main/docs/release-0-15-4.md).

Built from `7243218`; later commits before the tag change documentation and checksums only.
