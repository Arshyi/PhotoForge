# PhotoForge 0.16.1 — release record

0.16.1 is `main` since 0.16.0: [#24](https://github.com/Arshyi/PhotoForge/pull/24) (Select
subject), [#25](https://github.com/Arshyi/PhotoForge/pull/25) (memory of a tiled render) and
[#26](https://github.com/Arshyi/PhotoForge/pull/26) (Select subject on more photographs). The
version change and these documents are
[#27](https://github.com/Arshyi/PhotoForge/pull/27). Notes for users:
[release-notes-0-16-1.md](release-notes-0-16-1.md).

The tag and the GitHub pre-release are made after #27 is merged; this page was written before
that.

## Files, built from `b7b27d7`, 2026-12-31

`npm run tauri -- build -- --locked --offline` finished with exit 0 (`C:\PFBuild\target-d`).
Copies are in the ignored `release/0.16.1/`.

| Artifact | SHA-256 | Bytes | Authenticode |
| --- | --- | --- | --- |
| `PhotoForge_0.16.1_x64_en-US.msi` | `aaab7de7acccbaffc50c1c66e470fc428e7aa24f94f53729867f570e3031f69c` | 21,757,952 | NotSigned |
| `PhotoForge_0.16.1_x64-setup.exe` (NSIS, per user) | `5e86e10d811daff5835a5624a1a47ea5fc39e8f112aafc70ee21260ec8eea2a0` | 14,744,416 | NotSigned |
| `PhotoForge_0.16.1_x64-portable.zip` | `e6ba4c7f0e65b2005994839a213a197a6a8a699ee368961affe01f574ca4fb82` | 21,347,443 | NotSigned |
| `photoforge.exe` (build output, bundle tag `UNK`; the portable executable) | `28f5672613babb79b965db316833286ba6e821ac828f78c7083f2798a5efe9fb` | 67,313,664 | NotSigned |

`tools/validate/check_msi.ps1`: `pass`, version 0.16.1, product code
`{BB5A2876-84A8-412B-BF3C-1709CBACA11F}`, scope `perMachine`, `ProgramFiles64Folder`, two machine
registry entries, legacy migration "explicit uninstall required through 0.15.1".

## Tests of the source

* `b7b27d7` differs from `main` at `79a62f3` only in the version number. The files of `79a62f3`
  are those that passed all five hosted Windows jobs on #26
  ([run 52831292240](https://github.com/Arshyi/PhotoForge/actions/runs/52831292240)).
* The hosted run on #27's final commit gates the merge; see the pull request. An earlier run on
  `b7b27d7` itself was replaced when these documents were pushed, after its frontend job had passed.
* The Rust gates and frontend tests were not run on this computer for this version.

## Windows Sandbox test of these files, before publication

A clean, temporary Windows 11 account with 8 GB, driven by scripts. The same bytes as above. As at
0.16.0, the Sandbox's registry named an older WebView2 (159.0.4402.72) than the files it shares
with the host (159.0.4402.78); the two entries were corrected inside the throwaway Sandbox. The
host was not changed.

| Check | Result |
| --- | --- |
| `nsis_lifecycle.ps1` Preflight, Install, Uninstall, as a non-administrator (`runas /trustlevel`) | pass |
| NSIS default install (`/S`), launch from the Start menu, close, uninstall | pass; only `%LOCALAPPDATA%\PhotoForge\diagnostics` remains |
| NSIS 0.16.1 run over an installed 0.16.0 | one entry, now 0.16.1; executable equals the 0.16.1 NSIS payload; launches and uninstalls |
| `msi_lifecycle.ps1` install, launch from the Desktop shortcut, close, uninstall (elevated) | pass; installed executable equals the build with the `MSI` tag |
| MSI 0.16.1 run over MSI 0.16.0 | exit 0; one entry, 0.16.1; executable replaced; launches and uninstalls |
| Portable ZIP: extract, launch, close | pass |
| Export with *High JPEG* / *Maximum compression* / *Lossless*, suggested and typed names | JPEG / WebP / PNG in all six |
| Crash recovery: kill after one autosave, edit another picture for three autosaves, restart, *Recover* | first snapshot kept; document named `second.png` |
| Workspace settings: export with a typed name, import an edited copy, restart | 915-byte `.json` written; imported layout present after restart |
| Real mouse: drag the bottom layer above the top one, then one Undo | reordered, then restored |
| Choose another picture over unsaved work | the discard question appeared; the layers were kept |
| F5, after Ctrl+Shift+N showed that keys were reaching the page | layers kept |

What is new in 0.16.1:

| Steps | 0.16.0 | 0.16.1 files |
| --- | --- | --- |
| Add MODNet from the interface, *Select subject* on a 2798 × 4198 portrait, *Save active*, export the mask | cannot run a selection model | 62.7% average coverage, 8,540,054 pixels, about 4 s; mask byte for byte the one made on the host; peak 608 MB |
| Open a 4096 × 4800 picture | peak 531 MB | peak 328 MB |
| One Magic wand click on it (both select 14,745,600 pixels) | peak 3,085 MB | peak 880 MB |
| `realesr-general-x4v3` added by 0.16.0, then run on a 210 × 184 picture | added | still listed; 840 × 736 result identical to the host's 0.16.0 export (mean difference 0.000, largest 0) |
| Open the model list after 0.16.1 added MODNet | both entries listed; the upscaler is still runnable | |

Memory is the peak working set of PhotoForge's own process (WebView2's processes not counted). The
4096 × 4800 picture was drawn by the test script: a rectangle on a plain background.

Three steps failed on the first pass and passed on a rerun in the same Sandbox. None of the three
was a fault in the application: one export profile list did not open (as happened once at 0.15.4),
and the new script recognised neither the mask's Save dialog, which hides the `.png` ending, nor
that *Magic wand* is a toggle button.

Not covered: the installers' wizard pages and the UAC consent prompt, SmartScreen, feature checks on
the installed copies, u2netp and the selfie model in these files, cancelling Select subject or
combining it with an earlier selection, adjustments and hidden layers under it, two copies of the
app at once, Windows scaling, a second monitor, PSD / EXR / SVG / TIFF through the native dialogs,
brush and lasso, workflows and batch, and opening exports in third-party editors.

## Still open

* Inpainting models can be installed but not run.
* No model's result has been compared with another runtime's.
* The project has no licence file and no code-signing identity.
