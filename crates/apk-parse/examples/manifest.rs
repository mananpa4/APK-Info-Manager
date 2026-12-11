//! Lee el `AndroidManifest.xml` binario de un APK e imprime los campos que
//! necesitamos para el icono y para la asociación de ficheros.
//!
//! ```text
//! cargo run -p apk-parse --example manifest -- "C:\ruta\app.apk"
//! ```

use apk_parse::axml;
use apk_parse::Apk;

fn main() {
    let path = match std::env::args().nth(1) {
        Some(p) => p,
        None => {
            eprintln!("uso: manifest <archivo.apk>");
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

    let magic = apk.manifest_magic().unwrap_or(0);
    println!("fichero      : {}", path);
    println!("tamaño       : {} bytes", apk.file_size().unwrap_or(0));
    println!("manifest mag : 0x{magic:08x}  (AXML=0x00080003, texto=0x3c6d6f3c)");

    if !apk.manifest_is_binary().unwrap_or(false) {
        eprintln!("el manifiesto NO es binario: formato no soportado aún");
        std::process::exit(1);
    }

    let root = match axml::parse_apk_manifest(&apk) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error AXML: {e}");
            std::process::exit(1);
        }
    };

    if root.name != "manifest" {
        eprintln!("raíz inesperada: <{}>", root.name);
    }

    println!("paquete       : {}", root.attr_str("package").unwrap_or("?"));

    if let Some(v) = root.attr("versionCode") {
        println!("versionCode   : {}", v.as_display());
    }
    if let Some(v) = root.attr("versionName") {
        println!("versionName   : {}", v.as_display());
    }
    if let Some(v) = root.attr("compileSdkVersion") {
        println!("compileSdk    : {}", v.as_display());
    }

    // <uses-sdk android:minSdkVersion="…" android:targetSdkVersion="…"/>
    if let Some(sdk) = root.child("uses-sdk") {
        if let Some(v) = sdk.attr("minSdkVersion") {
            println!("minSdk        : {}", v.as_display());
        }
        if let Some(v) = sdk.attr("targetSdkVersion") {
            println!("targetSdk     : {}", v.as_display());
        }
    }

    // Permisos
    let perms: Vec<String> = root
        .children_named("uses-permission")
        .filter_map(|p| p.attr_str("name").map(|s| s.to_string()))
        .collect();
    println!("permisos      : {}", perms.len());
    for p in perms.iter().take(12) {
        println!("   - {p}");
    }

    // <application android:label="…" android:icon="@mipmap/…" android:roundIcon="…"/>
    if let Some(app) = root.child("application") {
        match app.attr("label") {
            Some(v) => println!("label         : {}", v.as_display()),
            None => println!("label         : (heredado del activity principal)"),
        }
        match app.attr("icon") {
            Some(v) => println!("icon          : {}", v.as_display()),
            None => println!("icon          : (ninguno)"),
        }
        if let Some(v) = app.attr("roundIcon") {
            println!("roundIcon     : {}", v.as_display());
        }
        if let Some(v) = app.attr("theme") {
            println!("theme         : {}", v.as_display());
        }
        if let Some(v) = app.attr("debuggable") {
            println!("debuggable    : {}", v.as_display());
        }
        if let Some(v) = app.attr("extractNativeLibs") {
            println!("extractNative  : {}", v.as_display());
        }

        // Actividad principal (para el nombre visible en Explorer)
        for act in app.children_named("activity") {
            let main = act
                .children_named("action")
                .any(|a| a.attr_str("name") == Some("android.intent.action.MAIN"));
            if main {
                if let Some(l) = act.attr("label") {
                    println!("label activity: {}", l.as_display());
                }
                break;
            }
        }
    }

    // --- Recuento de tipos de valor (diagnóstico del decodificador) ---------
    fn walk(e: &apk_parse::Element, counts: &mut Vec<(&'static str, usize)>) {
        for a in &e.attrs {
            let k = match a.value {
                apk_parse::Value::Str(_) => "Str",
                apk_parse::Value::Ref(_) => "Ref",
                apk_parse::Value::AttrRef(_) => "AttrRef",
                apk_parse::Value::Int(_) => "Int",
                apk_parse::Value::Float(_) => "Float",
                apk_parse::Value::Bool(_) => "Bool",
                apk_parse::Value::Color(_) => "Color",
                apk_parse::Value::Null => "Null",
            };
            match counts.iter_mut().find(|(n, _)| *n == k) {
                Some((_, c)) => *c += 1,
                None => counts.push((k, 1)),
            }
        }
        for c in &e.children {
            walk(c, counts);
        }
    }
    let mut counts = Vec::new();
    walk(&root, &mut counts);
    counts.sort_by_key(|(n, _)| *n);
    println!(
        "atributos     : {}",
        counts.iter().map(|(_, c)| *c).sum::<usize>()
    );
    for (n, c) in counts {
        println!("   {n:<9} {c}");
    }
}
