# CLAUDE.md — APK Manager (APK-Info-Manager)

> Permanent project reference for future Claude sessions.
> **ALWAYS read `CLAUDE_CONTEXT.md` before making any important change.**
> Update `CLAUDE_CONTEXT.md` after significant features, fixes, verification, or technical decisions.

---

## Project

**Repository:** `E:\REPOS\GitHub\APK-Info-Manager`
**Product name in code/installer:** `APK Manager`
**Crate workspace version:** `0.1.0`
**Installer version:** `1.0.0`
**Platform:** Windows x64
**License:** MIT

The project makes Windows Explorer show **the real application icon for each `.apk` file** instead of one
generic icon for every APK. It is a native in-process COM shell extension plus an Inno Setup installer.
There is **no GUI yet**; Explorer is the user interface. There is no OS/app light-dark theme switch,
application chrome, or GUI icon redesign. Generated per-APK icons now use **`LiquidGlassLight`** by
default (light translucent rounded glass, Fresnel/specular rim, contact shadow, contrast, centred
app icon); `Original` raw extraction remains available. `LiquidGlassLight` is **static per-file art**,
not real-time Liquid Glass backdrop refraction inside Explorer.

Do not invent a GUI or attach another desktop/web framework unless the requested target application
and scope are confirmed. The external references `E:\REPOS\GitHub\LiquidGlassEffect` and
`E:\REPOS\GitHub\AndroidLiquidGlass` contain Liquid Glass implementations for other stacks; they are
reference material, not current dependencies.

---

## Technology

| Layer | Technology |
|---|---|
| Language | Rust 2021 |
| Build | Cargo workspace, MSVC target `x86_64-pc-windows-msvc` |
| Shell interface | Hand-written `#[repr(C)]` COM vtables: `IPersistFile`, `IExtractIconW`, `IClassFactory`, `IUnknown` |
| Shell event | `SHChangeNotify(SHCNE_ASSOCCHANGED, ...)` |
| Registration | Per-user `HKCU`; `register.bat` / `unregister.bat`; Inno Setup |
| CRT | `crt-static`, no Visual C++ runtime dependency |
| ZIP | `zip` 2.x, default-features off, `deflate` |
| APK resources | Pure Rust Android AXML, `resources.arsc`, resource resolution |
| Images | `image` 0.25 PNG + JPEG + WEBP; output is a BMP-based multi-size `.ico`; `LiquidGlassLight` renderer |
| Hashing | `sha2`, default-features off, cache key `SHA-256(path + mtime + size)` |
| Installer | Inno Setup 7 |
| Frontend | None |
| NuGet / external runtime packages | None |

COM CLSID: `{B36A79CE-B243-42C8-9D13-C12BBB22BC60}`
Legacy C# handler CLSID observed for A/B only: `{354E8DCE-430C-4481-9629-9271DA575BFA}`

DLL exports: **only** `DllGetClassObject`, `DllCanUnloadNow`.
Registration is deliberately **not** implemented inside the DLL.

---

## Folder structure

```text
APK-Info-Manager/
├── .cargo/config.toml          # +crt-static on x86_64-pc-windows-msvc
├── Cargo.toml                  # workspace + release profile
├── Cargo.lock
├── CLAUDE.md                   # permanent project reference
├── CLAUDE_CONTEXT.md           # living development state; read first
├── SKILLS.md                   # repeatable verification/workflows
├── README.md                   # user-facing documentation
├── register.bat                # per-user shell registration; source of truth
├── unregister.bat              # reversible shell registration removal/restoration
├── crates/
│   ├── apk-parse/              # APK ZIP + AndroidManifest AXML + resources.arsc
│   │   ├── src/lib.rs
│   │   ├── src/axml.rs
│   │   ├── src/arsc.rs
│   │   └── examples/
│   ├── apk-icon/               # launcher icon selection + PNG decode + multi-size ICO
│   │   ├── src/lib.rs
│   │   └── examples/extract.rs
│   └── shell-handler/          # COM server + cache + Explorer IPC
│       ├── src/com.rs          # GUIDs, HRESULT, vtables, COM helpers
│       ├── src/extract.rs      # cache + atomic `.tmp` + rename
│       ├── src/lib.rs          # handler + class factory + exports
│       └── Cargo.toml
├── installer/
│   ├── APK-Manager.iss         # Inno Setup 7
│   ├── icon.ico
│   └── Output/
├── tools/probe_icons.ps1       # text-only Explorer icon verification
├── target/                     # generated Cargo output
├── target-signed/              # local test-signed/build output, if present
└── submit/                     # generated test artifacts / FP evidence, if present
```

