//! Lectura básica de un APK.
//!
//! Un APK es un ZIP. `AndroidManifest.xml` dentro de él está en formato
//! **binario de Android** (AXML), no en texto: su primer u32 en LE es
//! `0x00080003` (`RES_XML_TYPE`), no `<` (0x3C).
//!
//! Este módulo cubre el primer eslabón: abrir el paquete, enumerar entradas y
//! localizar/validar el manifiesto. El decodificador AXML va en el siguiente
//! módulo.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

pub mod arsc;
pub mod axml;

pub use arsc::{Arsc, Package};
pub use axml::{Element, Value};

/// `ResChunk_header.type` de un `RES_XML_TYPE` (Android binary XML).
pub const AXML_MAGIC: u16 = 0x0003;
/// Firma completa de un manifiesto binario: `RES_XML_TYPE` + header size 8.
pub const AXML_FILE_MAGIC: u32 = 0x0008_0003;

/// Rutas canónicas dentro de un APK que nos interesan.
pub const MANIFEST_PATH: &str = "AndroidManifest.xml";
pub const RESOURCES_ARSC: &str = "resources.arsc";

#[derive(Debug)]
pub enum ApkError {
    Io(std::io::Error),
    NotAnApk(String),
    MissingEntry(String),
    Corrupt(String),
}

impl std::fmt::Display for ApkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApkError::Io(e) => write!(f, "error de E/S: {e}"),
            ApkError::NotAnApk(p) => write!(f, "no es un APK/ZIP válido: {p}"),
            ApkError::MissingEntry(n) => write!(f, "falta la entrada '{n}'"),
            ApkError::Corrupt(m) => write!(f, "APK corrupto: {m}"),
        }
    }
}

impl std::error::Error for ApkError {}

impl From<std::io::Error> for ApkError {
    fn from(e: std::io::Error) -> Self {
        ApkError::Io(e)
    }
}

pub struct Apk {
    path: PathBuf,
}

impl Apk {
    /// Abre un APK sin validarlo todavía (la primera lectura lo confirma).
    pub fn open(path: impl AsRef<Path>) -> Result<Self, ApkError> {
        let path = path.as_ref().to_path_buf();
        if !path.is_file() {
            return Err(ApkError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("no existe: {}", path.display()),
            )));
        }
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn with_zip<T>(
        &self,
        f: impl FnOnce(&mut zip::ZipArchive<File>) -> Result<T, ApkError>,
    ) -> Result<T, ApkError> {
        let file = File::open(&self.path)?;
        let mut archive =
            zip::ZipArchive::new(file).map_err(|e| ApkError::NotAnApk(format!("{}", e)))?;
        f(&mut archive)
    }

    /// Nombres de todas las entradas del ZIP (orden del índice).
    pub fn entries(&self) -> Result<Vec<String>, ApkError> {
        self.with_zip(|z| Ok(z.file_names().map(|s| s.to_string()).collect()))
    }

    /// ¿Existe esta entrada?
    pub fn contains(&self, name: &str) -> Result<bool, ApkError> {
        self.with_zip(|z| Ok(z.by_name(name).is_ok()))
    }

    /// Lee una entrada completa en memoria.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, ApkError> {
        self.with_zip(|z| {
            let mut entry = z
                .by_name(name)
                .map_err(|_| ApkError::MissingEntry(name.to_string()))?;
            let mut buf = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut buf)?;
            Ok(buf)
        })
    }

    /// Lee solo las primeras `n` bytes (para sondear cabeceras sin cargar todo).
    pub fn read_prefix(&self, name: &str, n: usize) -> Result<Vec<u8>, ApkError> {
        self.with_zip(|z| {
            let mut entry = z
                .by_name(name)
                .map_err(|_| ApkError::MissingEntry(name.to_string()))?;
            let mut buf = vec![0u8; n];
            let read = entry.read(&mut buf)?;
            buf.truncate(read);
            Ok(buf)
        })
    }

    /// ¿El manifiesto está en formato binario AXML (lo normal)?
    ///
    /// Un APK con manifiesto en texto (`<?xml`) es anómalo pero posible en
    /// paquetes manipulados; lo distinguimos en vez de fallar en seco.
    pub fn manifest_is_binary(&self) -> Result<bool, ApkError> {
        let head = self.read_prefix(MANIFEST_PATH, 4)?;
        if head.len() < 4 {
            return Err(ApkError::Corrupt(
                "AndroidManifest.xml vacío o truncado".into(),
            ));
        }
        let magic = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
        Ok(magic == AXML_FILE_MAGIC)
    }

    /// Lee la firma de 4 bytes del manifiesto para diagnóstico.
    pub fn manifest_magic(&self) -> Result<u32, ApkError> {
        let head = self.read_prefix(MANIFEST_PATH, 4)?;
        if head.len() < 4 {
            return Err(ApkError::Corrupt(
                "AndroidManifest.xml vacío o truncado".into(),
            ));
        }
        Ok(u32::from_le_bytes([head[0], head[1], head[2], head[3]]))
    }

    /// Tamaño del archivo en bytes.
    pub fn file_size(&self) -> Result<u64, ApkError> {
        Ok(File::open(&self.path)?.metadata()?.len())
    }
}

/// Comprueba que el archivo empiece por la firma ZIP local `PK\x03\x04`.
pub fn looks_like_zip(path: impl AsRef<Path>) -> bool {
    let mut f = match File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    let mut sig = [0u8; 4];
    matches!(f.read_exact(&mut sig), Ok(())) && sig == [0x50, 0x4B, 0x03, 0x04]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_signature_rejects_non_zip() {
        // Un fichero de texto no debe parecer un APK.
        let dir = std::env::temp_dir();
        let p = dir.join("apk_parse_test_nozip.bin");
        std::fs::write(&p, b"hello world, definitely not a zip").unwrap();
        assert!(!looks_like_zip(&p));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn zip_signature_accepts_real_zip_header() {
        let dir = std::env::temp_dir();
        let p = dir.join("apk_parse_test_zip.bin");
        std::fs::write(&p, [0x50u8, 0x4B, 0x03, 0x04, 0, 0, 0, 0]).unwrap();
        assert!(looks_like_zip(&p));
        let _ = std::fs::remove_file(&p);
    }
}
