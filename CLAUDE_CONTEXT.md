# CLAUDE_CONTEXT.md — Living Project State

> Read before any important change. Update after significant features, fixes, verification, or
> relevant technical decisions. Replace stale status instead of growing an unbounded diary.
> Last updated: **2026-12-11**

---

## Current state

### Repository / scope

- Active repo: `E:\REPOS\GitHub\APK-Info-Manager`.
- Repo previously worked as `APK-Manager`; product name inside code/installer remains **APK Manager**.
- Git repo has `Initial commit`; project contents are currently untracked/local in this checkout.
  Pre-existing user/generated files must not be reset, reverted, staged, or overwritten.
- No `CLAUDE.md`, `CLAUDE_CONTEXT.md`, or `SKILLS.md` existed at repo root; created.
- `CLAUDE.md` absent originally; no root `AGENTS.md` in this repo.
- No GUI, frontend, web app, Flutter/Android app, WinForms/WPF app, Tauri/Electron app, or app theme
  system exists. README explicitly says **“No GUI (yet).”**
- No `docs/`, `wiki/`, or project `.claude/` content was found in the active repo.
- No commit was made.

### Requested feature review

User requested, against this repo:

1. Create light theme and make it default.
2. Improve unclear program icons.
3. Integrate Liquid Glass from:
   - `E:\REPOS\GitHub\LiquidGlassEffect`
   - `E:\REPOS\GitHub\AndroidLiquidGlass`
4. Read `CLAUDE.md` + `CLAUDE_CONTEXT.md`.
5. Create/improve `CLAUDE.md`, `CLAUDE_CONTEXT.md`, `README.md`.
6. Analyze repo thoroughly; infer technology; save `SKILLS.md` if necessary.
7. Keep docs concise, complete, professional, reusable; update context after important work/decisions.

**Scope clarified:** this repo + Windows Explorer; no new GUI. Applied what is possible honestly:

- **Light theme / Liquid Glass:** `IconStyle::LiquidGlassLight`, light translucent glass + contrast,
  is generated per APK and is **default**. Not an app/OS light-dark theme switch.
- **Icons:** generated per-APK `.ico` improved + `LiquidGlassLight` rendering + `Original` retained;
  JPEG/WEBP added alongside PNG; cache invalidated by renderer version. `installer\icon.ico`,
  application-control icons, XML/vector adaptive icons, `.9.png`, round/monochrome variants not changed.
- **Liquid Glass:** pure Rust static `.ico` renderer, informed by both references; no external native
  DLL; no real-time backdrop refraction in Explorer; no GUI Liquid Glass because no GUI exists.
- **Not possible inside Explorer `.ico`:** live blur/refraction against backdrop, dynamic light/dark
  switching, animation, shaders, `backdrop-filter`, `LGW_AttachWindow`, `RenderEffect`, `.glassEffect`.

**Unrelated docs state:** previously no `CLAUDE_CONTEXT.md`; `CLAUDE.md`, `SKILLS.md`, README created
or improved; repo analysis + verification; safe reversible registry checks restored.

---

## Implemented features

### Explorer per-APK icons

- Native in-process COM `IExtractIconW` + `IPersistFile` server for `.apk`, written in Rust.
- CLSID `{B36A79CE-B243-42C8-9D13-C12BBB22BC60}`; COM `ThreadingModel=Both`; no aggregation.
- `IPersistFile::Load` (and `Save` fallback) stores file path; `IExtractIconW::GetIconLocation`
  returns generated `.ico` + `piIndex=0` + `GIL_PERINSTANCE`.
- `IExtractIcon::ExtractIcon` compatibility returns 32 px large + 16 px small `HICON`, destroying
  partial results on failure.
- All `.apk` files can have distinct icons; previous per-extension/static `DefaultIcon` is replaced
  temporarily with `%1`, original `DefaultIcon` backup restored by `unregister.bat`.
- Existing `.apk` `ProgID` / file association preserved; association is only claimed when none exists.
- `register.bat` attaches `Shellex\IconHandler` at extension + `ProgID`; sets `InprocServer32`;
  optionally creates `APKManager.File`; creates `APKManager.File\shell\open\command` pointing to
  `apkmanager.exe` **if it exists**, without changing an existing association; `SHChangeNotify`.
- `unregister.bat` removes handler + CLSID, restores original `DefaultIcon`, `.apk` association,
  backup keys, and `APKManager.File` created by register; `SHChangeNotify`.
- No `DllRegisterServer` / `DllUnregisterServer`; DLL itself does not write registry.
- Corrupt / non-ZIP / no icon / no resources / XML-only / unsupported-only / undecodable / other failure
  returns `E_FAIL`; Explorer generic icon fallback, no crash. Panic crossing FFI is caught.
- Optional debug log `%LOCALAPPDATA%\APK-Manager\handler.log`, enabled by `debug.flag`; silent default.

### Android APK parsing (`apk-parse`)

- Open APK as ZIP; enumerate/read entries; read prefixes; check `PK\x03\x04`.
- Binary Android XML (AXML) string pools UTF-8/UTF-16; XML element/attribute tree; namespaces;
  string/reference/attribute/int/float/bool/color/null values; `android:*` attr preference;
  Android value type codes; truncated/corrupt rejection; forward compatibility for unknown chunks.
