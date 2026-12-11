# Kaspersky false-positive report — `shell_handler.dll`

## Official Kaspersky procedure

1. Open <https://opentip.kaspersky.com/>.
2. Check / upload the affected file. Primary file for this report: `shell_handler.dll`.
3. If you disagree with the results, click **Submit to reanalyze** on the results page.
4. Enter your email address so Kaspersky can contact you if necessary.
5. Click **Send**.

Reference: Kaspersky support article **“False detections by Kaspersky products. What to do?”**, ID **1870**:
<https://support.kaspersky.com/us/common/error/other/1870>

Official scanning / checking portal: <https://opentip.kaspersky.com/>

If uploading has problems, Kaspersky recommends another browser or incognito mode.

## Detection

- **Detection name:** `VHO:Trojan.Win32.Dllhijack.gen`
- **Product / app:** **APK Manager 1.0.0**
- **Component:** `shell_handler.dll`
- **Platform:** Windows x64
- **Installed component type:** native **in-process COM shell extension** for Explorer
- **Feature:** per-file application icons for `.apk` packages
- **Observed action taken:** Kaspersky quarantined / deleted one or more copies; a later restoration was replaced in this test by the test-signed build

## Files to upload / reference

### Primary test-signed DLL

- **Path:** `E:\REPOS\GitHub\APK-Manager\submit\shell_handler.dll`
- **Also observed installed at:** `%LOCALAPPDATA%\Programs\APK Manager\shell_handler.dll`
- **Concrete observed installed path:** `C:\Users\Win\AppData\Local\Programs\APK Manager\shell_handler.dll`
- **Size:** 552,456 bytes
- **SHA-256:** `57F3C394087E5D6A7B2966CD40BFAA5CE7CDE8D6305AE78DC03F0F923DB93A31`

### Unsigned baseline DLL (same source, before test signing)

- **Path:** `E:\REPOS\GitHub\APK-Manager\submit\shell_handler.raw.dll`
- **Size:** 550,912 bytes
- **SHA-256:** `C88EDBA43C2D62D08F02935391E16DF383DBB4CEFD546094EBD5819570748DE1`

The unsigned baseline may be relevant if Kaspersky's quarantine event points to an earlier unsigned build.

### Test-signed installer containing the test-signed DLL

- **Path:** `E:\REPOS\GitHub\APK-Manager\installer\Output\APK-Manager-Setup-1.0.0.exe`
- **Size:** 2,303,720 bytes
- **SHA-256:** `07C99CB3614E8EC8E7EA24D86584EFDA7CE2DB0B3E11F10FBA208C4C6263B841`
- **Distribution name:** `APK-Manager-Setup-1.0.0.exe`
- **Installer verifies as Authenticode-signed** on this test machine.

### Hash manifest

- `submit\SHA256SUMS.txt`

## Build information

- Language: **Rust**, `cdylib`.
- Crate / component: `shell-handler`, part of **APK Manager**.
- Release profile: `opt-level = "s"`, LTO, `codegen-units = 1`, `strip`, `panic = "unwind"`.
- Build command used: `cargo build --release -p shell-handler`.
- Self-contained CRT; **no Visual C++ runtime dependency**.
- Authenticode digest algorithm: **SHA-256**.
- No third-party NuGet components. (Rust dependencies are only `apk-parse`, `apk-icon`, and `sha2` for cache-key hashing.)

## Signature status — please read

The test-signed DLL and installer contain **Authenticode** signatures verified as `Valid` on this test machine. **However, this is a self-signed TEST certificate, not a trusted commercial OV/EV publisher certificate.** The certificate was added only to `Cert:\CurrentUser\Root` for the current user so that `Get-AuthenticodeSignature` can validate it here.

- Certificate subject: `CN="APK Manager (TEST - certificado autofirmado, no confiable)"`
- Issuer: same test certificate (self-signed)
- Certificate thumbprint: `D2B3A0DEBFAADD958746DA2CD65C4EE35FCD8972`
- Code-signing EKU OID: `1.3.6.1.5.5.7.3.3`
- No timestamp-server certificate was used in this test.

A self-signed test certificate **does not establish publisher reputation**. This request is a false-positive / re-analysis request for the artifacts above, not a claim that production distribution already has a publicly trusted signature. For mass distribution, production artifacts should instead use a real OV/EV code-signing certificate, preferably with RFC 3161 timestamping.

