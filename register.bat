@ECHO OFF
REM ==========================================================
REM APK Manager - integracion con el shell de Windows
REM   * cada .apk muestra SU PROPIO icono de app en Explorer
REM   * usuario (HKCU): no hace falta administrador
REM   * NO cambia con que programa se abre .apk al hacer doble
REM     clic: reutiliza el ProgID que ya tenga asignado
REM
REM La receta (Shellex\IconHandler bajo la extension Y bajo el
REM ProgID, DefaultIcon=%1, InProcServer32 nativo con
REM ThreadingModel=Both) es la misma que ya funciona con la
REM version C#, con dos cambios:
REM   - CLSID propio de APK Manager, para poder hacer A/B con la
REM     version C# sin pisar su registro
REM   - InProcServer32 apunta DIRECTAMENTE a la DLL nativa, sin
REM     mscoree.dll / Assembly / Class / CodeBase (eso es
REM     registro de .NET, aqui sobra y estorbaria)
REM
REM Antes de tocar nada se guarda el estado previo en
REM HKCU\SOFTWARE\APK-Manager para que unregister.bat pueda
REM revertirlo. Solo se guarda la PRIMERA vez: re-ejecutar este
REM script no debe sobrescribir el backup con "%1".
REM
REM *** /reg:64 en TODAS las llamadas a reg.exe ***
REM HKCU\SOFTWARE\Classes\CLSID esta REDIRIGIDO por WOW64: un
REM reg.exe de 32 bits (el que lanza el instalador/desinstalador
REM de 32 bits) ve y escribe OTRA vista, y Explorer -que es de
REM 64 bits- nunca la consulta. Sin /reg:64 la instalacion
REM "funciona" pero el handler no se registra donde importa.
REM Las demas claves (.apk, APK-Info) son compartidas, asi que
REM /reg:64 no les hace nada distinto: solo fija la vista.
REM ==========================================================

setlocal EnableDelayedExpansion
set "CLSID={B36A79CE-B243-42C8-9D13-C12BBB22BC60}"
set "APPDIR=%~dp0"

REM --- localizar la DLL del handler ---------------------------------
set "DLL="
if exist "%APPDIR%shell_handler.dll" set "DLL=%APPDIR%shell_handler.dll"
if not defined DLL if exist "%APPDIR%target\release\shell_handler.dll" set "DLL=%APPDIR%target\release\shell_handler.dll"
if not defined DLL if exist "%APPDIR%target\debug\shell_handler.dll" set "DLL=%APPDIR%target\debug\shell_handler.dll"
if not defined DLL (
	ECHO shell_handler.dll not found - nothing registered.
	exit /b 1
)

ECHO APK Manager shell integration...
ECHO   DLL: !DLL!
ECHO.

REM --- ProgID que .apk ya tiene asignado ---------------------------
REM No lo cambiamos: si tocamos la asociacion, el doble clic dejaria
REM de abrir lo que el usuario tenia configurado.
REM "(none)" es un marcador imposible como ProgID real.
set "ASSOC=(none)"
for /f "tokens=1,2,*" %%A in ('reg query "HKCU\SOFTWARE\Classes\.apk" /ve /reg:64 2^>nul') do if not "%%C"=="" set "ASSOC=%%C"
set "PROGID=!ASSOC!"
if "!PROGID!"=="(none)" set "PROGID=APKManager.File"
ECHO   ProgID: !PROGID!
ECHO.

REM --- backup del estado original (solo la primera vez) ------------
REG QUERY "HKCU\SOFTWARE\APK-Manager" /v BackupAPKAssoc /reg:64 >nul 2>nul
if errorlevel 1 (
	set "PREVDI=(none)"
	for /f "tokens=1,2,*" %%A in ('reg query "HKCU\SOFTWARE\Classes\!PROGID!\DefaultIcon" /ve /reg:64 2^>nul') do if not "%%C"=="" set "PREVDI=%%C"
	REG ADD "HKCU\SOFTWARE\APK-Manager" /v BackupAPKAssoc /t REG_SZ /d "!ASSOC!" /f /reg:64 >nul 2>nul
	REG ADD "HKCU\SOFTWARE\APK-Manager" /v BackupDefaultIcon /t REG_SZ /d "!PREVDI!" /f /reg:64 >nul 2>nul
)

