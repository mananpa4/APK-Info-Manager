//! Puro COM: GUIDs, HRESULT y las **tablás de virtual declaradas a mano**.
//!
//! Se hace a mano y sin `windows-rs` por una razón concreta: el intento en C#
//! falló justo aquí. Un `StringBuilder` de .NET no respeta `cchMax` y una
//! declaración de interfaz con un método de más (o de menos) desplaza toda la
//! vtable, con lo que el shell acaba llamando a `Save` cuando quiere `Load`.
//! Aquí el layout es literalmente el de la cabecera de Windows:
//!
//! ```text
//! IExtractIconW  : QI, AddRef, Release, GetIconLocation, ExtractIcon
//! IPersistFile   : QI, AddRef, Release, GetClassID, Load, Save, SaveCompleted, GetCurFile
//! IClassFactory  : QI, AddRef, Release, CreateInstance, LockServer
//! ```
//!
//! Regla de recuperación del objeto: `IExtractIconW*` apunta al byte 0 del
//! objeto y `IPersistFile*` al byte 8 (después del primer puntero de vtable).

#![allow(non_snake_case)]

use core::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

pub type HRESULT = i32;

pub const S_OK: HRESULT = 0;
pub const S_FALSE: HRESULT = 1;
pub const E_FAIL: HRESULT = 0x8000_4005u32 as i32;
pub const E_NOINTERFACE: HRESULT = 0x8000_4002u32 as i32;
pub const E_INVALIDARG: HRESULT = 0x8007_0057u32 as i32;
pub const E_OUTOFMEMORY: HRESULT = 0x8007_000Eu32 as i32;
pub const CLASS_E_NOAGGREGATION: HRESULT = 0x8004_0110u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: HRESULT = 0x8004_0111u32 as i32;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `00000000-0000-0000-C000-000000000046`
pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0x0000_0000,
    data2: 0,
    data3: 0,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `0000010b-0000-0000-C000-000000000046`
