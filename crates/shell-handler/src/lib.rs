//! Icon handler COM de Explorer para `.apk`.
//!
//! Se carga **dentro de explorer.exe**, así que todo lo que puede fallar tiene
//! que fallar devolviendo un HRESULT, nunca panicando: por eso las entradas
//! con trabajo real pasan por [`guard`].
//!
//! Flujo que sigue el shell:
//!
//! 1. `IPersistFile::Load(ruta)` — nos dice qué fichero hay que mirar
//! 2. `IExtractIconW::GetIconLocation(buffer, cchMax, &idx, &flags)` — le
//!    devolvemos la ruta de un `.ico` ya generado (o `E_FAIL` si no hay icono)
//! 3. El shell extrae él mismo el HICON de esa ruta; si prefiere, nos llama a
//!    `ExtractIcon` y se lo damos nosotros
//!
//! La extracción es **síncrona** a propósito: la versión en C# la hacía en
//! segundo plano y devolvía `E_FAIL` la primera vez, con lo que el shell
//! descartaba el resultado y se quedaba con el genérico. Ver
//! [`extract::ensure_ico`] para el detalle de la caché.

#![allow(non_snake_case)]

mod com;
mod extract;

use com::*;
use core::ffi::c_void;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Lo que devolvemos en `pwFlags`. `GIL_PERINSTANCE` le dice al shell que cada
/// fichero puede tener icono distinto: sin él puede cachear un único icono para
/// toda la extensión y todos los APKs acabarían mostrando el mismo.
const ICON_LOCATION_FLAGS: u32 = GIL_PERINSTANCE;

/// Tamaño máximo de ruta que aceptamos al leer del shell.
const MAX_PATH_CHARS: usize = 32_768;

const IMAGE_ICON: u32 = 1;
const LR_LOADFROMFILE: u32 = 0x0010;

#[link(name = "user32")]
extern "system" {
    fn LoadImageW(
        hInst: *mut c_void,
        name: *const u16,
        type_: u32,
        cx: i32,
        cy: i32,
        fuLoad: u32,
    ) -> *mut c_void;
    fn DestroyIcon(hIcon: *mut c_void) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemAlloc(cb: usize) -> *mut c_void;
}

// ---------------------------------------------------------------------------
// Diagnóstico opcional
// ---------------------------------------------------------------------------
//
// Explorer no deja ver nada desde fuera, así que si existe
// `%LOCALAPPDATA%\APK-Manager\debug.flag` volcamos cada llamada a
// `handler.log`. Silencioso por defecto: sin el flag no hay ni un write.

fn debug_log(msg: &str) {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir());
    let dir = base.join("APK-Manager");
    if !dir.join("debug.flag").exists() {
        return;
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("handler.log"))
    {
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}

/// Captura cualquier panic para que no cruce la frontera FFI hacia explorer.
fn guard(f: impl FnOnce() -> HRESULT) -> HRESULT {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(hr) => hr,
        Err(_) => {
            debug_log("panic capturado");
            E_FAIL
        }
    }
}

// ---------------------------------------------------------------------------
// El objeto handler
// ---------------------------------------------------------------------------

#[repr(C)]
struct Handler {
    header: HandlerHeader,
    /// Ruta que nos pasó el shell. `None` = aún no nos ha dicho nada.
    file: Mutex<Option<String>>,
}

/// `IExtractIconW*` apunta al byte 0 del objeto.
unsafe fn from_extract(this: *mut c_void) -> *mut Handler {
    this as *mut Handler
}

/// `IPersistFile*` apunta al byte [`HandlerHeader::PERSIST_OFFSET`].
unsafe fn from_persist(this: *mut c_void) -> *mut Handler {
    (this as *mut u8).sub(HandlerHeader::PERSIST_OFFSET) as *mut Handler
}

unsafe fn destroy_handler(obj: *mut c_void) {
    debug_log("handler destruido");
    drop(Box::from_raw(obj as *mut Handler));
    release_server_lock();
}

