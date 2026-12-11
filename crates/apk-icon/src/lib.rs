//! Extrae el icono de un APK y lo convierte en un **`.ico` multi-tamaño**.
//!
//! Pipeline completo:
//!
//! 1. `AndroidManifest.xml` binario → `android:icon="@0x7f030000"`  ([`apk_parse::axml`])
//! 2. `resources.arsc` → `(mipmap, ic_launcher)`                     ([`apk_parse::Arsc`])
//! 3. Buscar en `res/` los ficheros con ese nombre y elegir el de mejor densidad
//! 4. Decodificar PNG / JPEG / WEBP, reescalar y renderizar por defecto una tesela
//!    clara **Liquid Glass Light** a 16/24/32/48/64/128/256 px
//! 5. Empaquetarlo en un ICO basado en **BMP** (no PNG) — es el formato que
//!    Windows garantiza en todos los tamaños; el PNG dentro de ICO solo está
//!    soportado de forma fiable a 256×256. `build_ico` conserva extracción original.
//!
//! El resultado es bytes en memoria, listos para escribirse en la caché de
//! iconos (`%LOCALAPPDATA%\APK-Manager\icons\<hash>.ico`).

mod liquid_glass;

use apk_parse::{Apk, Arsc};
use image::imageops::FilterType;
use image::GenericImageView;
use std::fmt;

pub use liquid_glass::{render_liquid_glass_light, IconStyle, RENDERER_ID};

#[derive(Debug)]
pub enum IconError {
    Apk(apk_parse::axml::AxmlError),
    Missing(&'static str),
    NoIconRef,
    Unresolved(u32),
    NoIconFile(String),
    Image(String),
}

impl fmt::Display for IconError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IconError::Apk(e) => write!(f, "manifiesto: {e}"),
            IconError::Missing(w) => write!(f, "falta {w}"),
            IconError::NoIconRef => write!(f, "el manifiesto no declara android:icon"),
            IconError::Unresolved(id) => write!(f, "resources.arsc no resuelve 0x{id:08x}"),
            IconError::NoIconFile(n) => write!(f, "no hay fichero para el recurso '{n}'"),
            IconError::Image(m) => write!(f, "imagen: {m}"),
        }
    }
}

impl std::error::Error for IconError {}

impl From<apk_parse::axml::AxmlError> for IconError {
    fn from(e: apk_parse::axml::AxmlError) -> Self {
        IconError::Apk(e)
    }
}

// ---------------------------------------------------------------------------
// Candidatos en res/
// ---------------------------------------------------------------------------

/// Un fichero que podría ser el icono.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// Ruta dentro del APK (`res/mipmap-xxxhdpi-v4/ic_launcher.png`).
    pub path: String,
    /// Densidad de la carpeta (120/160/240/320/480/640).
    pub density: u32,
    /// Extensión en minúsculas (`png`, `webp`, `xml`…).
    pub ext: String,
    /// `res/mipmap*` o `res/drawable*` en vez de una carpeta ofuscada.
    pub typed_dir: bool,
    /// Es un nine-patch (tiene borde de 1 px con marcadores).
    pub nine_patch: bool,
}

impl Candidate {
    /// Orden de preferencia: primero sin nine-patch, luego densidad más alta,
    /// luego PNG, luego carpeta con nombre de tipo conocido.
    fn sort_key(&self) -> (u8, u32, u8, u8) {
        (
            if self.nine_patch { 0 } else { 1 },
            self.density,
            if self.ext == "png" { 1 } else { 0 },
            if self.typed_dir { 1 } else { 0 },
        )
    }
}

/// Densidad de una carpeta como `mipmap-xxxhdpi-v4`.
///
/// Devuelve 160 (mdpi) si no hay sufijo de densidad, que es el valor por
/// defecto de Android para carpetas planas como `res/mipmap`.
fn density_of(dir: &str) -> u32 {
    let name = dir.rsplit('/').next().unwrap_or(dir);
    let token = name.split('-').skip(1).find(|s| s.ends_with("dpi"));
    match token {
        Some("ldpi") => 120,
        Some("mdpi") => 160,
        Some("hdpi") => 240,
        Some("xhdpi") => 320,
        Some("xxhdpi") => 480,
        Some("xxxhdpi") => 640,
        // `nodpi`/`anydpi` no fijan tamaño: mejor tratarlos como mdpi.
        Some(_) => 160,
        None => 160,
    }
}

