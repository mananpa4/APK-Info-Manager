; =====================================================================
; APK Manager - Asociacion de .apk + icono propio por fichero en Explorer
;
; Compilar:
;   "C:\Program Files\Inno Setup 7\ISCC.exe" installer\APK-Manager.iss
;
; Diseno (por usuario, sin UAC):
;   * PrivilegesRequired=lowest  -> no pide elevacion, instala en
;     {localappdata}\Programs\APK Manager y registra en HKCU.
;     Es lo mismo que hace register.bat a mano, asi que el resultado
;     en el registro es IDENTICO al que ya esta probado.
;   * NO hay seccion [Registry]: toda la integracion la hace
;     register.bat (que es la fuente de verdad y la que se ha
;     verificado con A/B). Repetir la receta aqui duplicaria la
;     logica y se desincronizaria.
;   * La DLL se instala con restartreplace y se borra con
;     uninsrestartdelete: Explorer se queda con shell_handler.dll
;     cargada aunque se desregiste, asi que sin estas banderas una
;     actualizacion o desinstalacion topa con el fichero bloqueado.
;     Matar explorer.exe desde el instalador quedaria feo ante
;     antivirus/SmartScreen, asi que se usa el mecanismo nativo.
; =====================================================================

#define MyAppName "APK Manager"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "APK Manager"
#define MyAppId "{9ED2F957-9926-44B0-8C24-9E74D21A58E4}"

; Donation buttons copied from CompactFiles (HomePage / SettingsPage).
#define PayPalDonationUrl "https://www.paypal.com/donate/?hosted_button_id=DVGCZBQZCAFYU"
#define BuyMeACoffeeUrl "https://buymeacoffee.com/mananpa4g"

[Setup]
AppId={{9ED2F957-9926-44B0-8C24-9E74D21A58E4}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=Output
OutputBaseFilename=APK-Manager-Setup-{#MyAppVersion}
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\icon.ico
UninstallDisplayName={#MyAppName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
VersionInfoVersion={#MyAppVersion}.0
VersionInfoProductVersion={#MyAppVersion}
VersionInfoProductName={#MyAppName}
VersionInfoCompany={#MyAppPublisher}

[Files]
; La DLL del icon handler. restartreplace = si esta bloqueada por
; Explorer (actualizacion), se sustituye al reiniciar en vez de fallar.
; uninsrestartdelete = mismo criterio al desinstalar.
Source: "..\target\release\shell_handler.dll"; DestDir: "{app}"; \
    Flags: ignoreversion restartreplace uninsrestartdelete

; register.bat / unregister.bat se instalan en {app} porque
; register.bat localiza la DLL con %~dp0 (su propia carpeta).
Source: "..\register.bat"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\unregister.bat"; DestDir: "{app}"; Flags: ignoreversion
Source: "icon.ico"; DestDir: "{app}"; Flags: ignoreversion

[Run]
; Ejecucion silenciosa y a la espera: escribe el CLSID, el IconHandler
; bajo la extension y el ProgID, y avisa a Explorer con SHChangeNotify.
Filename: "{app}\register.bat"; \
    Flags: runhidden waituntilterminated

[Code]
// Donation buttons copied from CompactFiles HomePage / SettingsPage.
procedure OpenPayPalDonation(Sender: TObject);
var
  ErrorCode: Integer;
begin
  if not ShellExec('open', '{#PayPalDonationUrl}', '', '', SW_SHOWNORMAL,
                   ewNoWait, ErrorCode) then
    MsgBox('Could not open PayPal. Please try this link in your browser:' + #13#10 +
           '{#PayPalDonationUrl}' + #13#10#13#10 + SysErrorMessage(ErrorCode),
           mbError, MB_OK);
end;

procedure OpenBuyMeACoffeeDonation(Sender: TObject);
var
  ErrorCode: Integer;
begin
  if not ShellExec('open', '{#BuyMeACoffeeUrl}', '', '', SW_SHOWNORMAL,
                   ewNoWait, ErrorCode) then
    MsgBox('Could not open Buy Me a Coffee. Please try this link in your browser:' + #13#10 +
           '{#BuyMeACoffeeUrl}' + #13#10#13#10 + SysErrorMessage(ErrorCode),
           mbError, MB_OK);
end;

procedure InitializeWizard;
var
  DonationPage: TWizardPage;
  PayPalButton, BuyMeACoffeeButton: TNewButton;
  ButtonWidth: Integer;
begin
  DonationPage := CreateCustomPage(wpFinished, 'Support APK Manager',
    'APK Manager is free. If it helped, consider a donation.');
  ButtonWidth := (DonationPage.SurfaceWidth - ScaleX(32)) div 2;

  PayPalButton := TNewButton.Create(DonationPage);
  PayPalButton.Parent := DonationPage.Surface;
  PayPalButton.Caption := 'Donate with PayPal';
  PayPalButton.Left := ScaleX(12);
  PayPalButton.Top := ScaleY(24);
  PayPalButton.Width := ButtonWidth;
  PayPalButton.Height := ScaleY(32);
  PayPalButton.OnClick := @OpenPayPalDonation;

  BuyMeACoffeeButton := TNewButton.Create(DonationPage);
  BuyMeACoffeeButton.Parent := DonationPage.Surface;
  BuyMeACoffeeButton.Caption := 'Buy me a coffee';
  BuyMeACoffeeButton.Left := PayPalButton.Left + ButtonWidth + ScaleX(12);
  BuyMeACoffeeButton.Top := ScaleY(24);
  BuyMeACoffeeButton.Width := ButtonWidth;
  BuyMeACoffeeButton.Height := ScaleY(32);
  BuyMeACoffeeButton.OnClick := @OpenBuyMeACoffeeDonation;
end;

// La DLL sigue cargada en Explorer aunque las claves ya no existan,
// asi que unregister.bat se lanza ANTES de que Inno borre ficheros.
// usUninstall = "la desinstalacion esta a punto de empezar": en ese
// punto {app}\unregister.bat todavia esta en disco.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
    if FileExists(ExpandConstant('{app}\unregister.bat')) then
      Exec(ExpandConstant('{app}\unregister.bat'), '', '', SW_HIDE,
           ewWaitUntilTerminated, ResultCode);
end;
