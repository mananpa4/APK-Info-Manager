//! Caché de iconos en disco y extracción síncrona.
//!
//! El shell puede llamar a `GetIconLocation` desde el hilo de interfaz, así que
//! el camino rápido tiene que ser **instantáneo**: si el `.ico` ya está en la
//! caché, devolvemos la ruta sin abrir el APK. Solo la primera vez por fichero
//! se paga el coste real (leer `AndroidManifest.xml` + `resources.arsc`,
//! decodificar el PNG y reescalarlo).
//!
//! La clave es `SHA-256(ruta + mtime + tamaño)`: si el APK cambia, cambia la
//! clave y se regenera, sin tener que comparar nada.
//!
//! Escritura **atómica** (`*.tmp` + `rename`): dos hilos extrayendo el mismo
//! APK a la vez no pueden dejar un `.ico` a medias.

use apk_icon::extract_ico;
use apk_parse::Apk;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Carpeta de caché: `%LOCALAPPDATA%\APK-Manager\icons`.
pub fn cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir());
    base.join("APK-Manager").join("icons")
}

/// Prefijo extendido `\\?\` para rutas que rozan el techo de 260 caracteres.
///
/// Rust **no** lo añade solo, y un APK en una carpeta profunda abriría con
/// `File::open` normal y fallaría. Solo se aplica a rutas absolutas ya con
/// forma Win32 (no a las que ya empiecen por `\\?\` o `\\.\`).
fn extended(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if s.len() < 240 || s.starts_with(r"\\?\") || s.starts_with(r"\\.\") {
        return path.to_path_buf();
    }
    if s.starts_with(r"\\") {
        // UNC: `\\server\share\...` -> `\\?\UNC\server\share\...`
        PathBuf::from(format!(r"\\?\UNC\{}", &s[2..]))
    } else {
        PathBuf::from(format!(r"\\?\{s}"))
    }
}

/// Firma del fichero APK: ruta normalizada + mtime + tamaño.
fn signature(apk_path: &Path) -> Option<String> {
    let meta = fs::metadata(extended(apk_path)).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    // Windows no distingue mayúsculas de minúsculas: sin normalizar, `App.apk`
    // y `app.apk` ocuparían dos entradas distintas de la misma caché.
    let path = apk_path.to_string_lossy().to_lowercase();
    let mut h = Sha256::new();
    h.update(path.as_bytes());
    h.update(mtime.to_le_bytes());
    h.update(meta.len().to_le_bytes());
    // El renderer también forma parte de la clave: nunca reutilizar `.ico` crudos
    // o de una versión anterior de Liquid Glass Light con la misma ruta/mtime/size.
    h.update(b"renderer=");
    h.update(apk_icon::RENDERER_ID.as_bytes());
    h.update(b";style=liquid-glass-light-v1");
    Some(hex(&h.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// Un `.ico` solo es válido si empieza por `ICONDIR` de icono.
///
/// Se leen **4 bytes**, no el fichero entero: esto se ejecuta en cada llamada
/// del shell y los `.ico` pesan decenas de KB.
fn looks_like_ico(path: &Path) -> bool {
    use std::io::Read;
    let mut b = [0u8; 4];
    match fs::File::open(path) {
        Ok(mut f) => f.read_exact(&mut b).is_ok() && b == [0, 0, 1, 0],
        Err(_) => false,
    }
}

/// Devuelve la ruta del `.ico` del APK, creándolo si no existe.
///
/// `Err` significa que no hay icono extraíble: el caller debe devolver `E_FAIL`
/// y dejar que el shell muestre su genérico, en vez de inventar una ruta.
pub fn ensure_ico(apk_path: &Path) -> Result<PathBuf, String> {
    let sig = signature(apk_path).ok_or_else(|| {
        format!("no puedo stat {}", apk_path.display())
    })?;
    let dir = cache_dir();
    let ico = dir.join(format!("{sig}.ico"));

    // Camino rápido: ya extraído antes (y sigue siendo un ICO de verdad).
    if ico.is_file() && looks_like_ico(&ico) {
        return Ok(ico);
    }

    let _ = fs::create_dir_all(&dir);

    let apk = Apk::open(&extended(apk_path))
        .map_err(|e| format!("no abro el APK: {e}"))?;
    let bytes = extract_ico(&apk).map_err(|e| format!("sin icono: {e}"))?;
    if bytes.len() < 6 {
        return Err("el .ico generado está vacío".into());
    }

    // Escritura atómica: si dos hilos llegan a la vez, ambos escriben el mismo
    // contenido y el rename gana el último; nunca queda un fichero a medias.
    let tmp = dir.join(format!("{sig}.tmp"));
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("creo {tmp:?}: {e}"))?;
        f.write_all(&bytes).map_err(|e| format!("escribo: {e}"))?;
        f.sync_all().ok();
    }
    // `rename` ya no falla si el destino existe en Windows, pero por si acaso
    // no destruimos el que había antes de poder sustituirlo.
    if let Err(e) = fs::rename(&tmp, &ico) {
        let _ = fs::remove_file(&tmp);
        if ico.is_file() && looks_like_ico(&ico) {
            return Ok(ico);
        }
        return Err(format!("no guardo la caché: {e}"));
    }

    Ok(ico)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extended_leaves_short_paths_alone() {
        let p = Path::new(r"C:\temp\short.apk");
        assert_eq!(extended(p), p);
    }

    #[test]
    fn extended_prefixes_long_absolute_paths() {
        let long = format!(r"C:\{}", "a".repeat(300));
        let out = extended(Path::new(&long));
        assert!(out.to_string_lossy().starts_with(r"\\?\"), "{out:?}");
    }

    #[test]
    fn extended_handles_unc() {
        let long = format!(r"\\server\share\{}", "b".repeat(300));
        let out = extended(Path::new(&long));
        assert!(out.to_string_lossy().starts_with(r"\\?\UNC\"), "{out:?}");
    }

    #[test]
    fn signature_is_stable_and_distinct() {
        // Un fichero que exista de verdad en el sistema.
        let me = std::env::current_exe().expect("current_exe");
        let a = signature(&me).expect("firma");
        let b = signature(&me).expect("firma");
        assert_eq!(a, b);
        assert_eq!(a.len(), 64); // sha256 en hex
        let other = signature(Path::new(r"C:\no\existe\apk.apk"));
        assert!(other.is_none());
    }
}