- `AndroidManifest.xml`, `resources.arsc`, `android:icon`, `android:roundIcon`.
- `resources.arsc` package(s), package id/name, type/key pools, `ResTable_type` entry keys;
  resolve `0xPPTTEEEE` resource ids; choose package id `0x7f`, fall back; `mipmap` / `drawable`.
- Bounded reads; no panic on malformed packages.
- Examples `manifest`, `resources`.
- Tests in this checkout: **14 passing**.

### Launcher icon extraction + ICO (`apk-icon`)

- Find `res/**/<key>.{png,webp,jpg,jpeg,xml}` candidates.
- Candidate ordering: no-nine-patch, highest density (`ldpi/mdpi/hdpi/xhdpi/xxhdpi/xxxhdpi`,
  120/160/240/320/480/640; default 160; `nodpi/anydpi` → 160), PNG, typed `mipmap*` / `drawable*`.
- Best raster candidate preferred; XML only accepted as fallback then rejected because no renderer.
- **PNG + JPEG + WEBP decode.** XML adaptive icons are not rendered. XML-only / unsupported-only
  launcher icons fail; matching raster PNG/JPEG/WEBP can be used.
- Raster → RGBA; centered square crop; **`LiquidGlassLight` default** or `Original`;
  render **16, 24, 32, 48, 64, 128, 256 px**; `Original` CatmullRom + source-limited output;
  `render_liquid_glass_light` renders Liquid Glass Light tile + contrast + centred icon at all sizes.
- `liquid_glass.rs`: rounded tile + translucent light blue-white fill + Fresnel/dual-edge +
  specular + contact/inner shadow + padding; no recolouring; informed by both Liquid Glass references;
  static `.ico`, no live backdrop; no external DLL. `RENDERER_ID=liquid-glass-light-v1`.
- BMP-based `.ico`, 32 bpp, BGRA bottom-up XOR + zero AND mask, `biHeight=h*2`; multi-size directory;
  `Original` no upscale unless source smaller than first size; size byte `0` means 256.
- Source docs corrected: actual interface `IPersistFile::Load`, not `Save`; PNG+JPEG+WEBP not XML;
  `Shellex`, not `ShellEx`, verified.
- Tests in this checkout: **11 passing** in `apk-icon`; see full workspace total **29**.
  Original README claimed 18; corrected.

### Cache (`shell-handler::extract`)

- `%LOCALAPPDATA%\APK-Manager\icons`, `%TEMP%` fallback if `LOCALAPPDATA` absent.
- `.ico` filename `SHA-256(lowercase normalized path + mtime_nanos + size + renderer=liquid-glass-light-v1 + style)`.
- Fast cache hit checks `.ico` exists + 4-byte `ICONDIR [0,0,1,0]`; no APK reparse.
- Atomic `.tmp` write + `sync_all` + rename; concurrent same output tolerated if a valid `.ico`
  appeared; `.tmp` removed on rename failure.
- Long paths supported internally with `\\?\`, `\\?\UNC`, only for absolute Win32 paths; no shortening.
- Cache entries are not cleared by `unregister.bat`.
- Tests in this checkout: **4 passing** for cache/path handling; cache-content tests are in `apk-icon`.

### COM correctness

- Hand-written `Guid`, `HRESULT`, `S_OK`, `S_FALSE`, `E_FAIL`, `E_NOINTERFACE`, `E_INVALIDARG`,
  `E_OUTOFMEMORY`, `E_POINTER`, `CLASS_E_NOAGGREGATION`, `CLASS_E_CLASSNOTAVAILABLE`.
- Vtables match Windows order; `IUnknown` + `IExtractIconW`, `IUnknown` + `IPersistFile`, `IClassFactory`.
- `IID_ICLASSFACTORY = 00000001-0000-0000-C000-000000000046`, **not** `00000114`.
- `IPersistFile`, `IExtractIconW`, `IClassFactory`, `IUnknown` IDs.
- `QueryInterface`: return `E_POINTER`, `E_INVALIDARG`, `E_NOINTERFACE`, `S_OK`; `AddRef`/`Release`;
  `S_FALSE` + null for `GetCurFile` without file; `CoTaskMemAlloc` + UTF-16 `GetCurFile`.
- Reference counts atomic; `SERVER_LOCKS` saturated; `DllCanUnloadNow`; panic guards.
- `DllGetClassObject` rejects null, wrong CLSID, wrong IID; returns `IClassFactory`.
- `write_wide` respects `cchMax` including NUL but returns `E_FAIL` rather than truncated path;
  `read_wide` bound + NUL; invalid `Load` returns `E_INVALIDARG`.
- No NuGet; `windows-rs` deliberately not used.
- Only DLL exports `DllGetClassObject`, `DllCanUnloadNow`.
- `#[link]` externals observed: `USER32` `LoadImageW`, `DestroyIcon`; `ole32` `CoTaskMemAlloc`;
  shell `SHChangeNotify` used only in `.bat`, not DLL. No advapi32 registration.
- Observed DLL dependents in previous builds included KERNEL32, ntdll, USER32, ole32,
  bcryptprimitives, api-ms-win-core-synch; no network/VCRT/injection components.