/// Lista todos los `res/**/<clave>.<ext>` que podrían ser el icono.
pub fn icon_candidates(apk: &Apk, key: &str) -> Result<Vec<Candidate>, IconError> {
    let entries = apk.entries().map_err(|_| IconError::Missing("índice ZIP"))?;
    let mut out = Vec::new();
    for e in entries {
        let Some((dir, file)) = e.rsplit_once('/') else {
            continue;
        };
        if !dir.starts_with("res/") {
            continue;
        }
        let (stem, ext) = match file.rsplit_once('.') {
            Some((s, x)) => (s, x.to_ascii_lowercase()),
            None => continue,
        };
        if stem != key {
            continue;
        }
        // Un `xml` solo sirve si sabemos rasterizarlo (icono adaptativo).
        if ext != "png" && ext != "webp" && ext != "jpg" && ext != "jpeg" && ext != "xml" {
            continue;
        }
        let last = dir.rsplit('/').next().unwrap_or(dir);
        let typed = last.starts_with("mipmap") || last.starts_with("drawable");
        out.push(Candidate {
            density: density_of(dir),
            ext,
            typed_dir: typed,
            nine_patch: file.ends_with(".9.png"),
            path: e,
        });
    }
    out.sort_by(|a, b| b.sort_key().cmp(&a.sort_key()));
    Ok(out)
}

/// El mejor candidato, o `None` si no hay ninguno raster.
pub fn best_candidate(cands: &[Candidate]) -> Option<&Candidate> {
    // Un XML (icono adaptativo) exige rasterizarlo; si hay un PNG/WEBP, mejor.
    cands.iter().find(|c| c.ext != "xml").or_else(|| cands.first())
}

// ---------------------------------------------------------------------------
// ICO
// ---------------------------------------------------------------------------

/// Tamaños que metemos en el ICO. Explorer pide 16/32/48 y el escritorio de
/// alta densidad puede pedir más; tener varios evita que el shell escale un
/// 16 px hasta 256 y salga borroso.
const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

/// Codifica una imagen RGBA como entrada **BMP** de ICO.
///
/// Layout: `BITMAPINFOHEADER` con `biHeight = h * 2` (XOR + AND), píxeles BGRA
/// de abajo arriba, y máscara AND a cero — con 32 bits el canal alfa manda.
fn encode_bmp_entry(size: u32, rgba: &[u8]) -> Vec<u8> {
    let w = size as usize;
    let h = size as usize;
    let and_row = ((w + 31) / 32) * 4;
    let mut out = Vec::with_capacity(40 + w * h * 4 + and_row * h);

    out.extend_from_slice(&40u32.to_le_bytes()); // biSize
    out.extend_from_slice(&(w as u32).to_le_bytes()); // biWidth
    out.extend_from_slice(&((h * 2) as u32).to_le_bytes()); // biHeight (XOR+AND)
    out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    out.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&0u32.to_le_bytes()); // biSizeImage
    out.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    out.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

    // XOR: filas de abajo arriba, en BGRA.
    for y in (0..h).rev() {
        let row = y * w * 4;
        for x in 0..w {
            let i = row + x * 4;
            out.push(rgba[i + 2]); // B
            out.push(rgba[i + 1]); // G
            out.push(rgba[i]); // R
            out.push(rgba[i + 3]); // A
        }
    }

    // Máscara AND: todo a 0 => "usa el XOR" en todos los píxeles.
    out.resize(out.len() + and_row * h, 0);
    out
}

