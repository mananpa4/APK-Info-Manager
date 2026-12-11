# APK Manager — real per-APK icons in Windows Explorer

<p align="center"><img src="https://github.com/mananpa4/APK-Info-Manager/blob/main/screenshot.jpg" width="500"></p>

**APK-Info-Manager** is a per-user Windows x64 shell extension that makes Explorer show **the real
application icon embedded in each `.apk`** instead of one generic icon for every Android package.
It is a native Rust COM icon handler plus an Inno Setup installer. It does **not** change which
program opens an APK.

```text
com.mananpa.angryparrots.apk   ->  that app's own icon   (blue / 98% colourful)
AudioVideoEditor_SIGNED...apk  ->  that app's own icon   (orange / 81% colourful)
anything.apk (corrupt/odd)     ->  generic icon, no crash
```

> **Scope:** no GUI has been added yet. There is no application light theme, dark theme, or replacement
> set of program icons in this repository. **Generated per-APK icons now use `LiquidGlassLight` by
> default:** light translucent rounded glass + contrast + Fresnel/specular + contact shadow around the
> real app icon. `Original` rendering remains available. This is static per-file art, not real-time
> Liquid Glass backdrop refraction inside Explorer; no external GUI framework is needed.

---

## Requirements

- **Windows x64**; tested on current Windows/Explorer. Original target notes mention Vista→11, but
  clean testing on older Windows versions has not been performed. The Rust release profile notes
  Windows 10/11.
- No administrator rights; per-user `HKCU`.
- **No Visual C++ runtime**; `.cargo/config.toml` uses `crt-static`.
- No Java, apktool, aapt, Android SDK, or NuGet.
- No Java/Kotlin/.NET runtime for the shell handler itself.
- Inno Setup 7 only when rebuilding the installer.
- Rust + MSVC when rebuilding `shell_handler.dll`.

---

## Install

Run:

```text
installer\Output\APK-Manager-Setup-1.0.0.exe
```

The per-user installer:

1. Installs `shell_handler.dll`, `register.bat`, `unregister.bat`, `icon.ico`.
2. Registers COM `InprocServer32`, `.apk` + current `ProgID` icon handling, and `DefaultIcon=%1`.
3. Reuses the existing `.apk` association; only claims `APKManager.File` if no association exists.
4. Leaves the existing program that opens `.apk` alone.
5. Sends `SHChangeNotify(SHCNE_ASSOCCHANGED, ...)`.

**No reboot or Explorer restart is required in the normal path.** Uninstall restores previous
`DefaultIcon`, `.apk`, `ProgID`, `CLSID`, backup keys, and created association state; generated icon
cache in `%LOCALAPPDATA%\APK-Manager` is left in place.

If Explorer had loaded an older DLL, `restartreplace` / `uninsrestartdelete` lets Inno replace/remove
it without killing Explorer. A restart may still be needed to clear an already loaded old module or
Explorer icon cache.

---

## Build / test

```powershell
# full test suite
cargo test --workspace

# release
cargo build --release
cargo build --release -p shell-handler

# shell_handler.dll at target\release\shell_handler.dll
# (assuming CARGO_TARGET_DIR is not redirected)
cargo build --release -p shell-handler
```

Register manually:

```powershell
.\register.bat
.\unregister.bat
```

