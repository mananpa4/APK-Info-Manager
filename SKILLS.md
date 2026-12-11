# SKILLS.md — Repeatable APK Manager Workflows

Read `CLAUDE.md` + `CLAUDE_CONTEXT.md` first. Preserve user changes. Work from
`E:\REPOS\GitHub\APK-Info-Manager`. Do not commit unless explicitly asked.

---

## Skill 1 — Run the complete verification gate

```powershell
Set-Location 'E:\REPOS\GitHub\APK-Info-Manager'
cargo test --workspace
if ($LASTEXITCODE -ne 0) { throw 'cargo test failed' }
cargo build --release
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
```

Focused:

```powershell
cargo test -p apk-parse
cargo test -p apk-icon
cargo test -p shell-handler
```

Scoped formatting (do **not** format unrelated pre-existing files unless requested):

```powershell
cargo fmt --all -- --check   # known repo-wide pre-existing drift
# scoped application of rustfmt to touched .rs files only, after inspecting changes
```

Known baseline in `CLAUDE_CONTEXT.md`. Update it with actual commands + results, not intended checks.

---

## Skill 2 — Verify per-APK Explorer icons (A/B, handler off → on)

```powershell
Set-Location 'E:\REPOS\GitHub\APK-Info-Manager'
$apks = 'E:\App dev\com.mananpa.angryparrots.apk,E:\App dev\AudioVideoEditor_SIGNED_ALIGNED.apk'

.\unregister.bat
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\probe_icons.ps1 -Path $apks

.\register.bat
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\probe_icons.ps1 -Path $apks
```

Checks:

- Off: both test files use same generic icon; matching output `iIcon` + colour + distinct pixels.
- On: two real apps have distinct extracted icons; numeric `iIcon` alone is cache-dependent.
- Corrupt ZIP, non-ZIP, no icon, XML-only, unsupported-only test files fall back, no Explorer crash.
- `DefaultIcon=%1`; `.apk` / `ProgID` `Shellex\IconHandler`; `InprocServer32`; `GIL_PERINSTANCE`.
- `SHChangeNotify` sent; `SHCNE_ASSOCCHANGED=0x8000000`, `SHCNF_IDLIST=0`.
- Re-run `.\register.bat` at end if test temporarily unregistered.
- No Explorer killing.

Example passing output recorded in `CLAUDE_CONTEXT.md`. Older README verification may show `iIcon`
numbers from a different Explorer run; don't require identical indices.

---

## Skill 3 — Rebuild `shell_handler.dll`

```powershell
Set-Location 'E:\REPOS\GitHub\APK-Info-Manager'
cargo test --workspace
if ($LASTEXITCODE -ne 0) { throw 'tests failed' }

# If Explorer has the DLL loaded/write-locked:
.\unregister.bat
# restart Explorer manually only if replacement is required; do not kill it in installer.
# Restart Windows or close handles if unregister isn't enough.

cargo build --release -p shell-handler
if ($LASTEXITCODE -ne 0) { throw 'build failed' }
.\register.bat
```

Output `target\release\shell_handler.dll` if `CARGO_TARGET_DIR` isn't set. Rebuilding Rust doesn't
require killing Explorer for association refresh; replacement of a locked loaded DLL is separate.

Signed rebuild:

```powershell
$dll = 'E:\REPOS\GitHub\APK-Info-Manager\target\release\shell_handler.dll'
$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object Thumbprint -eq $env:APK_MANAGER_TEST_THUMBPRINT
Set-AuthenticodeSignature -FilePath $dll -Certificate $cert -HashAlgorithm SHA256
Get-AuthenticodeSignature $dll
(Get-FileHash $dll -Algorithm SHA256).Hash
```

Test certificate ≠ trusted OV/EV. Kaspersky may quarantine unsigned/flagged test output. Build to a
clean path only with appropriate Kaspersky exclusion if authorized; never hide malware findings.

---

## Skill 4 — Register / unregister safely

```powershell
.\register.bat
.\unregister.bat
```

Contract:

