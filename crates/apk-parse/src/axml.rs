//! Decodificador de **Android Binary XML** (AXML).
//!
//! `AndroidManifest.xml` dentro de un APK no es texto: es un árbol de chunks
//! con una tabla de cadenas compartida. Formato (todo en little-endian):
//!
//! ```text
//! ResChunk_header { u16 type, u16 headerSize, u32 size }   <- cabecera común
//! RES_XML_TYPE (0x0003)
//!   RES_STRING_POOL_TYPE (0x0001)   <- cadenas
//!   RES_XML_RESOURCE_MAP_TYPE (0x0180)  <- ids de recurso por índice
//!   RES_XML_START_NAMESPACE (0x0100) / END (0x0101)
//!   RES_XML_START_ELEMENT (0x0102)  <- cabecera + attrExt + atributos
//!   RES_XML_END_ELEMENT   (0x0103)
//!   RES_XML_CDATA         (0x0104)
//! ```
//!
//! Cada atributo vale 20 bytes y su tipo vive en `Res_value.dataType`.

use std::fmt;

// --- tipos de chunk -------------------------------------------------------
const RES_STRING_POOL_TYPE: u16 = 0x0001;
const RES_XML_TYPE: u16 = 0x0003;
const RES_XML_START_NAMESPACE: u16 = 0x0100;
const RES_XML_END_NAMESPACE: u16 = 0x0101;
const RES_XML_START_ELEMENT: u16 = 0x0102;
const RES_XML_END_ELEMENT: u16 = 0x0103;
const RES_XML_CDATA: u16 = 0x0104;
#[allow(dead_code)]
const RES_XML_RESOURCE_MAP: u16 = 0x0180;

/// `ResStringPool_header.flags`
const FLAG_UTF8: u32 = 0x100;

// --- tipos de dato de `Res_value.dataType` --------------------------------
// ¡OJO! Son los valores de `android::Res_value` (ResourceTypes.h), NO los de
// `TypedValue`: INT_DEC empieza en 0x10 y los colores en 0x1c. Usar la otra
// numeración hace que `versionCode` (0x10) se lea como color.
const TYPE_NULL: u8 = 0x00;
const TYPE_REFERENCE: u8 = 0x01;
const TYPE_ATTRIBUTE: u8 = 0x02;
const TYPE_STRING: u8 = 0x03;
const TYPE_FLOAT: u8 = 0x04;
#[allow(dead_code)]
const TYPE_DIMENSION: u8 = 0x05;
#[allow(dead_code)]
const TYPE_FRACTION: u8 = 0x06;
const TYPE_INT_DEC: u8 = 0x10;
const TYPE_INT_HEX: u8 = 0x11;
const TYPE_INT_BOOLEAN: u8 = 0x12;
const TYPE_INT_COLOR_ARGB8: u8 = 0x1c;
const TYPE_INT_COLOR_RGB8: u8 = 0x1d;
const TYPE_INT_COLOR_ARGB4: u8 = 0x1e;
const TYPE_INT_COLOR_RGB4: u8 = 0x1f;

/// Namespace URI de los atributos `android:*`.
pub const ANDROID_NS: &str = "http://schemas.android.com/apk/res/android";

#[derive(Debug)]
pub enum AxmlError {
    Truncated(&'static str),
    BadMagic(u32),
    BadChunk { offset: usize, kind: u16 },
    MissingManifest,
    NoStringPool,
}

impl fmt::Display for AxmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AxmlError::Truncated(w) => write!(f, "AXML truncado cerca de: {w}"),
            AxmlError::BadMagic(m) => write!(f, "AXML: cabecera inesperada 0x{m:08x}"),
            AxmlError::BadChunk { offset, kind } => {
                write!(f, "AXML: chunk desconocido 0x{kind:04x} en {offset}")
            }
            AxmlError::MissingManifest => write!(f, "AXML: no hay elemento <manifest>"),
            AxmlError::NoStringPool => write!(f, "AXML: falta la tabla de cadenas"),
        }
    }
}

impl std::error::Error for AxmlError {}

