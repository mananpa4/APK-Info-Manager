//! Resuelve IDs de recurso del manifiesto a `(tipo, clave)` usando
//! `resources.arsc`, y lista los ficheros `res/` que podrían ser el icono.
//!
//! ```text
//! cargo run -p apk-parse --example resources -- "C:\ruta\app.apk" [ids…]
//! ```
//!
//! Sin IDs, resuelve automáticamente el `android:icon` del manifiesto.

use apk_parse::axml;
use apk_parse::{Apk, Arsc};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = match args.next() {
        Some(p) => p,
        None => {
            eprintln!("uso: resources <archivo.apk> [0x7f……]…");
            std::process::exit(2);
        }
    };

    let apk = match Apk::open(&path) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    // --- recoger los IDs a resolver ----------------------------------------
    let mut ids: Vec<u32> = args
        .map(|s| {
            let s = s.trim().trim_start_matches("0x").trim_start_matches("0X");
            u32::from_str_radix(s, 16).unwrap_or(0)
        })
        .filter(|v| *v != 0)
        .collect();

    let mut icon_ref = None;
    if ids.is_empty() {
        if let Ok(manifest) = apk.read(apk_parse::MANIFEST_PATH) {
            if let Ok(root) = axml::parse(&manifest) {
                if let Some(app) = root.child("application") {
                    if let Some(v) = app.attr("icon") {
                        if let Some(id) = v.as_ref_id() {
                            icon_ref = Some(id);
                            ids.push(id);
                        }
                    }
                    if let Some(v) = app.attr("roundIcon") {
                        if let Some(id) = v.as_ref_id() {
                            ids.push(id);
                        }
                    }
                }
            }
        }
    }

    // --- resources.arsc -----------------------------------------------------
    let arsc_bytes = match apk.read("resources.arsc") {
        Ok(b) => b,
        Err(e) => {
            eprintln!("sin resources.arsc: {e}");
            std::process::exit(1);
        }
    };
    let arsc = match Arsc::parse(&arsc_bytes) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error arsc: {e}");
            std::process::exit(1);
        }
    };

    println!("paquetes      : {}", arsc.packages.len());
    for p in &arsc.packages {
        println!(
            "   id=0x{:02x} name={} types={} keys={}",
            p.id,
            p.name,
            p.types.len(),
            p.keys.len()
        );
    }

    let mut wanted: Vec<String> = Vec::new();
    for id in &ids {
        match arsc.resolve(*id) {
            Some((t, k)) => {
                println!("0x{id:08x} -> {t}/{k}");
                wanted.push(k.to_string());
            }
            None => println!("0x{id:08x} -> (sin resolver)"),
        }
    }

    if wanted.is_empty() {
        eprintln!("no hay IDs que resolver");
        std::process::exit(1);
    }

    // --- candidatos en res/ -------------------------------------------------
    println!();
    println!("candidatos en res/:");
    let entries = apk.entries().unwrap_or_default();
    for name in &wanted {
        let mut hits: Vec<&String> = entries
            .iter()
            .filter(|e| {
                let base = e.rsplit('/').next().unwrap_or("");
                let stem = base.split('.').next().unwrap_or("");
                stem == name
            })
            .collect();
        hits.sort();
        for h in &hits {
            let dir = h.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            println!("   {name:<24} {h}   [dir={dir}]");
        }
        if hits.is_empty() {
            println!("   {name:<24} (ningún fichero coincide)");
        }
    }

    if let Some(id) = icon_ref {
        println!();
        println!("icon ref = 0x{id:08x}");
    }
}