- Every `reg.exe` call has `/reg:64`.
- Per-user `HKCU`; no admin.
- Reuse current `.apk` `ProgID`; don't change open-with association.
- CLSID `{B36A79CE-B243-42C8-9D13-C12BBB22BC60}`.
- `InprocServer32` full DLL path + `ThreadingModel=Both`.
- Required `Shellex\IconHandler`, extension + `ProgID`.
- Required `ProgID\DefaultIcon = %1`.
- Backup only first time; unregister restore `BackupAPKAssoc`, `BackupDefaultIcon`, created keys.
- `ShellEx` presence isn't a substitute for `Shellex`; don't “fix” spelling without testing.
- No `DllRegisterServer`, no registry calls in DLL.
- Reversible registry probe? Snapshot **values + presence**, restore in `finally`, `SHChangeNotify`;
  never run destructive registry cleanup without inspecting existing C# / user handlers.

---

## Skill 5 — Build Inno installer

```powershell
Set-Location 'E:\REPOS\GitHub\APK-Info-Manager'
cargo build --release -p shell-handler
if ($LASTEXITCODE -ne 0) { throw 'DLL build failed' }

& 'C:\Program Files\Inno Setup 7\ISCC.exe' .\installer\APK-Manager.iss
if ($LASTEXITCODE -ne 0) { throw 'ISCC failed' }
```

Source `installer\APK-Manager.iss` reads `..\target\release\shell_handler.dll`; output
`installer\Output\APK-Manager-Setup-1.0.0.exe`. `PrivilegesRequired=lowest`, x64, no `[Registry]`,
`[Run] register.bat`, `CurUninstallStepChanged(usUninstall)` → `unregister.bat`.
`restartreplace`, `uninsrestartdelete`, no Explorer kill. `/reg:64` remains required in `.bat`.

Donation page regression checks:

```powershell
$iss = [IO.File]::ReadAllText('E:\REPOS\GitHub\APK-Info-Manager\installer\APK-Manager.iss')
$iss.Contains('Donate with PayPal')
$iss.Contains('Buy me a coffee')
$iss.Contains('https://www.paypal.com/donate/?hosted_button_id=DVGCZBQZCAFYU')
$iss.Contains('https://buymeacoffee.com/mananpa4g')
$iss.Contains('OpenPayPalDonation') -and $iss.Contains('OpenBuyMeACoffeeDonation')
```
Rebuild + render/click-test the Inno `Donation` page; verify two buttons, both `ShellExec` handlers,
exact URLs, failure message, no installation abort, README buttons + links. Do not open browser in
automated URL-mapping tests unless external navigation is intended. Source pattern from CompactFiles
HomePage + SettingsPage; `OpenKoFiCommand` / `OpenGitHubCommand` names don't reflect actual URLs.

Embed prebuilt signed DLL:

```powershell
$repo = 'E:\REPOS\GitHub\APK-Info-Manager'
$tmp = Join-Path $repo 'installer\APK-Manager.signed-test.iss'
$content = [IO.File]::ReadAllText((Join-Path $repo 'installer\APK-Manager.iss'))
$needle = 'Source: "..\target\release\shell_handler.dll"'
if (-not $content.Contains($needle)) { throw 'Source line not found' }
$content = $content.Replace($needle, 'Source: "..\submit\shell_handler.dll"') # choose real signed DLL path
[IO.File]::WriteAllText($tmp, $content, (New-Object System.Text.UTF8Encoding -ArgumentList $false))
& 'C:\Program Files\Inno Setup 7\ISCC.exe' $tmp
Remove-Item $tmp -Force
```