`submit/`, `target-signed/`, generated `.ico`, `.dll`, `.exe`, `*.log`, and `installer/Output/`
artifacts are not source documentation. `.gitignore` currently excludes `/target/`, not every
generated test directory.

---

## Core pipeline

```text
Explorer .apk
  → IPersistFile::Load(path)                    (Save also stores a path if called)
  → IExtractIconW::GetIconLocation(...)
  → apk_parse::Apk::open
  → read AndroidManifest.xml (binary AXML)
  → read application android:icon / android:roundIcon resource id
  → read resources.arsc and resolve type + key
  → scan matching res/**/<key>.{png,webp,jpg,jpeg,xml}
  → prefer PNG, highest density, non-nine-patch, typed directory
  → decode PNG / JPEG / WEBP
  → centered square crop + render LiquidGlassLight [default] / Original to 16/24/32/48/64/128/256 px
  → write BMP-based ICO
  → return %LOCALAPPDATA%\APK-Manager\icons\<sha256>.ico
  → GIL_PERINSTANCE; Explorer keeps per-file icons
```

**Fallback:** corrupt/non-APK/no icon/undecodable/unsupported-only/XML-only resources return `E_FAIL`;
Explorer shows its normal generic `.apk` icon. A panic at the FFI boundary is caught and converted to
`E_FAIL`. Cache writes are atomic `.tmp` + rename. Failed extraction removes `.tmp`.
On cache hits, no APK reparse is needed.

### Current icon limitations

- Android adaptive icons (`<adaptive-icon>` XML) are **not rasterized**; XML-only launcher icons fail.
  An available matching PNG / JPEG / WEBP raster is required.
- PNG / JPEG / WEBP decode; no automatic retry through every lower-ranked candidate after a corrupt
  highest-ranked raster; no recolouring or invented icon.
- `.9.png`, round-icon-only, adaptive-XML-only, `<monochrome>`, `<background>` / `<foreground>`
  composition, vector drawables, Android drawable inheritance, and per-density output variants need
  separate support.
- `LiquidGlassLight` adds light glass styling + contrast **inside** a static `.ico`, not real-time
  backdrop blur/refraction/Fresnel against Explorer content. No separate light + dark app theme.
- One generated `.ico` is returned per APK; no shell overlay, thumbnail provider, or theme variant.
- Per-APK icons depend on `DefaultIcon=%1`, `Shellex\IconHandler`, `IconHandler`, and `GIL_PERINSTANCE`
  all remaining intact. `Shellex` (not `ShellEx`) was verified as sufficient with this Explorer build.

---

## Shell registration contract

Run `register.bat`; do not duplicate registry logic in the DLL or installer.

Per-user keys (64-bit registry view):

```text
HKCU\SOFTWARE\Classes\CLSID\{B36A79CE-B243-42C8-9D13-C12BBB22BC60}
HKCU\SOFTWARE\Classes\CLSID\{B36A79CE-B243-42C8-9D13-C12BBB22BC60}\InprocServer32
  (Default)     = full path to shell_handler.dll
  ThreadingModel = Both

HKCU\SOFTWARE\Classes\.apk\Shellex\IconHandler      (Default) = CLSID
HKCU\SOFTWARE\Classes\.apk\ShellEx\IconHandler      (Default) = CLSID   [some systems/preexisting entries]

HKCU\SOFTWARE\Classes\<ProgID>\Shellex\IconHandler  (Default) = CLSID
HKCU\SOFTWARE\Classes\<ProgID>\ShellEx\IconHandler  (Default) = CLSID   [some systems/preexisting entries]
HKCU\SOFTWARE\Classes\<ProgID>\DefaultIcon          (Default) = %1
```

