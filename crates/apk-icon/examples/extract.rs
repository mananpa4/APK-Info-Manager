//! Extrae el icono de un APK a un `.ico` y lista lo que contiene.
//!
//! ```text
//! cargo run -p apk-icon --example extract -- "C:\ruta\app.apk" [salida.ico]
//! ```

use apk_icon::{best_candidate, icon_candidates, icon_ref};
use apk_parse::{Apk, Arsc};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = match args.next() {
        Some(p) => p,
        None => {
            eprintln!("uso: extract <archivo.apk> [salida.ico]");
            std::process::exit(2);
        }
    };
    let out = args
        .next()
        .unwrap_or_else(|| std::env::temp_dir().join("apk_icon_test.ico").to_string_lossy().into());

    let apk = match Apk::open(&path) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    // 1) ref del manifiesto
    let id = match icon_ref(&apk) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("sin icono: {e}");
            std::process::exit(1);
        }
    };
    println!("android:icon = 0x{id:08x}");

    // 2) resources.arsc
    let arsc = match apk.read("resources.arsc").map_err(|_| "sin resources.arsc") {
        Ok(b) => Arsc::parse(&b).map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    let arsc = match arsc {
        Ok(a) => a,
        Err(e) => {
            eprintln!("arsc: {e}");
            std::process::exit(1);
        }
    };
    let (rtype, key) = match arsc.resolve(id) {
        Some(v) => v,
        None => {
            eprintln!("no resuelve 0x{id:08x}");
            std::process::exit(1);
        }
    };
    println!("recurso      = {rtype}/{key}");

    // 3) candidatos
    let cands = icon_candidates(&apk, key).unwrap_or_default();
    println!("candidatos   = {}", cands.len());
    for c in cands.iter().take(10) {
        println!(
            "   {:>4} dpi  {:<5} {}{}",
            c.density,
            c.ext,
            c.path,
            if c.nine_patch { "  [9-patch]" } else { "" }
        );
    }
    let best = match best_candidate(&cands) {
        Some(b) => b,
        None => {
            eprintln!("no hay candidato raster");
            std::process::exit(1);
        }
    };
    println!("elegido      = {} ({} dpi)", best.path, best.density);

    // 4) extraer
    let ico = match apk_icon::extract_ico(&apk) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    if let Err(e) = std::fs::write(&out, &ico) {
        eprintln!("no puedo escribir {out}: {e}");
        std::process::exit(1);
    }
    println!("ico          = {out} ({} bytes)", ico.len());

    // 5) resumen del directorio del ICO
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    println!("entradas     = {count}");
    for i in 0..count as usize {
        let o = 6 + i * 16;
        let w = if ico[o] == 0 { 256 } else { ico[o] as u32 };
        let h = if ico[o + 1] == 0 {
            256
        } else {
            ico[o + 1] as u32
        };
        let len = u32::from_le_bytes([ico[o + 8], ico[o + 9], ico[o + 10], ico[o + 11]]);
        let off = u32::from_le_bytes([ico[o + 12], ico[o + 13], ico[o + 14], ico[o + 15]]);
        let is_png = ico.len() > off as usize + 8
            && &ico[off as usize..off as usize + 8] == b"\x89PNG\r\n\x1a\n";
        println!(
            "   [{i}] {w}x{h} bytes={len} off={off} {}",
            if is_png { "PNG" } else { "BMP" }
        );
    }
}