Simpler `Source` replacement must preserve relative paths from `installer\`; don't create temp `.iss`
outside `installer`. Inno `Source`, `SetupIconFile`, `OutputDir`, `[Run]`, `[Files]` are relative to
script location / documented Inno rules.

---

## Skill 6 — Clean per-user install → uninstall verification

```powershell
$setup = 'E:\REPOS\GitHub\APK-Info-Manager\installer\Output\APK-Manager-Setup-1.0.0.exe'
& $setup /SILENT /SUPPRESSMSGBOXES /NORESTART
```

Capture whether command waited; Inno GUI commands may return immediately. Use `Start-Process -Wait`
for reliable `$ExitCode`:

```powershell
$p = Start-Process -FilePath $setup -ArgumentList '/SILENT','/SUPPRESSMSGBOXES','/NORESTART' -Wait -PassThru
$p.ExitCode
```

Verify:

```powershell
$clsid = '{B36A79CE-B243-42C8-9D13-C12BBB22BC60}'
reg query "HKCU\SOFTWARE\Classes\CLSID\$clsid" /reg:64
reg query 'HKCU\SOFTWARE\Classes\.apk\Shellex\IconHandler' /ve /reg:64
```

Uninstall silently only after inspecting `{app}` + registration; then check `CLSID`, `Shellex`,
`ShellEx` created entries, `DefaultIcon`, `.apk`, backup keys restored; `{app}` removed after safe
file locking. **No Explorer restart/kill**; `restartreplace` + `uninsrestartdelete` schedule where
needed. Don't delete unrelated `ShellEx` or other handler registration.

---

## Skill 7 — Test icon output itself

```powershell
$out = Join-Path $env:TEMP 'apk_icon_test.ico'
cargo run -p apk-icon --example extract -- 'path\app.apk' $out
```

Cargo output path command matches `crates\apk-icon\examples\extract.rs`; inspect `ico`, `entradas`,
`elegido`, and per-size `BMP` output; validate:

- `ICONDIR` `[0,0,1,0]`; `ICONDIRENTRY` count + offsets + lengths.
- PNG / JPEG / WEBP source success where available; output entries report `BMP`, not `PNG`.
- Expected sizes 16/24/32/48/64/128/256 if source large enough; source-limited output if smaller.
- BMP `BITMAPINFOHEADER`, 32 bpp, `biHeight=h*2`, `biWidth=w`, BGRA order, alpha, bottom-up XOR,
  zero AND mask, `dim=0` for 256.
- RGBA conversion, centered square, CatmullRom, no invented icon.
- PNG / JPEG / WEBP success; garbage rejected. **Don't claim XML adaptive support.**

Real APK diagnostic:

```powershell
cargo run -p apk-parse --example manifest -- 'path\app.apk'
cargo run -p apk-parse --example resources -- 'path\app.apk'
```

Check actual example CLI before running; don't invent args.

---

## Skill 8 — Triage missing generic icons

1. Confirm `.apk` is valid ZIP + `AndroidManifest.xml` + `resources.arsc`.
2. Read `android:icon` / `android:roundIcon`, resource id.
3. Resolve id in `resources.arsc` to `mipmap` / `drawable` + key.
4. Find `res/**/<key>.{png,jpg,jpeg,webp}`; highest density not enough if actual bytes are unsupported.
5. Reject XML-only adaptive `<adaptive-icon>`, vector, `<foreground>` + `<background>`,
   `<monochrome>`, `.9.png`, `roundIcon` shadowed by unrenderable `icon`.
6. Inspect cache key / stale `.ico`; key uses path+mtime+size; `SHChangeNotify`.
7. Inspect registration `Shellex`, `DefaultIcon=%1`, `InprocServer32`, CLSID, `ProgID`, `reg:64`.
8. Enable `debug.flag` + `handler.log`; correlate `Load`, `GetIconLocation`, `sin icono`, errors.
9. Test cache-hit + fresh cache; corrupt APK; verify no Explorer crash.
10. Known current limitation isn't automatically a regression; document proposed renderer + tests.

---

## Skill 9 — Evaluate a Liquid Glass + light-theme request

Do **not** start patching until target app/framework + screens are clear.

1. Confirm actual target repo/app; this repo has no GUI. Ask whether scope is Explorer-generated icons,
   `installer\icon.ico`, Inno wizard, or another app; `APK-Info-Manager` name alone doesn't imply GUI.
2. Confirm light theme + Liquid Glass or either; choose light default + persistence + migration;
   confirm reduce transparency, reduced motion, contrast, keyboard/focus, screen reader, fallback.
3. Framework routing:
   - **Web:** read `E:\REPOS\GitHub\LiquidGlassEffect` `CLAUDE.md`, `CLAUDE_CONTEXT.md`, README,
     `SKILLS.md` if added. `LiquidGlass.create`, `.lg-*`, `--lg-*`, SVG/WebGL/CSS; web components.
   - **Android Compose:** read `E:\REPOS\GitHub\AndroidLiquidGlass` `SKILLS.md`, `CLAUDE.md`,
     `CLAUDE_CONTEXT.md`, matrix + optical spec. `Backdrop`, `drawBackdrop`, `Liquid*`, not Material3.
   - **Windows native Win32:** evaluate `LiquidGlassEffect\platforms\windows-native`, C ABI,
     `LGW_AttachWindow`, `LGW_RenderPixels`, `LGW_DrawTextGlowW`; not Explorer `.ico`.
   - **Apple:** use `liquid-glass`, `liquid-glass-motion`, `apple-hig-expert`, `apple-motion-feel`
     for SwiftUI/UIKit/AppKit; not Windows shell handler.
   - **Flutter / React Native:** use references' adapters only if explicitly targeted; no arbitrary
     cross-framework mixing.
4. Replace unclear icons concretely: inventory buttons/toolbars/empty states/status; choose clearer
   labels + SVG symbols + light/dark variants; test at actual rendered size + color contrast +
   keyboard + screen reader. Don't restyle generated per-APK art as if it were app chrome.
5. Required UI verification: rendered result, no dead controls, placeholder copy removed, hover/
   press/focus/disabled/loading/empty/error states, targets, reflow, overflow, contrast, no template
   defaults. Relevant `design-qa`, `a11y-audit`, `apple-hig-expert` only if stack fits.
6. For this repo, if only per-APK icons are meant, implement renderer/theme variants in `apk-icon`,
   regenerate cache safely, test light + dark Explorer, contrast + clarity at 16 px; no GUI framework.

---

## Skill 10 — Kaspersky false-positive test (no submission claims)

1. Preserve raw + test-signed + installer SHA-256; don't let AV delete only copy; use authorized
   exclusion / submission package only if user approves; no malware evasion.
2. Evidence: only two exports; no network/registry/process injection; actual writes; per-user COM;
   manual vtables; unsigned vs test-signed vs production; source revision; reproducible build.
3. Kaspersky `VHO:Trojan.Win32.Dllhijack.gen`; `VHO` + `.gen`; detection name, path, product, hash,
   version, timestamp, sample, verification; honest limitations.
4. User runs `https://opentip.kaspersky.com/`; check file/hash; **Submit to reanalyze**; email; Send.
   Reference `https://support.kaspersky.com/us/common/error/other/1870`.