/// Valor de un atributo, ya tipado.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// `TYPE_STRING`: índice resuelto en la tabla de cadenas.
    Str(String),
    /// `TYPE_REFERENCE` (0x7f…) — p.ej. `@mipmap/ic_launcher`.
    Ref(u32),
    /// `TYPE_ATTRIBUTE` (estilo, `?attr/x`).
    AttrRef(u32),
    Int(i64),
    Float(f32),
    Bool(bool),
    /// Color literal (`#ff0000` y variantes).
    Color(u32),
    Null,
}

impl Value {
    /// Texto legible para logs / GUI.
    pub fn as_display(&self) -> String {
        match self {
            Value::Str(s) => s.clone(),
            Value::Ref(id) => format!("@{id:#010x}"),
            Value::AttrRef(id) => format!("?{id:#010x}"),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => f.to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Color(c) => format!("#c{c:08x}"),
            Value::Null => String::new(),
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_ref_id(&self) -> Option<u32> {
        match self {
            Value::Ref(id) => Some(*id),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Attr {
    /// URI del namespace (`Some(ANDROID_NS)` para `android:*`).
    pub ns: Option<String>,
    /// Nombre local (`name`, `label`, `versionCode`…).
    pub name: String,
    pub value: Value,
}

#[derive(Debug, Clone)]
pub struct Element {
    pub ns: Option<String>,
    pub name: String,
    pub attrs: Vec<Attr>,
    pub children: Vec<Element>,
}

impl Element {
    /// Busca un atributo **por nombre local**, ignorando el prefijo de espacio
    /// de nombres. Si hay colisión (`android:label` vs un `label` propio)
    /// gana el de `android:*`.
    pub fn attr(&self, local: &str) -> Option<&Value> {
        let mut fallback = None;
        for a in &self.attrs {
            if a.name == local {
                if a.ns.as_deref() == Some(ANDROID_NS) {
                    return Some(&a.value);
                }
                if fallback.is_none() {
                    fallback = Some(&a.value);
                }
            }
        }
        fallback
    }

    /// Valor textual de un atributo (solo si es cadena).
    pub fn attr_str(&self, local: &str) -> Option<&str> {
        self.attr(local).and_then(|v| v.as_str())
    }

    /// Valor numérico de un atributo entero.
    pub fn attr_int(&self, local: &str) -> Option<i64> {
        self.attr(local).and_then(|v| v.as_i64())
    }

    /// ID de recurso referenciado (`@mipmap/…` -> 0x7f0d0001).
    pub fn attr_ref(&self, local: &str) -> Option<u32> {
        self.attr(local).and_then(|v| v.as_ref_id())
    }

    /// Primer hijo con ese nombre local.
    pub fn child(&self, local: &str) -> Option<&Element> {
        self.children.iter().find(|c| c.name == local)
    }

    /// Todos los hijos con ese nombre local.
    pub fn children_named<'a>(&'a self, local: &'a str) -> impl Iterator<Item = &'a Element> {
        self.children.iter().filter(move |c| c.name == local)
    }
}

// --------------------------------------------------------------------------
// Lector con límites: todo acceso pasa por aquí, así un APK corrupto produce
// un error en vez de un panic dentro de Explorer.
// --------------------------------------------------------------------------
struct Rd<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Rd<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, p: 0 }
    }
    fn seek(&mut self, off: usize) -> Result<(), AxmlError> {
        if off > self.b.len() {
            return Err(AxmlError::Truncated("seek"));
        }
        self.p = off;
        Ok(())
    }
    fn need(&self, n: usize) -> Result<(), AxmlError> {
        if self.p + n > self.b.len() {
            return Err(AxmlError::Truncated("lectura"));
        }
        Ok(())
    }
    fn u16(&mut self) -> Result<u16, AxmlError> {
        self.need(2)?;
        let v = u16::from_le_bytes([self.b[self.p], self.b[self.p + 1]]);
        self.p += 2;
        Ok(v)
    }
    fn u8(&mut self) -> Result<u8, AxmlError> {
        self.need(1)?;
        let v = self.b[self.p];
        self.p += 1;
        Ok(v)
    }
    fn u32(&mut self) -> Result<u32, AxmlError> {
        self.need(4)?;
        let v = u32::from_le_bytes([
            self.b[self.p],
            self.b[self.p + 1],
            self.b[self.p + 2],
            self.b[self.p + 3],
        ]);
        self.p += 4;
        Ok(v)
    }
    fn skip(&mut self, n: usize) -> Result<(), AxmlError> {
        self.need(n)?;
        self.p += n;
        Ok(())
    }
}

/// Descodifica una entrada de la tabla de cadenas UTF-8.
/// Orden: longitud en caracteres, luego longitud en bytes, luego bytes + NUL.
/// Para cadenas ASCII (la inmensa mayoría) ambas longitudes coinciden, así que
/// el orden solo afecta a textos con acentos/emoji.
fn utf8_str(data: &[u8], start: usize) -> Result<(String, usize), AxmlError> {
    let mut i = start;
    if i >= data.len() {
        return Err(AxmlError::Truncated("utf8 len"));
    }
    let read_len = |i: &mut usize| -> Result<usize, AxmlError> {
        if *i >= data.len() {
            return Err(AxmlError::Truncated("utf8 len"));
        }
        let b1 = data[*i];
        *i += 1;
        if b1 & 0x80 != 0 {
            if *i >= data.len() {
                return Err(AxmlError::Truncated("utf8 len ext"));
            }
            let b2 = data[*i];
            *i += 1;
            Ok((((b1 & 0x7f) as usize) << 8) | b2 as usize)
        } else {
            Ok(b1 as usize)
        }
    };
    let _char_len = read_len(&mut i)?;
    let byte_len = read_len(&mut i)?;
    if i + byte_len > data.len() {
        return Err(AxmlError::Truncated("utf8 bytes"));
    }
    let s = String::from_utf8_lossy(&data[i..i + byte_len]).into_owned();
    // +1 por el NUL final
    Ok((s, i + byte_len + 1))
}

/// Descodifica una entrada de la tabla de cadenas UTF-16.
fn utf16_str(data: &[u8], start: usize) -> Result<(String, usize), AxmlError> {
    let mut i = start;
    if i + 2 > data.len() {
        return Err(AxmlError::Truncated("utf16 len"));
    }
    let mut len = u16::from_le_bytes([data[i], data[i + 1]]) as usize;
    i += 2;
    if len & 0x8000 != 0 {
        if i + 2 > data.len() {
            return Err(AxmlError::Truncated("utf16 len ext"));
        }
        let lo = u16::from_le_bytes([data[i], data[i + 1]]) as usize;
        i += 2;
        len = ((len & 0x7fff) << 16) | lo;
    }
    let byte_len = len * 2;
    if i + byte_len > data.len() {
        return Err(AxmlError::Truncated("utf16 bytes"));
    }
    let units: Vec<u16> = data[i..i + byte_len]
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let s = String::from_utf16_lossy(&units);
    // +2 por el NUL final
    Ok((s, i + byte_len + 2))
}

/// Parsea la tabla de cadenas situada en `off`.
pub(crate) fn parse_string_pool(data: &[u8], off: usize) -> Result<Vec<String>, AxmlError> {
    if off + 28 > data.len() {
        return Err(AxmlError::Truncated("string pool header"));
    }
    let header_size = u16::from_le_bytes([data[off + 2], data[off + 3]]) as usize;
    let count = u32::from_le_bytes([data[off + 8], data[off + 9], data[off + 10], data[off + 11]]) as usize;
    let flags = u32::from_le_bytes([data[off + 16], data[off + 17], data[off + 18], data[off + 19]]);
    let strings_start =
        u32::from_le_bytes([data[off + 20], data[off + 21], data[off + 22], data[off + 23]]) as usize;

    // offset de cada cadena, medido desde el inicio del chunk
    let mut offsets = Vec::with_capacity(count);
    let mut o = off + header_size;
    for _ in 0..count {
        if o + 4 > data.len() {
            return Err(AxmlError::Truncated("string offsets"));
        }
        offsets.push(
            u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]) as usize,
        );
        o += 4;
    }

