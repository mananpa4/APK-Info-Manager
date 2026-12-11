//! Lector de `resources.arsc` — la tabla que resuelve `0x7f030000` a
//! `mipmap/ic_launcher`.
//!
//! Formato (little-endian):
//!
//! ```text
//! ResTable_header { u16 type=0x0002, u16 headerSize, u32 size, u32 packageCount }
//!   ResStringPool            <- cadenas globales (no las necesitamos)
//!   ResTable_package { u16 type=0x0200, … }   <- uno por paquete
//!     u32 id
//!     u16[128] name          <- "com.example"
//!     u32 typeStrings        <- offset desde el inicio del paquete
//!     u32 lastPublicType
//!     u32 keyStrings         <- offset desde el inicio del paquete
//!     u32 lastPublicKey
//!     ResStringPool types    <- "layout", "mipmap", "string"…
//!     ResStringPool keys     <- "ic_launcher", "app_name"…
//!     ResTable_type …        <- chunks por configuración (no los necesitamos
//!                                para resolver id -> nombre)
//! ```
//!
//! Un ID de recurso se lee como `0xPPTTEEEE`:
//! `PP` = paquete, `TT` = índice de tipo (1-based), `EEEE` = índice de clave.
//! Por eso **no** hace falta parsear las entradas: con las dos tablas de
//! cadenas basta para saber que `0x7f030000` es `mipmap/ic_launcher`.

use crate::axml::parse_string_pool;
use std::collections::HashMap;
use std::fmt;

const RES_TABLE_TYPE: u16 = 0x0002;
const RES_TABLE_PACKAGE_TYPE: u16 = 0x0200;
const RES_TABLE_TYPE_TYPE: u16 = 0x0201;
/// `ResTable_entry` cuyo offset es este valor significa "sin entrada".
const NO_ENTRY: u32 = 0xFFFF_FFFF;

/// Tamaño mínimo de `ResTable_package` hasta `typeStrings` (8+4+256).
const PKG_HEADER_MIN: usize = 268;

#[derive(Debug)]
pub enum ArscError {
    Truncated(&'static str),
    BadMagic(u16),
    NoPackages,
}

impl fmt::Display for ArscError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArscError::Truncated(w) => write!(f, "resources.arsc truncado cerca de: {w}"),
            ArscError::BadMagic(t) => write!(f, "resources.arsc: tipo inesperado 0x{t:04x}"),
            ArscError::NoPackages => write!(f, "resources.arsc: sin bloques de paquete"),
        }
    }
}

impl std::error::Error for ArscError {}

/// Un paquete de recursos (normalmente uno, id `0x7f`).
#[derive(Debug, Clone)]
pub struct Package {
    pub id: u8,
    /// Nombre del paquete (`com.mananpa.angryparrots`).
    pub name: String,
    /// `types[i]` es el nombre del tipo con id `i + 1`.
    pub types: Vec<String>,
    /// `keys[i]` es el nombre de la clave con índice `i`.
    pub keys: Vec<String>,
    /// `(id_del_tipo, índice_de_entrada) -> índice en `keys`.
    ///
    /// **No** vale con usar `keys[entrada]`: el pool de claves es global y
    /// acumula las de todos los tipos en orden, así que la entrada 0 de
    /// `mipmap` no es `keys[0]` (eso es la entrada 0 del primer tipo, `attr`).
    /// Hay que leer el campo `key` de cada `ResTable_entry`.
    entry_keys: HashMap<(u8, u32), u32>,
}

impl Package {
    /// Resuelve `0xPPTTEEEE` a `(tipo, clave)`.
    pub fn resolve(&self, res_id: u32) -> Option<(&str, &str)> {
        let type_idx = ((res_id >> 16) & 0xff) as u8;
        let entry_idx = res_id & 0xffff;
        if type_idx == 0 {
            return None;
        }
        let type_name = self.types.get(type_idx as usize - 1)?;
        // Primera opción: la tabla entrada -> clave leída de los chunks.
        // Segunda: el orden directo (válido solo si el tipo es el primero).
        let key_idx = self
            .entry_keys
            .get(&(type_idx, entry_idx as u32))
            .copied()
            .unwrap_or(entry_idx);
        let key_name = self.keys.get(key_idx as usize)?;
        Some((type_name.as_str(), key_name.as_str()))
    }
}