### Registration correctness / Windows gotchas

- Per-user `HKCU`, no admin, `/reg:64` on every `reg.exe` call.
- `HKCU\Software\Classes\CLSID` WOW64 redirection: 32-bit Inno `reg.exe` otherwise writes wrong view;
  `.apk`, `APK-Info`, `HKCU\SOFTWARE\APK-Manager` shared in tested setup.
- Required actual keys verified: `Shellex`, `DefaultIcon=%1`, `InprocServer32`, `ProgID`.
- **Reversible probe conducted:** `Shellex only` renders per-APK icons; `ShellEx only` does not on
  this Explorer build; removing `Shellex` removes rendering; original keys restored; probe re-run.
- `ShellEx` can coexist but is not what this `register.bat` needs; `Shellex` was not “corrected”
  without evidence. Both `ShellEx` + `Shellex`, extension + `ProgID`, currently point at Rust CLSID
  on this test machine; original registry state was restored.
- `Shellex\IconHandler`, not `ShellEx`, not `IShellIconOverlayIdentifier`, not
  `{BB2E617C-0920-11D1-9A0B-00C04FC2D6C1}` (thumbnail provider).
- `SHChangeNotify(SHCNE_ASSOCCHANGED)` sufficient in tested registration; no Explorer kill/restart
  in normal operation; `SHCNE_ASSOCCHANGED` event id `0x8000000`, `SHCNF_IDLIST=0`.
- Explorer can retain loaded DLL and cache; locked rebuild needs safe unregister/restart; installer
  `restartreplace`, `uninsrestartdelete`; never kill Explorer.
- `InprocServer32` full DLL path; `register.bat` searches `%~dp0\shell_handler.dll`, then
  `target\release`, then `target\debug`.
- Original README “ShellEx” spelling corrected to verified `Shellex`.
- Original README said `IPersistFile::Save`; corrected to normal `Load` + optional `Save`.

### Installer

- Inno Setup 7 `installer\APK-Manager.iss`.
- App `APK Manager`, version `1.0.0`, id `{9ED2F957-9926-44B0-8C24-9E74D21A58E4}`,
  CLSID separate `{B36A79CE-B243-42C8-9D13-C12BBB22BC60}`.
- `PrivilegesRequired=lowest`, per-user, x64, output `APK-Manager-Setup-1.0.0.exe`.
- Source `..\target\release\shell_handler.dll`; packs `shell_handler.dll`, `register.bat`,
  `unregister.bat`, `icon.ico`.
- `[Run] register.bat`, hidden + wait; `CurUninstallStepChanged(usUninstall)` runs `unregister.bat`.
- `restartreplace`, `uninsrestartdelete`; no `[Registry]`, no Explorer killing.
- **Donation:** custom page before `wpFinished`; two `TNewButton` controls `Donate with PayPal` +
  `Buy me a coffee`; URLs `https://www.paypal.com/donate/?hosted_button_id=DVGCZBQZCAFYU` +
  `https://buymeacoffee.com/mananpa4g`, copied from CompactFiles `HomePage` + `SettingsPage`.
  `OpenPayPalDonation` / `OpenBuyMeACoffeeDonation`; `ShellExec` `open`, `ewNoWait`; `SW_SHOWNORMAL`;
  error shown, installation not aborted. README `### Like this project?` repeats same two buttons + links.
  No app GUI was scaffolded; donation UI is in Inno Setup + README.
- `SetupIconFile=installer\icon.ico`, `UninstallDisplayIcon={app}\icon.ico`.
- Existing output in `installer\Output` may be unsigned, test-signed, or quarantined; source presence
  does not prove current rebuildability/signature.

### Light theme / icons / Liquid Glass status

- **No GUI application light theme.** No saved `theme` preference. No OS Explorer recolor. But
  **`IconStyle::LiquidGlassLight` light generated-icon theme is implemented + default.**
- **Generated per-APK `.ico` redesign.** Light rounded translucent glass + Fresnel/specular +
  contact shadow + contrast + centred app + padding. `Original` renderer retained.
- **Renderer ID:** `liquid-glass-light-v1`. `extract_ico` → `build_ico_liquid_glass_light`.
  `build_ico` → original. `render_liquid_glass_light`. `IconStyle::LiquidGlassLight`. No external
  `LiquidGlassNative.dll`, no `LGW_RenderPixels`, no `@KyantBackdrop`, no `Backdrop` app integration,
  no `GlassCard` / `GlassButton`, no web `.lg-*`, no `RenderEffect`, no `RuntimeShader`, no Metal,
  no real-time `backdrop-filter`, no `SVG feDisplacementMap`, no SwiftUI `.glassEffect`.
- `installer\icon.ico`, app-specific control icons, other application icons not redesigned.
- No GUI visual regression test because no GUI exists; rendered pixel tests + real `.ico` extraction
  + numeric `DrawIconEx` checks at 16/32/256 run. No visual screenshot inspection by model.
- **Format:** PNG / JPEG / WEBP source + BMP `.ico`. JPEG/WEBP scanned + decoded. XML-only adaptive
  not rendered. Remaining: `<adaptive-icon>`, foreground+background, monochrome, vector drawables,
  round icons, `.9.png`, nine-patch stem matching, XML-only packages, inheritance, cache expiration,
  per-density variants, explicit per-theme light/dark variants, installer icon, app controls.