## What `shell_handler.dll` does

`shell_handler.dll` is a small Windows Explorer COM icon handler. Explorer calls it to obtain an icon for a user-selected `.apk` file.

1. `IPersistFile::Load` receives the `.apk` file path from Explorer.
2. `IExtractIconW::GetIconLocation` returns a generated `.ico` path in a per-user cache.
3. If needed, it reads **only the target `.apk`**, reads Android launcher-icon metadata/resources, extracts the app icon, converts/scales it to ICO, and writes it to the cache.

Relevant shell registration is performed **outside the DLL**, by the installer / `register.bat`. Registration is per-user (`HKCU`), requires no administrator rights, registers COM CLSID `{B36A79CE-B243-42C8-9D13-C12BBB22BC60}`, attaches the `.apk` icon handler, and calls `SHChangeNotify(SHCNE_ASSOCCHANGED, ...)`. `unregister.bat` removes it.

COM CLSID: `{B36A79CE-B243-42C8-9D13-C12BBB22BC60}`

Registered server path: `%LOCALAPPDATA%\Programs\APK Manager\shell_handler.dll`

Registered server path in this test: `C:\Users\Win\AppData\Local\Programs\APK Manager\shell_handler.dll`

ProgID: `APK-Info`

`.apk` association: per-APK `IconHandler`, with `DefaultIcon=%1` preserved / restored according to `register.bat` / `unregister.bat`. The DLL does not itself write registry keys.

## Disk effects

- Reads the target `.apk` file.
- Creates directory `%LOCALAPPDATA%\APK-Manager\icons`, if needed.
- Writes generated cache files `<sha256-key>.ico` and temporary `<sha256-key>.tmp` files in that per-user cache.
- Writes cache entries atomically by writing `.tmp`, flushing it, then renaming `.tmp` to `.ico`.
- On failure, removes `.tmp`; generated icons fall back to Explorer's normal generic `.apk` icon.
- Does **not** extract a DLL payload, drop an executable, overwrite Windows system DLLs, or write payload files.
- The only PE file installed for this component is this `shell_handler.dll`, under the app directory `%LOCALAPPDATA%\Programs\APK Manager`, not under `System32` / `SysWOW64`, and not into Explorer's directory.

Cache key: SHA-256 of normalized lowercase `.apk` path + modification time + file size. Cache output filename itself is generated; it is not derived from user-controlled executable content.

## Exact exported functions

`dumpbin /exports` shows **only these two exports**:

1. `DllCanUnloadNow`
2. `DllGetClassObject`

No `DllMain` export is listed because `_DllMainCRTStartup` is the PE entry point; runtime `DllMain` is a callback, not an extra exported API. No registration-server exports such as `DllRegisterServer` / `DllUnregisterServer` are provided. No custom exported functions, proxies, forwarders, or shellcode entry points are provided.

## Actual imports / dependencies

Observed DLL dependents:

- `KERNEL32.dll`
- `ntdll.dll`
- `USER32.dll`
- `ole32.dll`
- `bcryptprimitives.dll`
- `api-ms-win-core-synch-l1-2-0.dll`

Relevant shell usage: `USER32` icon conversion / drawing APIs used internally as appropriate for ICO generation; `ole32` COM support. `bcryptprimitives` is Windows cryptographic/random runtime support, not an uploader or payload loader.

**No** `advapi32.dll`, `ws2_32.dll`, `wininet.dll`, `winhttp.dll`, `urlmon.dll`, `shell32.dll`, `mscoree.dll`, `vcruntime`, or process-injection DLLs are required.

## Negative source / binary audit

A source scan across all crates found **no occurrences** of any of:

- `RegSetValue*`, `RegCreateKey*`, `RegDeleteKey*`, `advapi32`, registry mutation
- `WinHttp*`, `InternetOpen`, `URLDownload`, `socket`, `connect`, network clients, telemetry
- `CreateProcess`, `ShellExecute`, `WinExec`, `CreateRemoteThread`
- `VirtualAlloc`, `VirtualProtect`, `WriteProcessMemory`
- `LoadLibrary`, `GetProcAddress`
- `SetWindowsHookEx`
- process hollowing / injection / persistence logic
- self-replication
- credential, browser, document, key, or secret harvesting
- ransomware / encryption payloads
- killing or restarting `explorer.exe`