Actual required keys verified on this repo's Explorer setup:

```text
.apk\Shellex\IconHandler
<ProgID>\Shellex\IconHandler
<ProgID>\DefaultIcon = %1
InprocServer32 = shell_handler.dll
```

Rules:

- Existing `.apk` association / `ProgID` must not be changed. `register.bat` reuses
  `HKCU\SOFTWARE\Classes\.apk` `(Default)` and only claims `APKManager.File` when no association exists.
- Backups `BackupAPKAssoc`, `BackupDefaultIcon`, original `.apk`, `DefaultIcon`, and created
  `APKManager.File` are stored only on first registration; `unregister.bat` restores/removes them.
- `DefaultIcon=%1` is required. A static `.apk` icon or `.ico` `DefaultIcon` prevents `IExtractIconW`.
- `Shellex\IconHandler`, **not** `IShellIconOverlayIdentifier`.
- Do **not** register `{BB2E617C-0920-11D1-9A0B-00C04FC2D6C1}` (thumbnail category) as `IconHandler`.
- **Every `reg.exe` call needs `/reg:64`.**
  `HKCU\Software\Classes\CLSID` is WOW64-redirected; Inno Setup is 32-bit in the tested setup.
  Shared keys also receive `/reg:64`; it is harmless there.
- `Shellex\IconHandler` registration itself + `SHChangeNotify`; no reboot or Explorer restart in the
  normal register/unregister path.
- No `DllRegisterServer` / `DllUnregisterServer`; `register.bat` / `unregister.bat` are source of truth.

---

## Build, test, verify, install

Run on Windows PowerShell from repository root.

```powershell
# format check (repo currently has pre-existing formatting drift)
cargo fmt --all -- --check

# full test suite
cargo test --workspace

# focused tests
cargo test -p apk-parse
cargo test -p apk-icon
cargo test -p shell-handler

# release builds
cargo build --release
cargo build --release -p shell-handler

# DLL for manual registration/dev
# output target\release\shell_handler.dll when CARGO_TARGET_DIR is unset
.\register.bat
.\unregister.bat
```

```powershell
# verify two real APKs, handler off vs on
.\unregister.bat
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\probe_icons.ps1 `
  -Path 'E:\App dev\com.mananpa.angryparrots.apk,E:\App dev\AudioVideoEditor_SIGNED_ALIGNED.apk'

.\register.bat
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\probe_icons.ps1 `
  -Path 'E:\App dev\com.mananpa.angryparrots.apk,E:\App dev\AudioVideoEditor_SIGNED_ALIGNED.apk'
```

```powershell
# installer (Inno Setup 7; build shell_handler.dll to target\release first,
# or temporarily point [Files] Source at the desired already-signed DLL)
& 'C:\Program Files\Inno Setup 7\ISCC.exe' .\installer\APK-Manager.iss

# run per-user installer
& .\installer\Output\APK-Manager-Setup-1.0.0.exe
```

Installer rules:

- `PrivilegesRequired=lowest`, no administrator, per-user.
- `restartreplace` on `shell_handler.dll`; `uninsrestartdelete` for uninstall; **never kill Explorer**.
- `[Run] register.bat`; `CurUninstallStepChanged(usUninstall)` runs `unregister.bat`.
- Inno Setup source currently reads `..\target\release\shell_handler.dll`.
- No `[Registry]`; registration must not diverge between two sources.
- **Donation page** inserted before `wpFinished`, titled `Support APK Manager`, with exactly two buttons:
  `Donate with PayPal` → `https://www.paypal.com/donate/?hosted_button_id=DVGCZBQZCAFYU`;
  `Buy me a coffee` → `https://buymeacoffee.com/mananpa4g`.
  Buttons call `ShellExec('open', url, '', '', SW_SHOWNORMAL, ewNoWait, ErrorCode)`;
  failure shows an error but does not abort installation. Source: CompactFiles `HomePage` / `SettingsPage`.
  Same two donation buttons/links are in README `### Like this project?`.