    let base = off + strings_start;
    let utf8 = flags & FLAG_UTF8 != 0;
    let mut out = Vec::with_capacity(count);
    for rel in offsets {
        let abs = base + rel;
        if abs >= data.len() {
            out.push(String::new());
            continue;
        }
        let r = if utf8 {
            utf8_str(data, abs)
        } else {
            utf16_str(data, abs)
        };
        match r {
            Ok((s, _)) => out.push(s),
            Err(_) => out.push(String::new()),
        }
    }
    Ok(out)
}

/// Decodifica `Res_value` (8 bytes) en un [`Value`].
fn read_value(rd: &mut Rd<'_>, strings: &[String]) -> Result<Value, AxmlError> {
    // Res_value = u16 size, u8 res0, u8 dataType, u32 data  ->  8 bytes.
    // OJO: `size` ocupa 2 bytes y `dataType` solo 1 — leerlos al revés hace que
    // `dataType` se trunque a 0 (TYPE_NULL) y todos los valores salgan vacíos.
    let _size = rd.u16()?;
    let _res0 = rd.u8()?; // reservado, siempre 0
    let data_type = rd.u8()?;
    let raw = rd.u32()?;

    Ok(match data_type {
        TYPE_NULL => Value::Null,
        TYPE_REFERENCE => Value::Ref(raw),
        TYPE_ATTRIBUTE => Value::AttrRef(raw),
        TYPE_STRING => Value::Str(
            strings
                .get(raw as usize)
                .cloned()
                .unwrap_or_default(),
        ),
        TYPE_FLOAT => Value::Float(f32::from_bits(raw)),
        TYPE_INT_DEC => Value::Int(raw as i32 as i64),
        TYPE_INT_HEX => Value::Int(raw as i32 as i64),
        TYPE_INT_BOOLEAN => Value::Bool(raw != 0),
        TYPE_INT_COLOR_ARGB8
        | TYPE_INT_COLOR_RGB8
        | TYPE_INT_COLOR_ARGB4
        | TYPE_INT_COLOR_RGB4 => Value::Color(raw),
        // DIMENSION / FRACTION y cualquier tipo nuevo: los tratamos como entero
        // crudo en vez de fallar — un APK de Android más reciente no debe romper
        // el parser entero.
        _ => Value::Int(raw as i32 as i64),
    })
}