Registration APIs in shell integration are limited to external setup / `register.bat`, which writes per-user Explorer registration; the DLL does not.

This component does **not** implement DLL search-order hijacking, DLL side-loading, DLL proxying, `AppInit_DLLs`, KnownDLLs changes, `Image File Execution Options`, COM hijacking, or process DLL injection. `Dllhijack` in the generic detection name may be triggered by heuristic recognition of a per-user in-proc COM server, hand-written native COM vtables, icon-file generation, or low prevalence; no actual hijacking behavior has been found in source or verified in runtime testing.

Kaspersky interference observed during testing: unsigned builds were quarantined/deleted. A later test-signed build was successfully restored and tested.

## Verification performed

### Signature

- `Get-AuthenticodeSignature` on `submit\shell_handler.dll`: **Valid**, `SignatureType=Authenticode`, SHA-256 test-signed.
- `Get-AuthenticodeSignature` on `APK-Manager-Setup-1.0.0.exe`: **Valid**, `SignatureType=Authenticode`.
- Installed `%LOCALAPPDATA%\Programs\APK Manager\shell_handler.dll`: **Valid**, SHA-256 identical to `submit\shell_handler.dll`.
- Installed DLL SHA-256: `57F3C394087E5D6A7B2966CD40BFAA5CE7CDE8D6305AE78DC03F0F923DB93A31`.

### Explorer A/B test

Tool: `tools\probe_icons.ps1`, two real `.apk` files.

- `E:\App dev\com.mananpa.angryparrots.apk`
- `E:\App dev\AudioVideoEditor_SIGNED_ALIGNED.apk`

**Handler off:**

```text
com.mananpa.angryparrots.apk              iIcon=50 type=[APK-Info Package] media=(175.5,201.3,219.4) colorful=23.2% distintos=104
AudioVideoEditor_SIGNED_ALIGNED.apk       iIcon=50 type=[APK-Info Package] media=(175.5,201.3,219.4) colorful=23.2% distintos=104
```

Both files showed the same generic/base icon.

**Handler on, test-signed DLL:**

```text
com.mananpa.angryparrots.apk              iIcon=50 type=[APK-Info Package] media=(97.7,105.2,164.5)  colorful=98.5% distintos=864
AudioVideoEditor_SIGNED_ALIGNED.apk       iIcon=54 type=[APK-Info Package] media=(195.8,107.8,52.5)  colorful=80.5% distintos=613
```

Each APK received its own extracted app icon. No Explorer kill or restart was used.

## Ready-to-paste message for Kaspersky