- No timestamping / trusted signing is assumed. Test Authenticode does not equal trusted publisher.

---

## Rebuild / locked DLL

Once Explorer has loaded `shell_handler.dll`, it can remain mapped and the file can be write-locked.
For local rebuilds, unregister first, close handles, restart Explorer manually if needed, or restart
Windows. The installer uses `restartreplace`; it does not kill `explorer.exe`.

For source changes, run `cargo test --workspace` before touching registration. Rebuilding a COM DLL
does not require restarting Explorer for icon refresh if replacement succeeded; `SHChangeNotify`
refreshes associations, but Windows may retain icon cache or an already loaded old DLL.

---

## Coding conventions

- Keep all fallible shell-extension work inside `guard`; never let panic cross FFI into Explorer.
- Return `HRESULT`, don't panic on corrupt APK / resource data / malformed Windows input.
- Validate all pointers (`null`, `cchMax`, output pointers) and bound every read (`Rd`, `u16_at`, `u32_at`).
- Respect `cchMax` **including NUL**; `write_wide` truncation currently returns failure rather than
  returning a truncated path. `read_wide` is NUL-terminated + bounded.
- `QueryInterface`, `AddRef`, `Release`, aggregation rejection, server locks, and interface offsets
  are hand-written; test vtable layout and COM pointer recovery against real Windows shell behavior.
- `Handler` has two vtables: `IExtractIconW*` at offset 0; `IPersistFile*` at `PERSIST_OFFSET` (8).
- `IPersistFile::Load` is the normal shell input; `Save`, `SaveCompleted`, `GetCurFile`, `GetClassID`
  exist for COM completeness. `GetCurFile` uses `CoTaskMemAlloc`.
- `ThreadingModel=Both`; protect shared handler state with `Mutex`; atomics for refcounts/server locks.
- No unsafe registry mutation in `shell-handler`; registration belongs in `.bat` / Inno.
- No generated icon invention: extraction failure must leave Explorer's generic icon.
- No process creation, injection, network, telemetry, DLL hijacking, `LoadLibrary`, `GetProcAddress`,
  `RegSetValue*`, or `CreateProcess` in the DLL.
- Pure-Rust parsers reject truncation/corruption instead of panicking inside Explorer.
- Cache writes are atomic; output `.ico` files are generated artifacts, not source.
- Preserve original `.apk` association and existing `DefaultIcon` backup; restoration must not clobber
  unrelated user settings. Never reset, revert, stage, or overwrite unrelated user work.
- Code/comments language in this repo is mixed Spanish/English; preserve local style in touched files.
- No NuGet / no new dependency without concrete need and size/security review.
- No GUI or app-wide theme changes. Liquid Glass changes in this repo are limited to
  `apk-icon::liquid_glass::render_liquid_glass_light`; `IconStyle::LiquidGlassLight` is default.
  Do not claim live backdrop refraction, OS theme switching, or a GUI light-theme default.
- Do not claim `cargo fmt`, screenshots, installer, Kaspersky, OV/EV, Liquid Glass, or tests passed
  unless actually run.

---

## Liquid Glass: implemented scope + external references

**Implemented in this repo:** `crates/apk-icon/src/liquid_glass.rs`, pure Rust + `image`, no external
DLL/dependency. `render_liquid_glass_light(square, size)` outputs `RgbaImage`. `IconStyle`:
`LiquidGlassLight` **default** / `Original`. `extract_ico` calls `build_ico_liquid_glass_light`;
`build_ico` retains original rendering. `RENDERER_ID=liquid-glass-light-v1`.
`LiquidGlassLight` uses rounded tile + translucent light blue-white fill + Fresnel/dual-edge
highlight + concentrated specular + contact/inner shadow + centred app art + padding; contrast comes
from light background + app separation, not glass text halo. Cache key includes `RENDERER_ID` + style.
Recipes were informed by `LiquidGlassEffect` light tokens + `AndroidLiquidGlass` translucent fill,
Fresnel, specular, contact-shadow principles; no code copied. **Not** `LGW_RenderPixels`, live
backdrop, real refraction, app `.glassEffect`, `RenderEffect`, `RuntimeShader`, Metal, or GUI.