fn idx(s: &[String], i: u32) -> Option<String> {
    if i == u32::MAX {
        None
    } else {
        s.get(i as usize).cloned()
    }
}

/// Decodifica un manifiesto binario completo y devuelve el elemento raíz.
pub fn parse(data: &[u8]) -> Result<Element, AxmlError> {
    if data.len() < 8 {
        return Err(AxmlError::Truncated("raíz"));
    }
    let root_type = u16::from_le_bytes([data[0], data[1]]);
    if root_type != RES_XML_TYPE {
        return Err(AxmlError::BadMagic(u32::from_le_bytes([
            data[0], data[1], data[2], data[3],
        ])));
    }
    let root_size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    let root_size = if root_size == 0 || root_size > data.len() {
        data.len()
    } else {
        root_size
    };

    // 1ª pasada: localizar la tabla de cadenas.
    let mut strings: Vec<String> = Vec::new();
    {
        let mut rd = Rd::new(&data[..root_size]);
        rd.seek(8)?;
        while rd.p + 8 <= root_size {
            let chunk_start = rd.p;
            let ctype = rd.u16()?;
            let _cheader = rd.u16()?;
            let csize = rd.u32()? as usize;
            if csize < 8 || chunk_start + csize > root_size {
                break;
            }
            if ctype == RES_STRING_POOL_TYPE {
                strings = parse_string_pool(data, chunk_start)?;
                break;
            }
            rd.seek(chunk_start + csize)?;
        }
    }
    if strings.is_empty() {
        // Puede ser legítimo (pool vacío), pero un manifiesto real siempre tiene
        // cadenas; lo señalamos para no devolver basura en silencio.
        return Err(AxmlError::NoStringPool);
    }

    // 2ª pasada: construir el árbol.
    let mut stack: Vec<Element> = Vec::new();
    let mut root: Option<Element> = None;

    let mut rd = Rd::new(&data[..root_size]);
    rd.seek(8)?;
    while rd.p + 8 <= root_size {
        let chunk_start = rd.p;
        let ctype = rd.u16()?;
        let header_size = rd.u16()? as usize;
        let csize = rd.u32()? as usize;
        if csize < 8 || chunk_start + csize > root_size {
            break;
        }

        match ctype {
            RES_XML_START_ELEMENT => {
                rd.seek(chunk_start + header_size)?;
                let ns = rd.u32()?;
                let name = rd.u32()?;
                let attr_start = rd.u16()? as usize;
                let _attr_size = rd.u16()?;
                let attr_count = rd.u16()? as usize;
                rd.skip(6)?; // idIndex, classIndex, styleIndex

                // Los atributos empiezan `attr_start` bytes después del
                // comienzo del attrExt (que arranca justo tras la cabecera).
                let attrs_base = chunk_start + header_size + attr_start;
                let mut attrs = Vec::with_capacity(attr_count);
                for i in 0..attr_count {
                    let aoff = attrs_base + i * 20;
                    let mut ar = Rd::new(data);
                    ar.seek(aoff)?;
                    let ans = ar.u32()?;
                    let aname = ar.u32()?;
                    let raw = ar.u32()?;
                    let value = read_value(&mut ar, &strings)?;
                    // Si el valor es `TYPE_STRING` pero `rawValue` apunta a la
                    // tabla, éste es el texto literal original.
                    let value = if value == Value::Null && raw != u32::MAX {
                        Value::Str(strings.get(raw as usize).cloned().unwrap_or_default())
                    } else {
                        value
                    };
                    attrs.push(Attr {
                        ns: idx(&strings, ans),
                        name: idx(&strings, aname).unwrap_or_default(),
                        value,
                    });
                }

                let el = Element {
                    ns: idx(&strings, ns),
                    name: idx(&strings, name).unwrap_or_default(),
                    attrs,
                    children: Vec::new(),
                };
                stack.push(el);
            }
            RES_XML_END_ELEMENT => {
                if let Some(el) = stack.pop() {
                    match stack.last_mut() {
                        Some(parent) => parent.children.push(el),
                        None => root = Some(el),
                    }
                }
            }
            RES_XML_START_NAMESPACE
            | RES_XML_END_NAMESPACE
            | RES_XML_CDATA
            | RES_XML_RESOURCE_MAP => {
                // No aportan al árbol de elementos.
            }
            RES_STRING_POOL_TYPE => {}
            other => {
                // Chunk desconocido: lo ignoramos y seguimos. Un manifiesto de
                // una versión futura de Android no debe romper la lectura.
                let _ = other;
            }
        }

        rd.seek(chunk_start + csize)?;
    }

    root.ok_or(AxmlError::MissingManifest)
}