`register.bat` finds `shell_handler.dll` beside itself first, then `target\release\`, then
`target\debug\`. Registered `InprocServer32` points to the actual full DLL path.

Formatting check:

```powershell
cargo fmt --all -- --check   # currently reports pre-existing formatting drift
```

---

## Rebuild installer

```powershell
cargo build --release -p shell-handler
& 'C:\Program Files\Inno Setup 7\ISCC.exe' .\installer\APK-Manager.iss
```

Inno reads `..\target\release\shell_handler.dll`; output is
`installer\Output\APK-Manager-Setup-1.0.0.exe`. To embed an already test-signed DLL without changing
this repository, use a temporary `.iss` copy whose `[Files] Source` points at that DLL. Keep
registration in `register.bat`, not `[Registry]`.

**Signing status:** generated output is not automatically trusted. Test Authenticode with a
self-signed certificate only verifies mechanics, not public trust. Mass distribution needs a real
OV/EV code-signing certificate + timestamp + release pipeline; Kaspersky / SmartScreen false-positive
review is separate. Never commit private keys.

---

## Verify

Two-file A/B test:

```powershell
$apks = 'E:\App dev\com.mananpa.angryparrots.apk,E:\App dev\AudioVideoEditor_SIGNED_ALIGNED.apk'

.\unregister.bat
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\probe_icons.ps1 -Path $apks

.\register.bat
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\probe_icons.ps1 -Path $apks
```

`tools\probe_icons.ps1` is text-only; it reads shell icons in a fresh process and reports `iIcon`,
image dimensions/colour stats. `iIcon` numbers are cache-dependent; compare colour + distinct pixels,
direct `IExtractIconW`, and visual Explorer checks rather than numeric `iIcon` alone. Generic icon
colour varies if Explorer cache already contains per-APK icons.

Current verified signed-DLL handler-on output:

```text
com.mananpa.angryparrots.apk        iIcon=50 type=[APK-Info Package] media=(97.7,105.2,164.5)  colorful=98.5% distintos=864
AudioVideoEditor_SIGNED_ALIGNED.apk iIcon=54 type=[APK-Info Package] media=(195.8,107.8,52.5)  colorful=80.5% distintos=613
```

Current tests: **29 passed** (`apk-parse` 14, `apk-icon` 11, `shell-handler` 4; doc-tests none);
`cargo test --workspace`, `cargo build --release`, `cargo build --release -p shell-handler` passed.
Rendered pixel checks verified transparent corners, visible light glass, centred app art, Fresnel /
specular, 16/32/256 output, JPEG + WEBP + PNG, `.ico` BMP structure. No GUI test because no GUI exists.
**Note:** verification output shown below may predate `LiquidGlassLight`; generated-icon checks above
apply to the current renderer. Re-run the A/B probe after replacing the already loaded installed DLL.

---

## How it works

### Registration (source of truth: `register.bat`)

All `reg.exe` calls use `/reg:64`. `HKCU\Software\Classes\CLSID` is WOW64-redirected; a 32-bit
Inno Setup / `reg.exe` otherwise reads/writes a different view from 64-bit Explorer.

Required keys:

```text
HKCU\SOFTWARE\Classes\CLSID\{B36A79CE-B243-42C8-9D13-C12BBB22BC60}\InprocServer32
    (Default)      = full path to shell_handler.dll
    ThreadingModel = Both

HKCU\SOFTWARE\Classes\.apk\Shellex\IconHandler
    (Default)      = {B36A79CE-B243-42C8-9D13-C12BBB22BC60}

HKCU\SOFTWARE\Classes\<ProgID>\Shellex\IconHandler
    (Default)      = {B36A79CE-B243-42C8-9D13-C12BBB22BC60}

HKCU\SOFTWARE\Classes\<ProgID>\DefaultIcon
    (Default)      = %1