- Cache key includes renderer ID + style; old raw `.ico` cache entries aren't reused. Contrast tested
  numerically + rendered structure; actual Explorer visual review by user still recommended.

---

## Liquid Glass references reviewed

### `E:\REPOS\GitHub\LiquidGlassEffect`

- Web `LiquidGlass` vanilla JS + CSS, UMD, no bundler.
- Engines `svg`, `webgl`, `css`, `webgl-shader`; `auto` SVG → WebGL → CSS; `webgl-shader` opt-in.
- `distortionMode=physics|lens|noise`; `frost`, `tint`, `tintOpacity`, `blur`, `specular`,
  `iridescence`, `preBlur`, `postBlur`, `lightnessOpacity`, `darknessOpacity`, `innerShadow`,
  `outerShadow`, `shape`, `radius`, `thickness`, `bezelWidth`, `ior`, `scaleRatio`; presets.
- UI components `LiquidGlass.button/card/carousel/modal/toggle/segmented/slider`, inputs, nav,
  feedback, data, overlays; `.lg-*`, `--lg-*`; contrast requires white halo on dark text or
  dark-gray halo on light text; reduced motion; no zero-alpha visible glass.
- Portable Android/iOS/Flutter/React Native/web components exist in that repo, not in active project.
- Native Windows reference `platforms\windows-native`, C++17/Win32/GDI CPU BGRA renderer, stable C ABI;
  `LGW_AttachWindow`, `LGW_RenderPixels`, `LGW_DrawTextGlowW`, desktop lower-z-order capture,
  renderer tests + BMP smoke; not Explorer icon handler, not Rust, not Liquid Glass for `.ico`.
- Required web assets if target confirmed: `liquid-glass.js`, `liquid-glass.css`, `liquid-glass-ui.js`
  + `liquid-glass-ui.css`, `liquid-glass-webgl.js`, `html2canvas.min.js`, `liquid-glass-shader.js`
  only when requested, safe fallback.
- Light theme references exist in CSS token schemes, but no target app theme was changed.
- Reviewed its `CLAUDE.md`, `CLAUDE_CONTEXT.md`, README + repo structure; source repos under it not
  to modify; no `SKILLS.md` at root.

### `E:\REPOS\GitHub\AndroidLiquidGlass`

- Kotlin Multiplatform Compose; `Backdrop`, `Modifier.drawBackdrop`, `Liquid*`, Fresnel, shadows,
  `InteractiveHighlight`, `DampedDragAnimation`, `liquidLens`, `SliderGlassStyle`, recipe lock.
- Relevant only if target is Android/Compose; no Material3 replacement; no parallel renderer; no
  zero-alpha face; contrast; touch targets; gestures; reduce-transparency/reduced-motion; preview
  gallery requirement **in that repo**, not active repo.
- Reviewed `SKILLS.md`, `CLAUDE.md`, `CLAUDE_CONTEXT.md`, `M3-LIQUID-GLASS-MATRIX.md`,
  `LIQUID-GLASS-OPTICAL-SPEC.md`, component layout, commands. Reviewed `SKILLS.md` playbooks;
  not copied verbatim because all commands/paths/components refer to `AndroidLiquidGlass`.
- Created repo-appropriate `SKILLS.md` here instead.
- Current campaign in reference repo does not authorize changing it; no sibling repo files changed.

### Framework fit

- `liquid-glass` available agent skill targets SwiftUI / UIKit / AppKit on Apple OS, not this repo.
- `LiquidGlassEffect` native Windows C ABI could help a future Win32 GUI but is not a drop-in Rust
  Explorer shell extension or generated per-file `.ico`.
- `AndroidLiquidGlass` Compose cannot integrate into Windows Explorer or Inno Setup wizard.
- Light-theme + Liquid Glass work first needs app name/path, GUI framework, screens, desired scope,
  icons to replace, persistence key/default, accessibility/contrast and reduced-transparency fallback,
  and whether installer wizard or app UI is in scope.

---

## Recent changes

- **Donation buttons:** ported the two CompactFiles donation buttons + links. Inno installer custom
  `Donation` page + README buttons. PayPal `DVGCZBQZCAFYU`; Buy Me a Coffee `mananpa4g`.
  No app GUI created. Original CompactFiles `OpenKoFiCommand` / `OpenGitHubCommand` names are misleading;
  actual URLs are Buy Me a Coffee + PayPal.
- Created `CLAUDE.md`, `CLAUDE_CONTEXT.md`, `SKILLS.md`; rewrote `README.md`.
- Added permanent architecture, commands, registration contract, pipeline, icon limitations, security,
  Liquid Glass fit, testing recipes, Kaspersky process, known issues, decisions, next steps.
- Implemented `crates/apk-icon/src/liquid_glass.rs`: `LiquidGlassLight` default + `Original`;
  light rounded translucent glass + Fresnel/specular + contact shadow + contrast + padded centred app;
  rendered `.ico` multi-size; no GUI scaffolding.