**External references reviewed:**

1. `E:\REPOS\GitHub\LiquidGlassEffect`
   - Vanilla JS + CSS `LiquidGlass`; engines `svg`, `webgl`, `css`, `webgl-shader`; `auto` order
     SVG → WebGL → CSS; optional components; `SKILLS.md` not present there, `CLAUDE.md` /
     `CLAUDE_CONTEXT.md` exist.
   - Has separate **Windows native C ABI + Win32/GDI** renderer, not Rust/WinForms/Explorer GUI;
     `LGW_AttachWindow`, `LGW_RenderPixels`, `LGW_DrawTextGlowW`.
   - Web integration needs `liquid-glass.js`, `liquid-glass.css`, likely `liquid-glass-ui.js/css`,
     `liquid-glass-webgl.js`, `html2canvas.min.js`, fallback, contrast, reduced-motion rules.
   - Components use `.lg-*`, `--lg-*`; light/dark tokens exist in references but no target app.
   - Relevant to a future web/desktop GUI, not to replacing generated per-APK `.ico` resources.
2. `E:\REPOS\GitHub\AndroidLiquidGlass`
   - Kotlin Multiplatform Compose `Backdrop`, `Modifier.drawBackdrop`, `Liquid*`, `HighlightStyle.Fresnel`,
     `InteractiveHighlight`, `liquidLens`, `DampedDragAnimation`.
   - `SKILLS.md`, `CLAUDE.md`, `CLAUDE_CONTEXT.md`, `M3-LIQUID-GLASS-MATRIX.md`,
     `LIQUID-GLASS-OPTICAL-SPEC.md`, read-only external references.
   - Relevant if target is Android/Compose, not this Windows Rust shell handler.
   - `SKILLS.md` from that repo was reviewed; it was not copied verbatim because its commands/paths
     are specific to `AndroidLiquidGlass`. Repository-appropriate `SKILLS.md` was created here.

Available `liquid-glass` agent skill instructions target SwiftUI/UIKit/AppKit Apple platforms and do
not apply to this Windows Rust shell handler.

---

## Security / distribution notes

- Per-user install minimizes admin requirement; it does not mean a per-user `InprocServer32` path is
  harmless if unsigned. Security heuristics may flag per-user COM + generated files + hand-written
  vtables + unsigned artifacts. An observed Kaspersky `VHO:Trojan.Win32.Dllhijack.gen` test event
  requires independent re-analysis; source evidence alone cannot guarantee clearance.
- `submit/KASPERSKY_FALSE_POSITIVE.md`, if present, contains FP evidence; it does not claim anything
  was sent to Kaspersky.
- Test Authenticode certificate, if used, is self-signed and trusted only for current user in test;
  it is not publicly trusted OV/EV. Production mass distribution needs real OV/EV + timestamp.
- Never embed secrets, certificates, private keys, tokens, or local signing thumbprints in source/docs.
- Never claim Kaspersky FP cleared, SmartScreen cleared, or reputation gained without verification.

---

## Required documentation synchronization

After important work or relevant decisions:

1. Re-read `CLAUDE_CONTEXT.md`.
2. Update current state, implemented features, in-progress work, pending tasks, decisions, known issues,
   verification results, recent changes, recommended next steps.
3. Update `CLAUDE.md` only for permanent architecture / conventions / commands / technology.
4. Update `README.md` when user-facing behavior or setup changes.
5. Update `SKILLS.md` when repeatable workflows change.
6. Keep context concise and factual; replace stale status instead of accumulating an unbounded diary.
7. Do not commit unless the user explicitly asks.