/// Conveniencia: parsea el manifiesto de un APK ya abierto.
pub fn parse_apk_manifest(apk: &crate::Apk) -> Result<Element, AxmlError> {
    let bytes = apk
        .read(crate::MANIFEST_PATH)
        .map_err(|_| AxmlError::Truncated("AndroidManifest.xml ausente"))?;
    parse(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cabecera AXML mínima + pool vacío: comprueba que rechazamos basura
    /// sin paniquear (importante: esto corre dentro de explorer.exe).
    #[test]
    fn rejects_non_axml() {
        let err = parse(b"<?xml version='1.0'?><manifest/>").unwrap_err();
        assert!(matches!(err, AxmlError::BadMagic(_)));
    }

    #[test]
    fn rejects_truncated() {
        assert!(parse(&[0x03, 0x00]).is_err());
    }

    #[test]
    fn rejects_missing_pool() {
        // RES_XML_TYPE válido pero sin tabla de cadenas.
        let mut buf = Vec::new();
        buf.extend_from_slice(&RES_XML_TYPE.to_le_bytes());
        buf.extend_from_slice(&8u16.to_le_bytes());
        buf.extend_from_slice(&8u32.to_le_bytes());
        assert!(matches!(parse(&buf), Err(AxmlError::NoStringPool)));
    }

    /// Construye un `Res_value` canónico de 8 bytes.
    fn value_bytes(data_type: u8, data: u32) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&8u16.to_le_bytes()); // size (u16)
        b.push(0); // res0 (u8)
        b.push(data_type); // dataType (u8)
        b.extend_from_slice(&data.to_le_bytes()); // data (u32)
        b
    }

    #[test]
    fn value_types_roundtrip() {
        let b = value_bytes(TYPE_INT_BOOLEAN, 1);
        let mut rd = Rd::new(&b);
        assert_eq!(read_value(&mut rd, &[]).unwrap(), Value::Bool(true));
    }

    #[test]
    fn reference_value_is_kept_as_id() {
        let b = value_bytes(TYPE_REFERENCE, 0x7f0d_0001);
        let mut rd = Rd::new(&b);
        assert_eq!(read_value(&mut rd, &[]).unwrap(), Value::Ref(0x7f0d_0001));
    }

    #[test]
    fn decimal_and_string_values() {
        let b = value_bytes(TYPE_INT_DEC, 42);
        let mut rd = Rd::new(&b);
        assert_eq!(read_value(&mut rd, &[]).unwrap(), Value::Int(42));

        let strings = vec!["hello".to_string()];
        let b = value_bytes(TYPE_STRING, 0);
        let mut rd = Rd::new(&b);
        assert_eq!(read_value(&mut rd, &strings).unwrap(), Value::Str("hello".into()));
    }

    /// Fija la numeración REAL de `Res_value.dataType`. Es muy fácil colarse
    /// con la de `TypedValue` (INT_DEC=0x08) y entonces `versionCode` se lee
    /// como color — bug que solo se ve contra un APK de verdad.
    #[test]
    fn res_value_type_codes_are_not_typedvalue_codes() {
        assert_eq!(TYPE_INT_DEC, 0x10);
        assert_eq!(TYPE_INT_HEX, 0x11);
        assert_eq!(TYPE_INT_BOOLEAN, 0x12);
        assert_eq!(TYPE_INT_COLOR_ARGB8, 0x1c);
        assert_eq!(TYPE_INT_COLOR_RGB4, 0x1f);

        // 0x10 tiene que ser entero, no color; 0x1c tiene que ser color.
        let v = value_bytes(0x10, 1);
        let mut rd = Rd::new(&v);
        assert_eq!(read_value(&mut rd, &[]).unwrap(), Value::Int(1));
        let v = value_bytes(0x1c, 0xff00_00ff);
        let mut rd = Rd::new(&v);
        assert_eq!(
            read_value(&mut rd, &[]).unwrap(),
            Value::Color(0xff00_00ff)
        );
        let v = value_bytes(0x12, 1);
        let mut rd = Rd::new(&v);
        assert_eq!(read_value(&mut rd, &[]).unwrap(), Value::Bool(true));
    }

    #[test]
    fn utf8_pool_entry_ascii() {
        // longitud caracteres=5, longitud bytes=5, "hello", NUL
        let data = [5u8, 5u8, b'h', b'e', b'l', b'l', b'o', 0];
        let (s, next) = utf8_str(&data, 0).unwrap();
        assert_eq!(s, "hello");
        assert_eq!(next, 8);
    }

    #[test]
    fn utf16_pool_entry_ascii() {
        let mut data = Vec::new();
        data.extend_from_slice(&5u16.to_le_bytes());
        for c in "hello".encode_utf16() {
            data.extend_from_slice(&c.to_le_bytes());
        }
        data.extend_from_slice(&0u16.to_le_bytes());
        let (s, _) = utf16_str(&data, 0).unwrap();
        assert_eq!(s, "hello");
    }
}