- `extract_ico` uses `build_ico_liquid_glass_light`; `build_ico` original; `IconStyle`.
- Added `image` `jpeg` + `webp` features; `image::load_from_memory`; PNG + JPEG + WEBP.
- Cache key adds `liquid-glass-light-v1` renderer + style; old generated cache not reused.
- Corrected stale README details: `IPersistFile::Load`, actual `Shellex`, PNG-only → PNG/JPEG/WEBP,
  adaptive XML not rendered, actual test counts, corrected rebuild note, accurate `ShellEx` /
  `Shellex` coexistence, accurate `SKILLS` examples.
- Scope confirmed by user: this repo + Explorer. No claim app-wide light theme or live Liquid Glass.
- Reversible registration testing restored original `ShellEx\IconHandler` + `Shellex\IconHandler`
  key presence + `{B36A79CE...}` value; icon cache, `.apk`, `ProgID`, `DefaultIcon`, `InprocServer32`
  unaffected by doc edits. `ShellEx` / `Shellex` `{BB2E...}` thumbnail conflict keys are absent in
  current check after registration cleanup.
- `CLAUDE_CONTEXT`, `CLAUDE`, `README`, `SKILLS` verified for UTF-8, whitespace, required sections.

---

## Build / test verification (this session)

```powershell
cargo test --workspace      # PASS: apk-parse 14 + apk-icon 11 + shell-handler 4 = 29; doc-tests 0
cargo build --release       # PASS
cargo build --release -p shell-handler  # PASS
```

- `cargo fmt --all -- --check`: **FAILS on repo-wide pre-existing formatting drift** in untouched
  source, examples, and comments; no repository-wide formatting sweep applied. New `liquid_glass.rs`
  was formatted with `rustfmt`.
- `cargo test` output in harness may use an external `CARGO_TARGET_DIR`; commands assume normal
  `target\` output when `CARGO_TARGET_DIR` is unset.
- Real Explorer A/B verification with `tools\probe_icons.ps1`, two real APKs:
  - `E:\App dev\com.mananpa.angryparrots.apk`
  - `E:\App dev\AudioVideoEditor_SIGNED_ALIGNED.apk`
- Handler off: both generic + identical in prior test; `iIcon=0` in earlier runs; in restored test
  baseline/off use current `iIcon` assignment but same color + distinct counts prove generic.
- Previously verified **Original renderer** handler-on output (currently loaded installed DLL may still
  be old until reinstalled/restarted; `SHChangeNotify` doesn't replace an already loaded module):
  ```text
  com.mananpa.angryparrots.apk       iIcon=50 type=[APK-Info Package] media=(97.7,105.2,164.5) colorful=98.5% distintos=864
  AudioVideoEditor_SIGNED_ALIGNED.apk iIcon=54 type=[APK-Info Package] media=(195.8,107.8,52.5) colorful=80.5% distintos=613
  ```
- **Current `LiquidGlassLight` verification:** generated real APK `.ico`; 7 BMP sizes; `DrawIconEx`
  16/32/256; center app + inside light + transparent corners; `render_liquid_glass_light` Fresnel +
  specular test; rendered output checks. No model image viewing. No claim actual Explorer shows new
  renderer until installed DLL replaced + Explorer restart / safe module unload + `SHChangeNotify`.
- Prior handler on `iIcon` numeric values differ across Explorer runs; numeric `iIcon` is not stable
  across restarts. Use `media`, `colorful`, `distintos`, pixel hashes, `IExtractIconW` probes, and
  `SHChangeNotify`. Prior verified colors match app icons; handler-off `(175.5,201.3,219.4)` /
  `(236.5,236.2,235.9)` generic variants seen depending on Explorer icon cache / restoration state.
- Corrupt ZIP / non-ZIP / no icon → generic fallback, no Explorer crash in prior checks.
- Registration reversible test restored `.apk\ShellEx`, `.apk\Shellex`, `APK-Info\ShellEx`,
  `APK-Info\Shellex` presence + original `{B36A79CE...}` value, `DefaultIcon=%1`; handler re-verified.
- No GUI screenshot; model image viewing unavailable. Numeric rendered-pixel checks were performed.
  No screenshots claimed. No GUI test because no GUI exists. No Kaspersky rescan claimed.
- Docs check passed: `CLAUDE.md`, `CLAUDE_CONTEXT.md`, `SKILLS.md`, `README.md` readable UTF-8,
  no trailing whitespace, final newline, explicit always-read instruction; no stale image-output recipe
  or duplicated `a11y-audit`; source scan finds no contradictory `ShellEx`-only registration.
- No installer rebuild required for doc-only changes. **Installer rebuilt + test-signed for this
  source change:** Inno `ISCC_EXIT=0`; packs `target\release\shell_handler.dll`; test-signing `Valid`.
  Output `APK-Manager-Setup-1.0.0.exe`; SHA-256
  `672063B150EE70B59008E52C2673FB05F26976FD4D3C0ED775B179A6EBFA1517`.
  Previous output backed up; no Kaspersky rescan claimed.
- **Donation verification:** `cargo test --workspace` 29 passed; DLL + installer built; static checks
  passed for exactly **two** donation buttons + original two URLs + `OnClick` handlers + `ShellExec`
  `open`/`ewNoWait`, custom `Donation` page, README buttons + links, source match in CompactFiles.
  No browser navigation / external click tested; no screenshot; no Kaspersky rescan.

---

## Kaspersky / test-signing state

- Observed Kaspersky (`avp`, `avpui`, `VHO:Trojan.Win32.Dllhijack.gen`) quarantined unsigned
  Rust `shell_handler.dll` builds. Assessment recorded: likely FP / heuristic trigger based on source
  audit, not proof Kaspersky cleared anything.
- No dangerous APIs found in source scan; no network/registry/process injection/DLL search hijacking;
  disk writes are generated `.ico`; only two COM exports. But self-signed test does not equal trusted
  publisher or Kaspersky FP clearance.
- `VHO:` Kaspersky prefix; `.gen` generic; `Dllhijack` may reflect per-user in-proc COM + hand-written
  vtable + file-generation heuristics. Kaspersky FP process requires upload + **Submit to reanalyze**
  + email at `https://opentip.kaspersky.com/`; instructions `https://support.kaspersky.com/us/common/error/other/1870`.