#[derive(Debug, Clone)]
pub struct Arsc {
    pub packages: Vec<Package>,
}

fn u16_at(data: &[u8], off: usize) -> Option<u16> {
    data.get(off..off + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(data: &[u8], off: usize) -> Option<u32> {
    data.get(off..off + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

impl Arsc {
    pub fn parse(data: &[u8]) -> Result<Arsc, ArscError> {
        if data.len() < 12 {
            return Err(ArscError::Truncated("cabecera"));
        }
        let root_type = u16_at(data, 0).ok_or(ArscError::Truncated("tipo"))?;
        if root_type != RES_TABLE_TYPE {
            return Err(ArscError::BadMagic(root_type));
        }
        let header_size = u16_at(data, 2).ok_or(ArscError::Truncated("headerSize"))? as usize;
        if header_size < 12 || header_size > data.len() {
            return Err(ArscError::Truncated("headerSize"));
        }

        // Los bloques de paquete vienen tras la cabecera + la pool global.
        let mut packages = Vec::new();
        let mut off = header_size;
        while off + 8 <= data.len() {
            let ctype = match u16_at(data, off) {
                Some(t) => t,
                None => break,
            };
            let csize = match u32_at(data, off + 4) {
                Some(s) => s as usize,
                None => break,
            };
            if csize < 8 || off + csize > data.len() {
                break;
            }
            if ctype == RES_TABLE_PACKAGE_TYPE {
                if let Ok(p) = parse_package(data, off, csize) {
                    packages.push(p);
                }
            }
            off += csize;
        }

        if packages.is_empty() {
            return Err(ArscError::NoPackages);
        }
        Ok(Arsc { packages })
    }

    /// Busca `(tipo, clave)` en todos los paquetes.
    pub fn resolve(&self, res_id: u32) -> Option<(&str, &str)> {
        let pkg_id = ((res_id >> 24) & 0xff) as u8;
        // Prefiere el paquete con ese id; si no, prueba con todos (algunos
        // generadores de paquetes dejan el id en 0x00).
        self.packages
            .iter()
            .find(|p| p.id == pkg_id)
            .and_then(|p| p.resolve(res_id))
            .or_else(|| self.packages.iter().find_map(|p| p.resolve(res_id)))
    }

    /// El paquete con id `0x7f` (el de la app), o el primero.
    pub fn main_package(&self) -> Option<&Package> {
        self.packages
            .iter()
            .find(|p| p.id == 0x7f)
            .or_else(|| self.packages.first())
    }
}

fn parse_package(data: &[u8], off: usize, size: usize) -> Result<Package, ArscError> {
    if off + PKG_HEADER_MIN > data.len() {
        return Err(ArscError::Truncated("paquete"));
    }
    let id = u32_at(data, off + 8).ok_or(ArscError::Truncated("id"))? as u8;

    // Nombre UTF-16 de hasta 128 chars (256 bytes) empezando en off+12.
    let mut name = String::new();
    for i in 0..128 {
        let u = match u16_at(data, off + 12 + i * 2) {
            Some(u) => u,
            None => break,
        };
        if u == 0 {
            break;
        }
        name.push(char::from_u32(u as u32).unwrap_or('\u{FFFD}'));
    }

    let type_strings = u32_at(data, off + 268).ok_or(ArscError::Truncated("typeStrings"))? as usize;
    let key_strings = u32_at(data, off + 276).ok_or(ArscError::Truncated("keyStrings"))? as usize;

    let types = read_pool(data, off + type_strings)?;
    let keys = read_pool(data, off + key_strings)?;

    // Recorrer los chunks ResTable_type (0x0201) para montar la tabla
    // (tipo, entrada) -> índice de clave.
    let mut entry_keys: HashMap<(u8, u32), u32> = HashMap::new();
    let pkg_header = u16_at(data, off + 2).unwrap_or(0) as usize;
    let end = off.saturating_add(size).min(data.len());
    let mut cur = off + pkg_header;
    while cur + 8 <= end {
        let ctype = match u16_at(data, cur) {
            Some(t) => t,
            None => break,
        };
        let csize = match u32_at(data, cur + 4) {
            Some(s) => s as usize,
            None => break,
        };
        if csize < 8 || cur + csize > end {
            break;
        }
        if ctype == RES_TABLE_TYPE_TYPE {
            read_type_chunk(data, cur, csize, &mut entry_keys);
        }
        cur += csize;
    }

    Ok(Package {
        id,
        name,
        types,
        keys,
        entry_keys,
    })
}

/// Lee un `ResTable_type` y anota `key` de cada entrada.
///
/// Layout: cabecera(8) + id(1) + res0(1) + res1(2) + entryCount(4) +
/// entriesStart(4) + config(variable) — todo eso es `headerSize`. Después van
/// `u32 offsets[entryCount]` (0xFFFF_FFFF = hueco) y, en `entriesStart`, las
/// entradas `{ u16 size, u16 flags, u32 key, Res_value }`.
fn read_type_chunk(
    data: &[u8],
    chunk: usize,
    size: usize,
    out: &mut HashMap<(u8, u32), u32>,
) {
    let header_size = match u16_at(data, chunk + 2) {
        Some(h) => h as usize,
        None => return,
    };
    let type_id = match data.get(chunk + 8) {
        Some(&id) => id,
        None => return,
    };
    let entry_count = match u32_at(data, chunk + 12) {
        Some(c) => c as usize,
        None => return,
    };
    let entries_start = match u32_at(data, chunk + 16) {
        Some(e) => e as usize,
        None => return,
    };

    let offsets_at = chunk + header_size;
    if offsets_at >= data.len() {
        return;
    }
    // Tope de seguridad: la tabla de offsets no puede salirse del fichero.
    let max_entries = (data.len() - offsets_at) / 4;
    let count = entry_count.min(max_entries);
    if chunk + entries_start > data.len() || chunk + entries_start + size < chunk + entries_start {
        return;
    }

    for i in 0..count {
        let Some(rel) = u32_at(data, offsets_at + i * 4) else {
            break;
        };
        if rel == NO_ENTRY {
            continue;
        }
        let entry = chunk + entries_start + rel as usize;
        // u16 size, u16 flags, u32 key
        let Some(key) = u32_at(data, entry + 4) else {
            continue;
        };
        // Primera configuración que vemos gana: todas comparten el mismo key.
        out.entry((type_id, i as u32)).or_insert(key);
    }
}

fn read_pool(data: &[u8], at: usize) -> Result<Vec<String>, ArscError> {
    if at >= data.len() {
        return Ok(Vec::new());
    }
    parse_string_pool(data, at).map_err(|_| ArscError::Truncated("string pool"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_arsc() {
        // Un AXML no es un arsc.
        let err = Arsc::parse(&[0x03, 0x00, 0x08, 0x00, 0, 0, 0, 0, 0, 0, 0, 0]).unwrap_err();
        assert!(matches!(err, ArscError::BadMagic(0x0003)));
    }

    #[test]
    fn rejects_truncated() {
        assert!(Arsc::parse(&[0x02, 0x00]).is_err());
    }

    #[test]
    fn id_layout_is_pptteeee() {
        let mut entry_keys = HashMap::new();
        // Simula el pool compartido: la entrada 0 de `mipmap` (tipo 3) es la
        // clave 7, NO la clave 0 (que pertenece al tipo 1).
        entry_keys.insert((3u8, 0u32), 7u32);
        entry_keys.insert((2u8, 1u32), 9u32);
        let p = Package {
            id: 0x7f,
            name: "test".into(),
            types: vec!["attr".into(), "drawable".into(), "mipmap".into()],
            keys: vec![
                "theme".into(),
                "style".into(),
                "name".into(),
                "label".into(),
                "color".into(),
                "id".into(),
                "parent".into(),
                "ic_launcher".into(),
                "icon".into(),
                "roundIcon".into(),
            ],
            entry_keys,
        };
        // 0x7f 03 0000 -> paquete 0x7f, tipo 3 = mipmap, entrada 0 -> key 7
        assert_eq!(p.resolve(0x7f03_0000), Some(("mipmap", "ic_launcher")));
        // tipo 2 = drawable, entrada 1 -> key 9
        assert_eq!(p.resolve(0x7f02_0001), Some(("drawable", "roundIcon")));
        // tipo 0 no existe
        assert_eq!(p.resolve(0x7f00_0000), None);
        // entrada no tabulada -> cae al orden directo (key 5 = "id")
        assert_eq!(p.resolve(0x7f01_0005), Some(("attr", "id")));
    }
}