/// Monta un ICO a partir de imágenes `(tamaño, rgba)`.
fn write_ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let n = images.len() as u16;
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    out.extend_from_slice(&n.to_le_bytes());

    let mut offset = 6 + (n as usize) * 16;
    for (size, bmp) in images {
        // En el directorio de ICO el byte 0 significa 256.
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        out.push(dim); // width
        out.push(dim); // height
        out.push(0); // color count (0 = paleta)
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bit count
        out.extend_from_slice(&(bmp.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += bmp.len();
    }
    for (_, bmp) in images {
        out.extend_from_slice(bmp);
    }
    out
}

/// Decodifica una imagen y conserva la extracción **original** sin rediseñarla.
pub fn build_ico(image_bytes: &[u8]) -> Result<Vec<u8>, IconError> {
    build_ico_with_style(image_bytes, IconStyle::Original)
}

/// Decodifica una imagen y la presenta dentro de una tesela clara Liquid Glass.
pub fn build_ico_liquid_glass_light(image_bytes: &[u8]) -> Result<Vec<u8>, IconError> {
    build_ico_with_style(image_bytes, IconStyle::LiquidGlassLight)
}

/// Construye un ICO multi-tamaño con el renderer elegido.
pub fn build_ico_with_style(image_bytes: &[u8], style: IconStyle) -> Result<Vec<u8>, IconError> {
    let img = image::load_from_memory(image_bytes).map_err(|e| IconError::Image(e.to_string()))?;

    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err(IconError::Image("imagen de tamaño cero".into()));
    }

    // Recorte centrado a cuadrado: los iconos de Android son cuadrados, pero un
    // bitmap puntual podría no serlo y el ICO exige cuadrado.
    let side = w.min(h);
    let x0 = (w - side) / 2;
    let y0 = (h - side) / 2;
    let rgba_img = img.to_rgba8();
    let square = image::imageops::crop_imm(&rgba_img, x0, y0, side, side).to_image();

    let mut images: Vec<(u32, Vec<u8>)> = Vec::new();
    for &size in &SIZES {
        if style == IconStyle::Original && size > side && !images.is_empty() {
            continue; // original: no ampliamos; Liquid Glass puede renderizar todas las tallas
        }
        let rendered = match style {
            IconStyle::Original => image::imageops::resize(&square, size, size, FilterType::CatmullRom),
            IconStyle::LiquidGlassLight => render_liquid_glass_light(&square, size),
        };
        images.push((size, encode_bmp_entry(size, rendered.as_raw())));
    }
    if images.is_empty() {
        // Origen más pequeño que 16 px: al menos una entrada.
        let resized = image::imageops::resize(&square, side, side, FilterType::CatmullRom);
        images.push((side, encode_bmp_entry(side, resized.as_raw())));
    }

    Ok(write_ico(&images))
}

// ---------------------------------------------------------------------------
// Pipeline completo
// ---------------------------------------------------------------------------

/// Devuelve `android:icon` (o `roundIcon` como alternativa) del manifiesto.
pub fn icon_ref(apk: &Apk) -> Result<u32, IconError> {
    let bytes = apk
        .read(apk_parse::MANIFEST_PATH)
        .map_err(|_| IconError::Missing("AndroidManifest.xml"))?;
    let root = apk_parse::axml::parse(&bytes)?;
    let app = root.child("application").ok_or(IconError::NoIconRef)?;
    app.attr("icon")
        .or_else(|| app.attr("roundIcon"))
        .and_then(|v| v.as_ref_id())
        .ok_or(IconError::NoIconRef)
}