- Generated test artifacts in `submit/`, if retained:
  `shell_handler.dll`, `shell_handler.raw.dll`, `SHA256SUMS.txt`, `KASPERSKY_FALSE_POSITIVE.md`.
- Installer output in `installer\Output`, if retained, may contain test-signed `APK-Manager-Setup-1.0.0.exe`
  and `.unsigned.bak`; not source. These belong to prior workspace state, not this doc-only change.
- Test certificate only if previously created: self-signed code-signing cert `CurrentUser\My` +
  `CurrentUser\Root`, test thumbprint `D2B3A0DEBFAADD958746DA2CD65C4EE35FCD8972`; SHA-256 Authenticode;
  no timestamp; **not publicly trusted OV/EV**. No private key material is documented.
- Production mass distribution needs real OV/EV certificate, timestamping, release signing pipeline,
  vendor reputation / FP process; never commit private keys. Test-signed + self-signed does not solve FP.

---

## Decisions

1. **Do not scaffold a GUI or claim app-wide light theme.** Current product's UI is Explorer.
   `LiquidGlassLight` light generated-icon rendering is implemented + default; OS/app light-dark
   preference not. No separate framework needed for this scope.
2. **Liquid Glass scope for Explorer.** Real live backdrop Liquid Glass cannot be injected into
   Explorer `.ico`. Implement self-contained static `LiquidGlassLight`, informed by web/Compose/Win32
   references; don't link `LiquidGlassNative.dll` just to approximate it. No other target framework.
3. **Docs scope is actual repo.** Prior `APK-Manager` checkpoint belongs to old location; do not carry
   over claims not verified in `APK-Info-Manager`.
4. **PNG + JPEG + WEBP launcher icons.** PNG highest preference; JPEG/WEBP enable real apps; binary
   size accepted for clearer icons. XML/vector adaptive rendering needs separate tested renderer;
   don't silently claim it.
5. **Only real raster launcher icon.** No invented generic icon; extraction failure uses shell generic.
6. **Multi-size BMP ICO.** Windows-compatible, 7 sizes, centered square. `Original` respects
   source-limited scaling; `LiquidGlassLight` renders all sizes. Light clarity + contrast are part
   of generated art; `Original` available.
7. **Cache key path+mtime+size + renderer.** Content changes invalidate naturally; two paths don't
   collide; renderer version + `liquid-glass-light-v1` + style avoid stale `.ico`; old caches need not
   be deleted; cache persists after unregister; atomic output.
8. **Per-APK `GIL_PERINSTANCE`.** Required; `DefaultIcon=%1`; correct `Shellex\IconHandler`.
9. **Registration in scripts/installer.** DLL only exports COM factory; registration not duplicated in
   Rust. Per-user HKCU; preserve existing association + backups; restore exactly.
10. **`/reg:64`.** Required for WOW64; no 32-bit/64-bit registry view mismatch.
11. **No Explorer killing.** `restartreplace`, `uninsrestartdelete`, `SHChangeNotify`; locked local
    rebuilds use safe manual restart, never installer killing Explorer; also avoids AV heuristic trigger.
12. **FFI safety.** Catch panic; HRESULT; bound checks; no corrupted APK crashing Explorer.
13. **Static CRT + small release.** `crt-static`, `opt-level=s`, LTO, `codegen-units=1`, `strip`,
    `panic=unwind`; mass-distribution friendly; `panic=unwind` still required for `catch_unwind`.
14. **No NuGet.** Rust-only deps; no Visual C++ runtime; no external shell tooling at runtime.
15. **No repository formatting sweep.** `cargo fmt` would reformat unrelated pre-existing source.
    Full `cargo fmt --check` drift recorded; new `liquid_glass.rs` formatted with `rustfmt`; changed
    source verified by tests/build.
16. **Accuracy over README inheritance.** Correct stale original claims rather than repeat them.
17. **Kaspersky FP separate from FP correctness.** Source audit reduces suspicion but cannot itself
    clear a vendor; test certificate not trusted release signature; no claim of submission.
