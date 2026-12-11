@ECHO OFF
REM ==========================================================
REM APK Manager - deshace lo que hizo register.bat
REM   * borra las claves Shellex\IconHandler (extension y ProgID)
REM   * borra la clase CLSID del handler
REM   * restaura el DefaultIcon y la asociacion .apk que habia
REM     antes (guardados por register.bat en HKCU\SOFTWARE\APK-Manager)
REM   * NO borra la cache de iconos extraidos (%LOCALAPPDATA%\APK-Manager)
REM
REM *** /reg:64 en TODAS las llamadas a reg.exe ***
REM Mismo motivo que en register.bat: HKCU\SOFTWARE\Classes\CLSID
REM esta redirigido por WOW64 y el desinstalador de 32 bits ve otra
REM vista. Sin /reg:64 el borrado "funciona" (exit 0 en las claves
REM compartidas) pero la CLSID queda viva en la vista de 64 bits,
REM que es la que consulta Explorer.
REM ==========================================================

setlocal EnableDelayedExpansion
set "CLSID={B36A79CE-B243-42C8-9D13-C12BBB22BC60}"

REM --- ProgID actual de .apk y estado guardado por register.bat -----
set "ASSOC=(none)"
for /f "tokens=1,2,*" %%A in ('reg query "HKCU\SOFTWARE\Classes\.apk" /ve /reg:64 2^>nul') do if not "%%C"=="" set "ASSOC=%%C"
set "PROGID=!ASSOC!"
if "!PROGID!"=="(none)" set "PROGID=APKManager.File"

set "BKASSOC=(none)"
for /f "tokens=1,2,*" %%A in ('reg query "HKCU\SOFTWARE\APK-Manager" /v BackupAPKAssoc /reg:64 2^>nul') do if not "%%C"=="" set "BKASSOC=%%C"
set "BKDI=(none)"
for /f "tokens=1,2,*" %%A in ('reg query "HKCU\SOFTWARE\APK-Manager" /v BackupDefaultIcon /reg:64 2^>nul') do if not "%%C"=="" set "BKDI=%%C"

ECHO APK Manager shell integration removal...
ECHO   ProgID: !PROGID!   (asociacion previa: !BKASSOC!)
ECHO.

REM --- quitar el handler -------------------------------------------
REG DELETE "HKCU\SOFTWARE\Classes\.apk\Shellex\IconHandler" /f /reg:64 >nul 2>nul
REG DELETE "HKCU\SOFTWARE\Classes\!PROGID!\Shellex\IconHandler" /f /reg:64 >nul 2>nul
REG DELETE "HKCU\SOFTWARE\Classes\.apk\ShellEx\{BB2E617C-0920-11D1-9A0B-00C04FC2D6C1}" /f /reg:64 >nul 2>nul
REG DELETE "HKCU\SOFTWARE\Classes\CLSID\!CLSID!" /f /reg:64 >nul 2>nul

REM --- restaurar DefaultIcon ---------------------------------------
REM Solo tocamos el DefaultIcon si hay backup: si alguien ejecuto
REM unregister.bat sin haber pasado por register.bat, lo dejamos
REM exactamente como estaba.
if not "!BKDI!"=="(none)" (
	if "!BKDI!"=="" (
		REG DELETE "HKCU\SOFTWARE\Classes\!PROGID!\DefaultIcon" /f /reg:64 >nul 2>nul
	) else (
		REG ADD "HKCU\SOFTWARE\Classes\!PROGID!\DefaultIcon" /ve /t REG_SZ /d "!BKDI!" /f /reg:64 >nul 2>nul
	)
)

REM --- restaurar la asociacion .apk --------------------------------
REM Solo la revertimos si nosotros fuimos quienes la creamos.
if "!ASSOC!"=="APKManager.File" if "!BKASSOC!"=="(none)" REG DELETE "HKCU\SOFTWARE\Classes\.apk" /ve /f /reg:64 >nul 2>nul

REM --- limpiar el backup y la clase que pudimos crear ---------------
REG DELETE "HKCU\SOFTWARE\APK-Manager" /f /reg:64 >nul 2>nul
REG DELETE "HKCU\SOFTWARE\Classes\APKManager.File\shell\open\command" /f /reg:64 >nul 2>nul
REG DELETE "HKCU\SOFTWARE\Classes\APKManager.File" /f /reg:64 >nul 2>nul

REM --- avisar a Explorer -------------------------------------------
powershell -NoProfile -ExecutionPolicy Bypass -Command "Add-Type -Namespace W -Name N -MemberDefinition '[DllImport(\"shell32.dll\")] public static extern void SHChangeNotify(uint e, uint f, IntPtr a, IntPtr b);'; [W.N]::SHChangeNotify(0x8000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)" >nul 2>nul

ECHO APK Manager shell integration removed.
exit /b 0