```

`Shellex`, not `ShellEx`, was verified sufficient on this Explorer build. `ShellEx` can coexist but
does not replace `Shellex`. `DefaultIcon=%1` is critical: any static icon path prevents the handler
from being queried. Do not register `{BB2E617C-0920-11D1-9A0B-00C04FC2D6C1}` as `IconHandler`;
that is thumbnail-provider territory.

### Rust COM handler

Only two DLL exports:

```text
DllGetClassObject
DllCanUnloadNow
```

`IPersistFile::Load` receives APK path; `Save` can also store a path; `GetIconLocation` runs
extraction synchronously. `GIL_PERINSTANCE` prevents per-extension cache collapse. `IUnknown`,
`IPersistFile`, `IExtractIconW`, `IClassFactory`, vtables, refcounts, `CoTaskMemAlloc`, `cchMax`,
HRESULTs, panic guards, COM registration boundaries are explicit; no `windows-rs`. Every FFI-capable
handler path returns `HRESULT`, never lets panic or malformed APK data escape into Explorer.

### APK + icon pipeline

1. Open ZIP `.apk`.
2. Read + decode **binary Android `AndroidManifest.xml`** (AXML).
3. Read `android:icon`, or `android:roundIcon` when `icon` is absent, resource id.
4. Read `resources.arsc`; resolve package/type/key resource name.
5. Find matching `res/**/<key>.*` launcher image.
   Scanned extensions: PNG / WEBP / JPG / JPEG / XML; PNG is preferred; highest density;
   no-nine-patch; typed `mipmap*` / `drawable*`; density `ldpi`→120 … `xxxhdpi`→640.
   **PNG + JPEG + WEBP decode.** XML-only, adaptive `<adaptive-icon>`, vector,
   `<foreground>` / `<background>` / `<monochrome>`, and XML drawables are not rendered. If matching
   XML and PNG both exist, PNG is preferred. `roundIcon` does not rescue an unrenderable `icon`.
6. Raster → RGBA; centered square crop; **`LiquidGlassLight` [default] / `Original`**; write
   **multi-size BMP `.ico`**. `LiquidGlassLight` renders rounded light translucent glass + contrast
   + Fresnel + specular + contact shadow + padding + centred app. Sizes
   **16 / 24 / 32 / 48 / 64 / 128 / 256**. `Original` only outputs sizes up to source except its
   minimum-size fallback; `LiquidGlassLight` renders all sizes. 32 bpp; BMP XOR + zero AND; no
   PNG-inside-ICO. Source repository `LiquidGlassEffect` + `AndroidLiquidGlass` informed recipe;
   no external DLL/code copied. Cannot apply real backdrop blur/refraction or animation to Explorer.
7. Return cache `.ico`; `E_FAIL` lets Explorer show generic icon.

Cache:

```text
%LOCALAPPDATA%\APK-Manager\icons\<sha256>.ico
```

Cache key `SHA-256(lowercase path + mtime + size + renderer + style)`. Renderer id
`liquid-glass-light-v1`, style `liquid-glass-light-v1`; version changes avoid stale raw `.ico`.
Atomic `.tmp` + `rename`; valid cache checks `ICONDIR`. Unregister doesn't clear cache. Long-path
support applies inside icon extraction/cache.

### Debug

```powershell
New-Item "$env:LOCALAPPDATA\APK-Manager\debug.flag" -ItemType File -Force
# read $env:LOCALAPPDATA\APK-Manager\handler.log
```

---

## Project layout

```text
Cargo.toml
CLAUDE.md                  permanent agent/project rules
CLAUDE_CONTEXT.md          living state + verification + known issues
SKILLS.md                  repeatable workflows
register.bat               per-user registration + backup + restore recipe
unregister.bat             reversible removal
crates/
├── apk-parse/             AXML + ARSC + ZIP; tests + examples
├── apk-icon/              icon selection + PNG/JPEG/WEBP + Liquid Glass + ICO; tests + example
└── shell-handler/         COM + cache + Explorer interfaces
installer/
├── APK-Manager.iss        Inno Setup 7
├── icon.ico               installer/app icon source in installer
└── Output/
tools/probe_icons.ps1      text-only icon probe
submit/                    generated test/FP artifacts (not source)
target-signed/             local test-signed output (not source)
```

---

## Known icon limitations / roadmap

- XML-only launcher icons and Android adaptive icons need rasterization; `<foreground>` +
  `<background>`, `<monochrome>`, vector, `roundIcon`, `.9.png`, inheritance not complete.
- `.9.png` stem matching / border stripping needs verification.
- `.9.png` / nine-patch handling, clarity at 16 px, contrast against arbitrary app art,
  per-theme light + dark variants, other app icons need separate checks. `LiquidGlassLight` isn't
  a guarantee every app icon becomes clearer. No app-specific controls to restyle.
- No XML drawable inheritance, split APKs, AAB/XAPK/APKS/APKM, remote icons, icon-cache expiration.
- No GUI light theme. **Static generated-icon Liquid Glass Light is included + default.** No real-time
  backdrop blur/refraction, live shader, animation, reduced-transparency OS preference, or per-theme
  asset switching inside Explorer. No external Liquid Glass DLL.

**Liquid Glass references:**

- `E:\REPOS\GitHub\LiquidGlassEffect` — web `LiquidGlass`, CSS/SVG/WebGL, components; separate
  native Win32 renderer. Reviewed for light translucent fill, Fresnel, specular, shadows, contrast,
  reduced transparency/motion; **no DLL linked**. Other web/desktop targets need a GUI.
- `E:\REPOS\GitHub\AndroidLiquidGlass` — Kotlin Compose `Backdrop`, `Liquid*`, `SKILLS.md`, optical
  specs. Reviewed for same material principles; **not** an Android target. No Material3 replacement.
- Apple `liquid-glass` guidance applies to SwiftUI/UIKit/AppKit, not this Windows shell handler.

---

### Like this project?

Please consider supporting APK Manager with a donation.

<p align="center">
  <a href="https://www.paypal.com/donate/?hosted_button_id=DVGCZBQZCAFYU" target="_blank" rel="noopener noreferrer"><img height="42" style="border:0px;height:42px;" src="https://img.shields.io/badge/Donate%20with-PayPal-003087?style=for-the-badge&amp;logo=paypal&amp;logoColor=white" border="0" alt="Donate with PayPal" /></a>
  <a href="https://buymeacoffee.com/mananpa4g" target="_blank" rel="noopener noreferrer"><img height="42" style="border:0px;height:42px;" src="https://img.shields.io/badge/Buy%20me%20a%20coffee-FFDD00?style=for-the-badge&amp;logo=buy-me-a-coffee&amp;logoColor=black" border="0" alt="Buy me a coffee" /></a>
</p>

The two donation buttons/links are also on the installer **Support APK Manager** page, before Finished.

---

## Rebuild locked DLL

Once Explorer has loaded `shell_handler.dll`, it can stay write-locked. Unregister first, rebuild,
then register; close relevant handles; restart Explorer **manually only if needed**; or restart
Windows. **Do not** kill `explorer.exe` from an installer. `restartreplace` is preferred for package
upgrades.

---

## Security / FP notes

- No network, telemetry, process creation, DLL injection, DLL search-order hijacking, registry
  writing in DLL, secrets, or persistence beyond shell registration + generated icons.
- Disk writes are generated `.ico`, `.tmp`, `handler.log` only when `debug.flag`, plus installer files.
- Per-user in-proc COM + unsigned + generated native DLL + manual vtables can trigger heuristic FPs.
- Kaspersky `VHO:Trojan.Win32.Dllhijack.gen`, if seen, requires actual rescan / FP evidence, not
  assumption. `submit/KASPERSKY_FALSE_POSITIVE.md`, if present, is generated evidence; it does not
  claim submission or clearance.
- Production: trusted signature + timestamp + vendor FP + reputation + release verification.

---

## Agent docs

- `CLAUDE.md` — permanent architecture, commands, conventions, rules.
- `CLAUDE_CONTEXT.md` — current state, implemented/pending, decisions, known issues, verification,
  recent changes, recommended next steps. **Read before important changes; update after them.**
- `SKILLS.md` — verification, rebuild, registration, icon testing, release checks, doc update recipes.
- Source references `CLAUDE.md` / `CLAUDE_CONTEXT.md`, `SKILLS.md`, docs/config in referenced
  external Liquid Glass repositories were reviewed where present.