REM --- clase COM: servidor in-process NATIVO -----------------------
REM El path va tal cual en el valor por defecto. ThreadingModel=Both
REM porque el shell lo pregunta desde el hilo de interfaz y desde
REM worker threads.
REG ADD "HKCU\SOFTWARE\Classes\CLSID\!CLSID!" /ve /t REG_SZ /d "APK Manager icon handler" /f /reg:64 >nul 2>nul
REG ADD "HKCU\SOFTWARE\Classes\CLSID\!CLSID!\InprocServer32" /ve /t REG_SZ /d "!DLL!" /f /reg:64 >nul 2>nul
REG ADD "HKCU\SOFTWARE\Classes\CLSID\!CLSID!\InprocServer32" /v ThreadingModel /t REG_SZ /d "Both" /f /reg:64 >nul 2>nul

REM --- handler bajo la extension -----------------------------------
REM NOTA: {BB2E617C-0920-11D1-9A0B-00C04FC2D6C1} es la categoria de
REM miniaturas, NO la de iconos. No usarla aqui.
REG ADD "HKCU\SOFTWARE\Classes\.apk\Shellex\IconHandler" /ve /t REG_SZ /d "!CLSID!" /f /reg:64 >nul 2>nul
REG DELETE "HKCU\SOFTWARE\Classes\.apk\ShellEx\{BB2E617C-0920-11D1-9A0B-00C04FC2D6C1}" /f /reg:64 >nul 2>nul

REM --- clase APKManager.File (por si .apk no tenia asociacion) -----
REG ADD "HKCU\SOFTWARE\Classes\APKManager.File" /ve /t REG_SZ /d "APK Package" /f /reg:64 >nul 2>nul
if exist "!APPDIR!apkmanager.exe" REG ADD "HKCU\SOFTWARE\Classes\APKManager.File\shell\open\command" /ve /t REG_SZ /d "\"!APPDIR!apkmanager.exe\" \"%%1\"" /f /reg:64 >nul 2>nul

REM --- solo reclamamos la asociacion si nadie la tenia -------------
if "!ASSOC!"=="(none)" REG ADD "HKCU\SOFTWARE\Classes\.apk" /ve /t REG_SZ /d "APKManager.File" /f /reg:64 >nul 2>nul

REM --- handler bajo el ProgID --------------------------------------
REM DefaultIcon DEBE ser "%1": con un DefaultIcon apuntando a un
REM fichero estatico el shell nunca llega a consultar el handler.
REG ADD "HKCU\SOFTWARE\Classes\!PROGID!\DefaultIcon" /ve /t REG_SZ /d "%%1" /f /reg:64 >nul 2>nul
REG ADD "HKCU\SOFTWARE\Classes\!PROGID!\Shellex\IconHandler" /ve /t REG_SZ /d "!CLSID!" /f /reg:64 >nul 2>nul
REG DELETE "HKCU\SOFTWARE\Classes\!PROGID!\ShellEx\{BB2E617C-0920-11D1-9A0B-00C04FC2D6C1}" /f /reg:64 >nul 2>nul

REM --- pedir a Explorer que recargue asociaciones e iconos ----------
powershell -NoProfile -ExecutionPolicy Bypass -Command "Add-Type -Namespace W -Name N -MemberDefinition '[DllImport(\"shell32.dll\")] public static extern void SHChangeNotify(uint e, uint f, IntPtr a, IntPtr b);'; [W.N]::SHChangeNotify(0x8000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)" >nul 2>nul

ECHO.
ECHO APK Manager shell integration completed!
exit /b 0