5. Assistant can prepare package but cannot submit with user's account or claim submission.
6. Self-signed test cert not publicly trusted; production needs OV/EV + timestamp + trusted chain +
   vendor clearance + reputation.
7. Re-run verification after Kaspersky action; report quarantined/missing file honestly.

---

## Skill 11 — Update project documentation (required after significant work)

1. Re-read `CLAUDE_CONTEXT.md`, `CLAUDE.md`, `README.md`, `SKILLS.md`.
2. **CLAUDE_CONTEXT:** current status; implemented; in-progress; pending; recent changes; technical
   decisions; known issues; verification actually run + failed checks; next recommendations; stale
   state removed. Preserve blocked user inputs. Date update.
3. **CLAUDE:** only permanent architecture, stack, structure, commands, conventions, rules; no
   temporary tasks. Add always-read `CLAUDE_CONTEXT` instruction.
4. **README:** accurate user install/build/usage + actual features + limitations + project map +
   development commands + release notes if relevant; preserve valuable gotchas; remove contradictions.
5. **SKILLS:** repeatable verified recipes; correct commands; don't claim unverified checks.
6. Use `grep` for stale `ShellEx` vs `Shellex`, `Save` vs `Load`, PNG+XML/WEBP claims, test counts,
   generated output, `SKILLS` references. Verify `git diff --check`, `cargo test`, builds if code.
7. No commit unless user asks.