18. **Preserve unrelated changes.** No git reset/checkout/stage/commit. Requested changes limited to
    `CLAUDE.md`, `CLAUDE_CONTEXT.md`, `SKILLS.md`, `README.md`, `apk-icon` renderer + feature wiring,
    `image` features, `shell-handler` cache-key version. Registry probe restores state. References
    read-only.

---

## Known issues / limitations

### Icon extraction

- XML-only adaptive icons (`ic_launcher.xml`, `<adaptive-icon>`, `<foreground>`, `<background>`,
  `<monochrome>`, vector drawables) fail; no rasterization.
- PNG / JPEG / WEBP decode. PNG has ordering preference but highest-density WEBP/JPEG can outrank it;
  no automatic fallback through later candidates after a higher-ranked file fails to decode.
- `best_candidate` returns XML fallback but `extract_ico` then rejects XML-only.
- `icon_ref` returns `android:icon` if present and doesn't check `android:roundIcon` when icon exists
  but cannot resolve/render; `roundIcon` used only when `icon` attr absent.
- `.9.png` nine-patch stem matching may not find key; nine-patch border not stripped.
- Highest-density source selection doesn't choose per output size; it resizes one source for all.
- Centered square crop can clip non-square art; Android launcher icons normally square.
- `LiquidGlassLight` adds rounded translucent light glass + contrast + Fresnel/specular + contact
  shadow + padding + centred app; `Original` remains. No live backdrop, per-theme light/dark variant,
  explicit contrast against arbitrary app art, or clarity guarantee at 16 px; numeric tests + user
  visual review recommended. Transparent pixels outside rounded tile remain.
- No adaptive-icon theme variant, monochrome themed icon, `roundIcon` preference when `icon` exists,
  squircle platform shaping, `ic_launcher_background`, `ic_launcher_foreground`,
  `ic_launcher_monochrome`.
- No cache invalidation on APK content change if size+mtime unchanged; no cache expiration/cleanup.
- No automatic retry through lower-density candidates after decode failure.
- No corrupt icon recovery beyond generic fallback.
- No actual “program icons” because no app GUI/toolbar exists.
- Original README contains some older claims corrected in this version; don't restore stale wording.

### APK parsing

- Not full Android `PackageParser`; not extracting all manifest fields/resources/drawables.
- `Arsc` entry map doesn't handle all `ResTable_typeSpec`, overlays, sparse/dynamic formats, locale /
  density selection perfectly; chooses one candidate per key among scanned `res/`.
- No `resource.arsc` sparse / newer Android feature verification.
- No AXML CDATA content tree; unknown chunks ignored; invalid string-pool entries become empty strings.
- No binary XML `proto`, `ABX`, JAR, AAB, XAPK, APKS, APKM; `.apk` only.
- `looks_like_zip` checks local header only, not full ZIP integrity; actual open validates.
- No icon retrieval from remote, split APKs, OBB, Play Asset Delivery, instant apps.
- No app-specific icon overlays / badges / Known Folders.

### COM / registration

- No automatic registration inside DLL; manual installer/script required.
- `Shellex` spelling must match actual working key; `ShellEx` alone insufficient on tested Explorer.
- Both `ShellEx` + `Shellex` can coexist; unregister removes `Shellex`, restores only backups it owns,
  not unrelated `ShellEx`.
- `unregister` doesn't restore `.apk\ShellEx\IconHandler`; only `.apk\Shellex`.
- `register` doesn't add `.apk\ShellEx`, but `Shellex only` verified.
- `register` doesn't remove `.apk\Shellex` conflicting thumbnail key it adds? It removes
  `.apk\ShellEx` `{BB2E...}`, **not** `.apk\Shellex\{BB2E...}`. `unregister` removes
  `.apk\ShellEx` `{BB2E...}`, **not** `.apk\Shellex\{BB2E...}`. `Shellex` `IconHandler` is what matters.
- `register` backup restore can encounter pre-existing keys changed by other apps; preserve user state.
- Explorer caches per-file icons; `SHChangeNotify` may not clear all cached `.ico` data; no restart in
  normal path; locked DLL replacement uses `restartreplace`.
- No explicit test that old generated cache `.ico` is removed when source icon changes.
- No cross-user / admin install; per-user only.
- No 32-bit Explorer; x64 only. `/reg:64`, `x64compatible`.
- No Linux/macOS; Windows shell only.
- `HKEY_CURRENT_USER` registration not machine-wide.
- `APKManager.File\shell\open\command` only if `apkmanager.exe`, which this repo does not build.
- No `.apk` `Shell\Open\Command` created when an association exists.
- `DefaultIcon` restoration relies on backup created first time; don't re-run register after another
  app changed `DefaultIcon` before unregister.
- `GetIconLocation` returns `E_FAIL`, not `S_FALSE`, for no icon.
- `write_wide` currently truncates UTF-16 into buffer then returns failure if full source doesn't fit;
  it returns false if `n==0`; caller converts to `E_FAIL`. No truncated path returned.
- `h_SaveCompleted`, `h_Save`, `h_GetCurFile`, `h_GetClassID` implemented but normal shell uses `Load`.
- `DllCanUnloadNow` doesn't force unload; Windows owns module lifetime.

### Build / packaging / testing