pub const IID_IPERSISTFILE: Guid = Guid {
    data1: 0x0000_010b,
    data2: 0,
    data3: 0,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `000214FA-0000-0000-C000-000000000046`
pub const IID_IEXTRACTICONW: Guid = Guid {
    data1: 0x0002_14fa,
    data2: 0,
    data3: 0,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `00000001-0000-0000-C000-000000000046` (IClassFactory)
///
/// OJO: es `...0001`, no `...0114`. El shell de Windows pide este IID exacto
/// en `DllGetClassObject`; con el valor equivocado devolvíamos E_NOINTERFACE,
/// el shell se rendía y nunca llegaba a `CreateInstance`. Los tests propios no
/// lo pillaban porque repetían la misma constante errónea.
pub const IID_ICLASSFACTORY: Guid = Guid {
    data1: 0x0000_0001,
    data2: 0,
    data3: 0,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// CLSID del handler: `{B36A79CE-B243-42C8-9D13-C12BBB22BC60}`
///
/// CLSID propio de APK Manager, **distinto** al de la versión C#
/// (`{354E8DCE-...}`): así ambas pueden estar registradas a la vez y basta
/// cambiar el valor `Shellex\IconHandler` para hacer A/B, sin pisar el
/// registro del otro producto.
pub const CLSID_APK_ICON_HANDLER: Guid = Guid {
    data1: 0xB36A_79CE,
    data2: 0xB243,
    data3: 0x42C8,
    data4: [0x9D, 0x13, 0xC1, 0x2B, 0xBB, 0x22, 0xBC, 0x60],
};

// ---------------------------------------------------------------------------
// Banderas de IExtractIcon
// ---------------------------------------------------------------------------

/// El shell ya no debe intentar extraer del fichero devuelto.
#[allow(dead_code)] // documentan el espacio de banderas completo
pub const GIL_NOTFILENAME: u32 = 0x0001;
#[allow(dead_code)]
pub const GIL_PERCLASS: u32 = 0x0002;
/// Cada fichero puede tener icono distinto: evita que el shell cachee uno solo
/// para toda la extensión.
pub const GIL_PERINSTANCE: u32 = 0x0004;
#[allow(dead_code)]
pub const GIL_SIMULATEDOC: u32 = 0x0008;
#[allow(dead_code)]
pub const GIL_DONTCACHE: u32 = 0x0010;

// ---------------------------------------------------------------------------
// Tablas de virtual
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct IUnknownVtbl {
    pub QueryInterface: unsafe extern "system" fn(
        this: *mut c_void,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> HRESULT,
    pub AddRef: unsafe extern "system" fn(this: *mut c_void) -> u32,
    pub Release: unsafe extern "system" fn(this: *mut c_void) -> u32,
}

#[repr(C)]
pub struct IExtractIconWVtbl {
    pub base: IUnknownVtbl,
    /// Escribe la ruta del icono en `pszIconFile` (**máximo `cchMax` WCHARs**,
    /// contando el NUL) y devuelve índice + banderas.
    pub GetIconLocation: unsafe extern "system" fn(
        this: *mut c_void,
        uFlags: u32,
        pszIconFile: *mut u16,
        cchMax: u32,
        piIndex: *mut i32,
        pwFlags: *mut u32,
    ) -> HRESULT,
    /// Devuelve los HICON directamente cuando el shell no quiere extraer él.
    pub ExtractIcon: unsafe extern "system" fn(
        this: *mut c_void,
        uFlags: u32,
        phiconLarge: *mut *mut c_void,
        phiconSmall: *mut *mut c_void,
    ) -> HRESULT,
}

#[repr(C)]
pub struct IPersistFileVtbl {
    pub base: IUnknownVtbl,
    pub GetClassID:
        unsafe extern "system" fn(this: *mut c_void, pClassID: *mut Guid) -> HRESULT,
    pub Load: unsafe extern "system" fn(
        this: *mut c_void,
        pszFileName: *const u16,
        dwMode: u32,
    ) -> HRESULT,
    pub Save: unsafe extern "system" fn(
        this: *mut c_void,
        pszFileName: *const u16,
        fRemember: i32,
    ) -> HRESULT,
    pub SaveCompleted:
        unsafe extern "system" fn(this: *mut c_void, pszFileName: *const u16) -> HRESULT,
    pub GetCurFile:
        unsafe extern "system" fn(this: *mut c_void, ppszFileName: *mut *mut u16) -> HRESULT,
}

#[repr(C)]
pub struct IClassFactoryVtbl {
    pub base: IUnknownVtbl,
    pub CreateInstance: unsafe extern "system" fn(
        this: *mut c_void,
        pUnkOuter: *mut c_void,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> HRESULT,
    pub LockServer: unsafe extern "system" fn(this: *mut c_void, fLock: i32) -> HRESULT,
}

// ---------------------------------------------------------------------------
// Utilidades compartidas
// ---------------------------------------------------------------------------

/// Lee una cadena UTF-16 terminada en NUL de un puntero COM, con tope.
///
/// Un manifest corrupto o un puntero basura no debe tumbar explorer.exe.
pub unsafe fn read_wide(ptr: *const u16, max: usize) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let mut v = Vec::new();
    let mut i = 0usize;
    while i < max {
        let c = *ptr.add(i);
        if c == 0 {
            break;
        }
        v.push(c);
        i += 1;
    }
    if v.is_empty() {
        return None;
    }
    Some(String::from_utf16_lossy(&v))
}

/// Copia una ruta al buffer del shell **respetando `cchMax`** (que incluye el
/// NUL). Devuelve `false` si no cabe nada.
///
/// Este es exactamente el punto donde la versión C# fallaba: .NET dimensiona
/// el `StringBuilder` por su propia capacidad y no por `cchMax`, así que el
/// shell recibía una ruta truncada o vacía y la descartaba.
pub unsafe fn write_wide(dst: *mut u16, cch_max: u32, src: &str) -> bool {
    if dst.is_null() || cch_max == 0 {
        return false;
    }
    let max = (cch_max as usize).saturating_sub(1);
    let units: Vec<u16> = src.encode_utf16().collect();
    let n = units.len().min(max);
    if n == 0 {
        return false;
    }
    for (i, u) in units[..n].iter().enumerate() {
        *dst.add(i) = *u;
    }
    *dst.add(n) = 0;
    true
}

/// Contador de servidores vivos para `DllCanUnloadNow`.
pub static SERVER_LOCKS: AtomicU32 = AtomicU32::new(0);

pub fn add_server_lock() {
    SERVER_LOCKS.fetch_add(1, Ordering::SeqCst);
}

pub fn release_server_lock() {
    // Saturando en 0: un `fetch_sub` ciegado dejaría el contador en u32::MAX
    // y `DllCanUnloadNow` nunca devolvería S_OK.
    let mut cur = SERVER_LOCKS.load(Ordering::SeqCst);
    while cur > 0 {
        match SERVER_LOCKS.compare_exchange_weak(
            cur,
            cur - 1,
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(_) => return,
            Err(v) => cur = v,
        }
    }
}

/// `QueryInterface` genérico para nuestro objeto de dos interfaces.
///
/// `base` es el desplazamiento al que apunta el `this` recibido: **0** si la
/// llamada llegó por `IExtractIconW*` y **8** si llegó por `IPersistFile*`.
/// Olvidarse de esto hace que `QI` devuelva un puntero desplazado y el shell
/// llame a `GetClassID` interpretándolo como `GetIconLocation`.
pub unsafe fn qi_two_interfaces(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
    base: usize,
    offset_b: usize,
) -> HRESULT {
    if ppv.is_null() {
        return E_POINTER;
    }
    *ppv = core::ptr::null_mut();
    if riid.is_null() {
        return E_INVALIDARG;
    }
    let obj = (this as *mut u8).sub(base) as *mut c_void;
    let id = *riid;
    if id == IID_IEXTRACTICONW || id == IID_IUNKNOWN {
        *ppv = obj;
    } else if id == IID_IPERSISTFILE {
        *ppv = (obj as *mut u8).add(offset_b) as *mut c_void;
    } else {
        return E_NOINTERFACE;
    }
    // El AddRef siempre se hace sobre la cabecera del objeto (offset 0).
    add_ref_raw(obj, 0);
    S_OK
}

pub const E_POINTER: HRESULT = 0x8000_4003u32 as i32;

/// `AddRef` con recuperación por desplazamiento (`offset == 0` para
/// `IExtractIconW`, `8` para `IPersistFile`).
pub unsafe fn add_ref_raw(this: *mut c_void, offset: usize) -> u32 {
    let obj = (this as *mut u8).sub(offset) as *const HandlerHeader;
    (*obj).refcount.fetch_add(1, Ordering::Relaxed) + 1
}

/// `Release` con recuperación por desplazamiento. Si llega a 0, delega en
/// `destroy` para que el dueño del tipo concreto libere el `Box` completo
/// (aquí solo conocemos la cabecera, y soltarla dejaría vivas sus `Mutex`).
pub unsafe fn release_raw(
    this: *mut c_void,
    offset: usize,
    destroy: unsafe fn(*mut c_void),
) -> u32 {
    let obj = (this as *mut u8).sub(offset);
    let header = obj as *const HandlerHeader;
    let prev = (*header).refcount.fetch_sub(1, Ordering::Release);
    if prev == 1 {
        core::sync::atomic::fence(Ordering::Acquire);
        destroy(obj as *mut c_void);
        0
    } else {
        prev - 1
    }
}

/// Primeros campos comunes de todo objeto nuestro: la cabecera de `IUnknown`
/// vive en offset 0 y el contador detrás de las dos vtables.
#[repr(C)]
pub struct HandlerHeader {
    pub vtbl_extract: *const IExtractIconWVtbl,
    pub vtbl_persist: *const IPersistFileVtbl,
    pub refcount: AtomicU32,
}

impl HandlerHeader {
    /// Desplazamiento de `IPersistFile*` dentro del objeto.
    pub const PERSIST_OFFSET: usize = core::mem::size_of::<*const IExtractIconWVtbl>();
}