```text
Subject: False-positive re-analysis request: shell_handler.dll — VHO:Trojan.Win32.Dllhijack.gen

File uploaded: shell_handler.dll
SHA-256: 57F3C394087E5D6A7B2966CD40BFAA5CE7CDE8D6305AE78DC03F0F923DB93A31
Size: 552456 bytes
Product: APK Manager 1.0.0
Product URL / source contact: (owner can provide source review; no public URL is claimed in this test package)

Detection reported: VHO:Trojan.Win32.Dllhijack.gen
Affected component: shell_handler.dll
Installed per-user path: %LOCALAPPDATA%\Programs\APK Manager\shell_handler.dll
Concrete test path: C:\Users\Win\AppData\Local\Programs\APK Manager\shell_handler.dll
Build path observed in this test: E:\REPOS\GitHub\APK-Manager\target\release\shell_handler.dll (unsigned baseline); test-signed artifact supplied separately
Original test-signed source path: E:\REPOS\GitHub\APK-Manager\submit\shell_handler.dll

Kaspersky requested note / explanation:

APK Manager is a per-user Windows Explorer shell extension for Windows x64. shell_handler.dll is an in-process COM server implementing only IPersistFile and IExtractIconW for .apk files. Its purpose is to extract an application's launcher icon from an APK and provide Explorer with a generated per-file .ico. The handler does not display icons for malware, does not alter Explorer or Windows DLLs, does not choose which other DLLs Explorer loads, and does not hijack any DLL search path.

COM CLSID: {B36A79CE-B243-42C8-9D13-C12BBB22BC60}
ProgID: APK-Info
Registered server: %LOCALAPPDATA%\Programs\APK Manager\shell_handler.dll
Registration scope: HKCU per-user, no administrator rights, no DLL registration writes performed by the DLL itself
Registration trigger: separate register.bat / installer; SHChangeNotify(SHCNE_ASSOCCHANGED)
Unregistration: separate unregister.bat

COM exports: DllCanUnloadNow; DllGetClassObject
COM interfaces: IUnknown; IPersistFile; IExtractIconW

Behavior audit — no matches in source:
CreateProcess; ShellExecute; WinExec; CreateRemoteThread; VirtualAlloc; VirtualProtect; WriteProcessMemory; LoadLibrary; GetProcAddress; SetWindowsHookEx; RegSetValue; RegCreateKey; RegDeleteKey; WinHttp; InternetOpen; URLDownload; socket; connect; process injection; self-replication; persistence outside shell registration; secret/data harvesting.

Runtime dependencies observed: KERNEL32.dll; ntdll.dll; USER32.dll; ole32.dll; bcryptprimitives.dll; api-ms-win-core-synch-l1-2-0.dll. No advapi32, WinINet, WinHTTP, Winsock, Shell32, URLMON, CRT-VC runtime, or process-injection dependency.

Disk behavior: reads only the target APK supplied by Explorer. Generates per-APK icons in %LOCALAPPDATA%\APK-Manager\icons as <sha256-key>.ico. Writes a sibling <sha256-key>.tmp file and atomically renames it to .ico. Does not drop executables or overwrite system files. On error it removes .tmp and falls back to Explorer's generic icon.

Build: Rust release cdylib; self-contained CRT; no NuGet; APK parsing + icon conversion + cache-key SHA-256 only. Authenticode SHA-256 test signature. No timestamp in this test. Self-signed TEST certificate, not a trusted commercial OV/EV certificate. Certificate thumbprint: D2B3A0DEBFAADD958746DA2CD65C4EE35FCD8972. Signature status verified as Valid only for current user after adding the self-signed certificate to CurrentUser\Root.

Verification:
- Get-AuthenticodeSignature: Valid Authenticode on shell_handler.dll and APK-Manager-Setup-1.0.0.exe.
- dumpbin: only DllCanUnloadNow and DllGetClassObject exports.
- Explorer A/B test with two real APKs.
  Handler off: both files show identical generic icon.
  Handler on: com.mananpa.angryparrots.apk shows its own extracted icon; AudioVideoEditor_SIGNED_ALIGNED.apk shows a different extracted icon.
- Handler off output: both media=(175.5,201.3,219.4), colorful=23.2%, distintos=104.
- Handler on output: com.mananpa.angryparrots.apk media=(97.7,105.2,164.5), colorful=98.5%, distintos=864; AudioVideoEditor_SIGNED_ALIGNED.apk media=(195.8,107.8,52.5), colorful=80.5%, distintos=613.
- Full disassembly/source audit performed locally; no actual DLL hijacking, injection, or malware behavior found.
- Test installer package: E:\REPOS\GitHub\APK-Manager\installer\Output\APK-Manager-Setup-1.0.0.exe
- Test installer SHA-256: 07C99CB3614E8EC8E7EA24D86584EFDA7CE2DB0B3E11F10FBA208C4C6263B841
- Unsigned baseline SHA-256, if relevant: C88EDBA43C2D62D08F02935391E16DF383DBB4CEFD546094EBD5819570748DE1

Please re-analyze this object as a likely false positive. The detection name contains ".gen"; we are not requesting trust in a claimed commercial publisher, only verification that this native Explorer icon handler does not contain the malicious behavior suggested by VHO:Trojan.Win32.Dllhijack.gen. We can provide complete source code and rebuild instructions to Kaspersky if required.
```

## Final honesty notes

- This package does **not** claim that a self-signed certificate proves safety or clears Kaspersky.
- This package does **not** claim anything was submitted to Kaspersky; you must click **Submit to reanalyze**, provide your email, and click **Send**.
- This package does **not** claim production publisher reputation. Use a real OV/EV certificate for mass distribution after this test.
- No Explorer restart was performed in testing. Installation uses Inno Setup `restartreplace` / `uninsrestartdelete` for locked-file updates; it never kills `explorer.exe`.
- Kaspersky is installed and active in this environment; artifacts can still be removed unless Kaspersky allows / releases them or whitelists them while you reproduce.