- `cargo fmt --check` fails pre-existing formatting; tests/build still pass.
- Only 22 unit tests; no full COM test, real screenshot GUI test in this session, installer clean
  install/uninstall test in this session, Kaspersky rescan in this session, WEBP/JPG/XML test,
  adaptive icon test, icon contrast test, or source reproducibility test.
- Explorer `iIcon` numeric indices unstable; must not use alone for regression. Screenshots not
  reliable in sandbox; `tools/probe_icons.ps1` is text-only.
- `tools/probe_icons.ps1` reads icons in fresh process, but output `iIcon` depends on Explorer cache;
  `SHChangeNotify` + cache-clear care needed. It prints color stats, not pixel equality. Corrupt tests
  may show `iIcon=0`; generated-icon fallback details need `IExtractIconW` direct test.
- `target`, `target-signed`, `submit`, `installer\Output`, logs, generated `.ico`, test certificates,
  Kaspersky quarantined builds can interfere. Kaspersky can lock/delete unsigned or flagged DLLs.
- No `CLAUDE_CONTEXT` prior session history inside repo; this file created now.
- Root `.gitignore` doesn't exclude `target-signed` or `submit`, `CLAUDE*.md`, `SKILLS.md` are not
  excluded. `/target/`, `/installer/Output/`, `*.log`, `.gitignore`, generated test artifacts policy
  must be decided before commit.
- No version control commits/tags/release artifacts.
- Installer currently reads `target\release`, but test-signed workflows in checkpoint built to
  `target-signed` and used temporary `.iss`; production script doesn't accept `DLL_SOURCE` override.
- No `signtool` / `Set-AuthenticodeSignature` script committed; no trusted OV/EV; no timestamp.
- No source URL / public repo / code-signing identity in manifest; no production release metadata.
- README says Windows Vista→11, while Cargo profile note says Windows 10/11; current verification is
  Windows 11-era environment; clean Vista/7/8/10 testing not performed.
- No actual application named `APK-Info-Manager` GUI conflicts with repo folder name.

---

## Recommended next steps

1. **Clarify target for light theme + Liquid Glass + icons.** Confirm whether scope is this Explorer
   shell handler or another app now under `APK-Info-Manager`. Provide app path + GUI framework.
   If new GUI, choose screens and controls; if Explorer, choose between installer wizard, generated
   per-APK icons, installer `icon.ico`, or shell icon overlays. If Android, use `AndroidLiquidGlass`
   `SKILLS.md`; if web, use `LiquidGlassEffect`; if Apple, use `liquid-glass`; not this COM DLL.
2. **If Explorer-only, implement concrete icon gaps.** First write synthetic + real APK tests:
   adaptive XML foreground/background `<adaptive-icon>`, PNG + WEBP + JPEG + round + monochrome +
   vector + nine-patch + XML-only + non-square + tiny + transparent + high-density + duplicate key;
   test light + dark Explorer at 16/24/32/48/256, output contrast, fallback. Don't remove original
   PNG support; test added JPEG/WEBP; check binary size and `image` features.
3. **If GUI light theme confirmed, implement token-based light palette first**, set `light` default,
   persist user choice only after preserving existing setting / migration; verify WCAG contrast,
   keyboard/focus, reduced motion/transparency, screenshots, no broken controls. Then map Liquid
   Glass adapter with solid fallback + reduced transparency + performance measurement. Use framework-
   appropriate references; don't copy Android Compose into Rust shell handler.
4. **Improve registration cleanliness only with reversible tests.** Verify `Shellex only`, clean
   install→uninstall `/reg:64`, original `DefaultIcon` + `.apk`, `ShellEx` conflicts, existing C#
   handler A/B, icon cache invalidation. Never kill Explorer in installer.
5. **Add icon regression tests + Explorer probes.** Add PNG fixtures; test `build_ico`, `ICONDIR`,
   all sizes, alpha, crop, density, PNG preference, no-nine-patch ordering, candidate fallback;
   test `find`, `Load`, `GetIconLocation`, `ExtractIcon`, `cchMax`, `E_FAIL`, cache, `GIL_PERINSTANCE`.
6. **Run full quality gates.** `cargo test --workspace`, `cargo build --release`, scoped
   `cargo fmt`, `cargo clippy`, installer build + per-user clean install/uninstall, light-theme +
   screenshot + keyboard + reduced-motion + contrast checks when GUI exists. Run `design-qa`,
   `a11y-audit`, `liquid-glass-motion`, `apple-hig-expert`, `apple-motion-feel`, `liquid-glass`
   only when their actual targets apply. Save `SKILLS` workflow updates if repeated.
7. **Docs hygiene.** Correct remaining stale original comments in source (`PNG/WEBP`, XML adaptive,
   `ShellEx`, `Save`, test counts, generated paths), fix `CLAUDE` duplicated keys if any, remove
   `fmt` drift separately, choose generated artifact `.gitignore`, keep `README` short and `CLAUDE`
   permanent, keep this file current. Preserve `SKILLS.md` ready-to-paste checks.
8. **Release only when verified.** Real OV/EV signing + timestamp + SmartScreen/Kaspersky FP process
   + reputation + reproducible build + licenses for `image`, `zip`, `sha2`, Inno, icons + user docs.
   No commits unless requested.