fn lock_file(h: &Handler) -> Option<String> {
    h.file
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn set_file(h: &Handler, v: Option<String>) {
    *h.file.lock().unwrap_or_else(|e| e.into_inner()) = v;
}

// --- IUnknown --------------------------------------------------------------

unsafe extern "system" fn h_QI(this: *mut c_void, riid: *const Guid, ppv: *mut *mut c_void) -> HRESULT {
    qi_two_interfaces(this, riid, ppv, 0, HandlerHeader::PERSIST_OFFSET)
}

unsafe extern "system" fn h_QI_persist(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> HRESULT {
    qi_two_interfaces(
        this,
        riid,
        ppv,
        HandlerHeader::PERSIST_OFFSET,
        HandlerHeader::PERSIST_OFFSET,
    )
}

unsafe extern "system" fn h_AddRef(this: *mut c_void) -> u32 {
    add_ref_raw(this, 0)
}

unsafe extern "system" fn h_AddRef_persist(this: *mut c_void) -> u32 {
    add_ref_raw(this, HandlerHeader::PERSIST_OFFSET)
}

unsafe extern "system" fn h_Release(this: *mut c_void) -> u32 {
    release_raw(this, 0, destroy_handler)
}

unsafe extern "system" fn h_Release_persist(this: *mut c_void) -> u32 {
    release_raw(this, HandlerHeader::PERSIST_OFFSET, destroy_handler)
}

// --- IPersistFile ----------------------------------------------------------

unsafe extern "system" fn h_GetClassID(this: *mut c_void, pClassID: *mut Guid) -> HRESULT {
    guard(|| {
        let _ = this;
        if pClassID.is_null() {
            return E_POINTER;
        }
        *pClassID = CLSID_APK_ICON_HANDLER;
        S_OK
    })
}

unsafe extern "system" fn h_Load(
    this: *mut c_void,
    pszFileName: *const u16,
    _dwMode: u32,
) -> HRESULT {
    guard(|| {
        let h = &*from_persist(this);
        match read_wide(pszFileName, MAX_PATH_CHARS) {
            Some(p) => {
                debug_log(&format!("Load {p}"));
                set_file(h, Some(p));
                S_OK
            }
            None => {
                debug_log("Load sin ruta");
                E_INVALIDARG
            }
        }
    })
}

unsafe extern "system" fn h_Save(
    this: *mut c_void,
    pszFileName: *const u16,
    _fRemember: i32,
) -> HRESULT {
    guard(|| {
        // El shell suele usar `Load`, pero si llega por `Save` también tenemos
        // que quedarnos con la ruta: sin ella `GetIconLocation` no sabe qué
        // mirar y devuelve genérico.
        if let Some(p) = read_wide(pszFileName, MAX_PATH_CHARS) {
            debug_log(&format!("Save {p}"));
            set_file(&*from_persist(this), Some(p));
        }
        S_OK
    })
}

unsafe extern "system" fn h_SaveCompleted(
    _this: *mut c_void,
    _pszFileName: *const u16,
) -> HRESULT {
    S_OK
}

unsafe extern "system" fn h_GetCurFile(this: *mut c_void, ppszFileName: *mut *mut u16) -> HRESULT {
    guard(|| {
        if ppszFileName.is_null() {
            return E_POINTER;
        }
        *ppszFileName = core::ptr::null_mut();
        let h = &*from_persist(this);
        let Some(path) = lock_file(h) else {
            // Sin fichero asociado: documentado como S_FALSE + puntero nulo.
            return S_FALSE;
        };
        let units: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = units.len() * 2;
        let mem = CoTaskMemAlloc(bytes);
        if mem.is_null() {
            return E_OUTOFMEMORY;
        }
        core::ptr::copy_nonoverlapping(units.as_ptr(), mem as *mut u16, units.len());
        *ppszFileName = mem as *mut u16;
        S_OK
    })
}

// --- IExtractIconW ---------------------------------------------------------

/// Traduce el resultado de la extracción a algo que el shell pueda usar.
fn resolve_icon(file: &str) -> Result<PathBuf, &'static str> {
    extract::ensure_ico(Path::new(file)).map_err(|e| {
        debug_log(&format!("sin icono para {file}: {e}"));
        "no icono"
    })
}

unsafe extern "system" fn h_GetIconLocation(
    this: *mut c_void,
    _uFlags: u32,
    pszIconFile: *mut u16,
    cchMax: u32,
    piIndex: *mut i32,
    pwFlags: *mut u32,
) -> HRESULT {
    guard(|| {
        if pszIconFile.is_null() || cchMax == 0 {
            return E_INVALIDARG;
        }
        let h = &*from_extract(this);
        let Some(file) = lock_file(h) else {
            debug_log("GetIconLocation sin ruta cargada");
            return E_FAIL;
        };
        let ico = match resolve_icon(&file) {
            Ok(p) => p,
            Err(_) => return E_FAIL,
        };
        let s = ico.to_string_lossy().into_owned();
        // write_wide se corta en `cchMax`: si no cabe ni un carácter, mejor
        // fallar que devolver una ruta truncada que el shell descartará.
        if !write_wide(pszIconFile, cchMax, &s) {
            debug_log(&format!("ruta de icono demasiado larga para {cchMax}"));
            return E_FAIL;
        }
        if !piIndex.is_null() {
            *piIndex = 0;
        }
        if !pwFlags.is_null() {
            *pwFlags = ICON_LOCATION_FLAGS;
        }
        debug_log(&format!("GetIconLocation -> {s}"));
        S_OK
    })
}

unsafe fn load_icon(path: &Path, size: i32) -> *mut c_void {
    let units: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    LoadImageW(
        core::ptr::null_mut(),
        units.as_ptr(),
        IMAGE_ICON,
        size,
        size,
        LR_LOADFROMFILE,
    )
}

unsafe extern "system" fn h_ExtractIcon(
    this: *mut c_void,
    _uFlags: u32,
    phiconLarge: *mut *mut c_void,
    phiconSmall: *mut *mut c_void,
) -> HRESULT {
    guard(|| {
        if phiconLarge.is_null() && phiconSmall.is_null() {
            return E_INVALIDARG;
        }
        let h = &*from_extract(this);
        let Some(file) = lock_file(h) else {
            return E_FAIL;
        };
        let ico = match resolve_icon(&file) {
            Ok(p) => p,
            Err(_) => return E_FAIL,
        };

        let mut large: *mut c_void = core::ptr::null_mut();
        if !phiconLarge.is_null() {
            large = load_icon(&ico, 32);
            if large.is_null() {
                debug_log("ExtractIcon: LoadImage 32 falló");
                return E_FAIL;
            }
        }
        if !phiconSmall.is_null() {
            let small = load_icon(&ico, 16);
            if small.is_null() {
                if !large.is_null() {
                    DestroyIcon(large);
                }
                debug_log("ExtractIcon: LoadImage 16 falló");
                return E_FAIL;
            }
            *phiconSmall = small;
        }
        if !phiconLarge.is_null() {
            *phiconLarge = large;
        }
        S_OK
    })
}

// ---------------------------------------------------------------------------
// Tablas de virtual
// ---------------------------------------------------------------------------

static VTABLE_EXTRACT: IExtractIconWVtbl = IExtractIconWVtbl {
    base: IUnknownVtbl {
        QueryInterface: h_QI,
        AddRef: h_AddRef,
        Release: h_Release,
    },
    GetIconLocation: h_GetIconLocation,
    ExtractIcon: h_ExtractIcon,
};

static VTABLE_PERSIST: IPersistFileVtbl = IPersistFileVtbl {
    base: IUnknownVtbl {
        QueryInterface: h_QI_persist,
        AddRef: h_AddRef_persist,
        Release: h_Release_persist,
    },
    GetClassID: h_GetClassID,
    Load: h_Load,
    Save: h_Save,
    SaveCompleted: h_SaveCompleted,
    GetCurFile: h_GetCurFile,
};

/// Crea un handler con refcount 1 (lo consume el `CreateInstance`).
unsafe fn new_handler() -> *mut Handler {
    let h = Box::new(Handler {
        header: HandlerHeader {
            vtbl_extract: &VTABLE_EXTRACT,
            vtbl_persist: &VTABLE_PERSIST,
            refcount: AtomicU32::new(1),
        },
        file: Mutex::new(None),
    });
    add_server_lock();
    debug_log("handler creado");
    Box::into_raw(h)
}

// ---------------------------------------------------------------------------
// IClassFactory
// ---------------------------------------------------------------------------

#[repr(C)]
struct ClassFactory {
    vtbl: *const IClassFactoryVtbl,
    refcount: AtomicU32,
}

unsafe extern "system" fn cf_QI(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() {
        return E_POINTER;
    }
    *ppv = core::ptr::null_mut();
    if riid.is_null() {
        return E_INVALIDARG;
    }
    let id = *riid;
    if id == IID_ICLASSFACTORY || id == IID_IUNKNOWN {
        *ppv = this;
        let f = &*(this as *const ClassFactory);
        f.refcount.fetch_add(1, Ordering::Relaxed);
        S_OK
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn cf_AddRef(this: *mut c_void) -> u32 {
    (*(this as *const ClassFactory))
        .refcount
        .fetch_add(1, Ordering::Relaxed)
        + 1
}

unsafe extern "system" fn cf_Release(this: *mut c_void) -> u32 {
    let f = this as *mut ClassFactory;
    let prev = (*f).refcount.fetch_sub(1, Ordering::Release);
    if prev == 1 {
        core::sync::atomic::fence(Ordering::Acquire);
        drop(Box::from_raw(f));
        release_server_lock();
        0
    } else {
        prev - 1
    }
}

unsafe extern "system" fn cf_CreateInstance(
    this: *mut c_void,
    pUnkOuter: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> HRESULT {
    debug_log("CreateInstance llamado");
    guard(|| {
        let _ = &*(this as *const ClassFactory);
        if ppv.is_null() {
            return E_POINTER;
        }
        *ppv = core::ptr::null_mut();
        // Sin agregación: el shell no la pide para icon handlers, y soportarla
        // solo añade sitios donde devolver un puntero mal formado.
        if !pUnkOuter.is_null() {
            return CLASS_E_NOAGGREGATION;
        }
        if riid.is_null() {
            return E_INVALIDARG;
        }
        let obj = new_handler();
        let hr = h_QI(obj as *mut c_void, riid, ppv);
        // El QI hace su propio AddRef; si falló, soltamos nuestra referencia.
        if hr != S_OK {
            h_Release(obj as *mut c_void);
        }
        hr
    })
}

unsafe extern "system" fn cf_LockServer(_this: *mut c_void, fLock: i32) -> HRESULT {
    if fLock != 0 {
        add_server_lock();
    } else {
        release_server_lock();
    }
    S_OK
}

static VTABLE_FACTORY: IClassFactoryVtbl = IClassFactoryVtbl {
    base: IUnknownVtbl {
        QueryInterface: cf_QI,
        AddRef: cf_AddRef,
        Release: cf_Release,
    },
    CreateInstance: cf_CreateInstance,
    LockServer: cf_LockServer,
};

unsafe fn new_factory() -> *mut ClassFactory {
    let f = Box::new(ClassFactory {
        vtbl: &VTABLE_FACTORY,
        refcount: AtomicU32::new(1),
    });
    add_server_lock();
    Box::into_raw(f)
}

// ---------------------------------------------------------------------------
// Exportaciones de la DLL
// ---------------------------------------------------------------------------

/// Formatea un GUID en la notación canónica `XXXXXXXX-XXXX-XXXX-...`.
fn guid_txt(g: &Guid) -> String {
    format!(
        "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        g.data1, g.data2, g.data3,
        g.data4[0], g.data4[1], g.data4[2], g.data4[3],
        g.data4[4], g.data4[5], g.data4[6], g.data4[7]
    )
}

#[no_mangle]
pub extern "system" fn DllGetClassObject(
    rclsid: *const Guid,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> HRESULT {
    // Diagnostico: sin saber que riid pide el shell (y si aceptamos la
    // factory) no hay forma de distinguir "no me usan" de "fallamos al crear".
    let call = unsafe {
        let c = if rclsid.is_null() { "null".into() } else { guid_txt(&*rclsid) };
        let r = if riid.is_null() { "null".into() } else { guid_txt(&*riid) };
        format!("clsid={c} riid={r} ppv_null={}", ppv.is_null())
    };
    // `unsafe` explícito: a diferencia de los métodos de la interfaz (que son
    // `unsafe fn`), esta exportación es una `fn` segura.
    let hr = guard(|| unsafe {
        if ppv.is_null() {
            return E_POINTER;
        }
        *ppv = core::ptr::null_mut();
        if rclsid.is_null() || riid.is_null() {
            return E_INVALIDARG;
        }
        if *rclsid != CLSID_APK_ICON_HANDLER {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let f = new_factory() as *mut c_void;
        let hr = cf_QI(f, riid, ppv);
        if hr != S_OK {
            cf_Release(f);
        }
        hr
    });
    debug_log(&format!("DllGetClassObject {call} hr=0x{:08X}", hr as u32));
    hr
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if SERVER_LOCKS.load(Ordering::SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}

// `DllRegisterServer`/`DllUnregisterServer` no se exportan: el registro vive en
// `register.bat` y en el script de Inno Setup, para que no haya dos fuentes de
// verdad divergentes (le pasó a la versión C#).