/// Extrae el `.ico` completo de un APK.
pub fn extract_ico(apk: &Apk) -> Result<Vec<u8>, IconError> {
    let id = icon_ref(apk)?;

    let arsc_bytes = apk
        .read("resources.arsc")
        .map_err(|_| IconError::Missing("resources.arsc"))?;
    let arsc = Arsc::parse(&arsc_bytes).map_err(|_| IconError::Missing("resources.arsc válido"))?;
    let (_type, key) = arsc.resolve(id).ok_or(IconError::Unresolved(id))?;

    let cands = icon_candidates(apk, key)?;
    let best = best_candidate(&cands).ok_or_else(|| IconError::NoIconFile(key.to_string()))?;

    // Un XML solo lo soportamos si además hay raster; si no, error explícito.
    if best.ext == "xml" {
        return Err(IconError::Image(format!(
            "'{key}' solo existe como XML (icono adaptativo): falta rasterizarlo"
        )));
    }

    let bytes = apk
        .read(&best.path)
        .map_err(|_| IconError::NoIconFile(best.path.clone()))?;
    build_ico_liquid_glass_light(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_of_common_dirs() {
        assert_eq!(density_of("res/mipmap-xxxhdpi-v4"), 640);
        assert_eq!(density_of("res/mipmap-ldpi-v4"), 120);
        assert_eq!(density_of("res/drawable-hdpi-v4"), 240);
        assert_eq!(density_of("res/mipmap"), 160);
        assert_eq!(density_of("res/r"), 160);
    }

    #[test]
    fn bmp_entry_layout() {
        // 2x2 RGBA puro -> header 40 + XOR 2*2*4 + AND (fila de 4 bytes) * 2
        let rgba = [
            255, 0, 0, 255, // rojo
            0, 255, 0, 255, // verde
            0, 0, 255, 255, // azul
            255, 255, 0, 255, // amarillo
        ];
        let bmp = encode_bmp_entry(2, &rgba);
        let and_row = ((2 + 31) / 32) * 4; // 4
        assert_eq!(bmp.len(), 40 + 2 * 2 * 4 + and_row * 2);

        // biSize, biWidth, biHeight
        assert_eq!(u32::from_le_bytes([bmp[0], bmp[1], bmp[2], bmp[3]]), 40);
        assert_eq!(u32::from_le_bytes([bmp[4], bmp[5], bmp[6], bmp[7]]), 2);
        assert_eq!(u32::from_le_bytes([bmp[8], bmp[9], bmp[10], bmp[11]]), 4); // h*2
        assert_eq!(u16::from_le_bytes([bmp[12], bmp[13]]), 1); // planes
        assert_eq!(u16::from_le_bytes([bmp[14], bmp[15]]), 32); // bpp

        // Primer píxel escrito = la primera fila XOR = Y=1 (la de abajo),
        // X=0 = el azul (R0,G0,B255) -> BGRA = 255,0,0,255
        assert_eq!(&bmp[40..44], &[255, 0, 0, 255]);
    }

    #[test]
    fn ico_directory_has_one_entry_per_image() {
        let img = (16u32, vec![0u8; 40 + 16 * 16 * 4 + 4 * 16]);
        let ico = write_ico(&[img]);
        // ICONDIR: u16 reserved, u16 type, u16 count
        assert_eq!(&ico[0..4], &[0, 0, 1, 0]);
        assert_eq!(u16::from_le_bytes([ico[4], ico[5]]), 1); // count = 1
        // ICONDIRENTRY empieza en byte 6: width, height, colors, reserved
        assert_eq!(ico[6], 16); // width
        assert_eq!(ico[7], 16); // height
        // imageOffset = byte 12 dentro de la entrada (=> byte 18 del fichero)
        let offset =
            u32::from_le_bytes([ico[18], ico[19], ico[20], ico[21]]);
        assert_eq!(offset as usize, 6 + 16); // ICONDIR + 1 entrada
        assert_eq!(ico.len(), 6 + 16 + (40 + 16 * 16 * 4 + 4 * 16));
    }

    #[test]
    fn build_ico_rejects_garbage() {
        assert!(build_ico(b"not a png at all").is_err());
    }

    fn encoded_rgb(format: image::ImageFormat) -> Vec<u8> {
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            32,
            32,
            image::Rgb([80, 120, 200]),
        ));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    #[test]
    fn build_ico_accepts_jpeg() {
        let bytes = encoded_rgb(image::ImageFormat::Jpeg);
        assert!(build_ico_liquid_glass_light(&bytes).is_ok());
    }

    #[test]
    fn build_ico_accepts_webp() {
        let bytes = encoded_rgb(image::ImageFormat::WebP);
        assert!(build_ico_liquid_glass_light(&bytes).is_ok());
    }
}
