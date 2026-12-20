//! Baut aus `items.toml`, `textures/` und `pack/` das Texturenpack: `out/pack.zip` und `out/pack.sha1`.
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Write},
    path::Path,
    process::ExitCode,
};

use modell::NS;
use serde_json::json;
use sha1::{Digest, Sha1};
use zip::{CompressionMethod, DateTime, ZipWriter, write::SimpleFileOptions};

type Dateien = BTreeMap<String, Vec<u8>>;

/// Liest PNGs und achtet auf das, was Minecraft sonst still als lila-schwarzes Muster anzeigt.
fn textur(pfad: &Path) -> Result<Vec<u8>, String> {
    let name = pfad.display();
    let daten = fs::read(pfad).map_err(|e| format!("{name}: {e}"))?;
    if daten.len() < 24 || !daten.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(format!("{name} ist keine PNG-Datei."));
    }
    let zahl = |i: usize| u32::from_be_bytes([daten[i], daten[i + 1], daten[i + 2], daten[i + 3]]);
    let (b, h) = (zahl(16), zahl(20));
    let animiert = pfad.with_extension("png.mcmeta").exists();
    if b == 0 || b > 512 || (b != h && !animiert) {
        return Err(format!("{name} hat {b}x{h} Pixel. Sie muss quadratisch und hoechstens 512x512 sein."));
    }
    Ok(daten)
}

/// Nimmt alles aus `pack/` unveraendert mit, zum Beispiel eigene Sounds oder 3D-Modelle.
fn eigene(ordner: &Path, vor: &str, raus: &mut Dateien) -> Result<(), String> {
    let Ok(liste) = fs::read_dir(ordner) else { return Ok(()) };
    for e in liste.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "LIESMICH.txt" {
            continue;
        }
        let ziel = format!("{vor}{name}");
        if e.path().is_dir() {
            eigene(&e.path(), &format!("{ziel}/"), raus)?;
        } else {
            raus.insert(ziel, fs::read(e.path()).map_err(|f| format!("{name}: {f}"))?);
        }
    }
    Ok(())
}

fn sammeln(wurzel: &Path) -> Result<Dateien, String> {
    let text = fs::read_to_string(wurzel.join("items.toml")).map_err(|e| format!("items.toml: {e}"))?;
    let datei = modell::lesen(&text)?;
    let json = |v: serde_json::Value| v.to_string().into_bytes();
    let mut raus = Dateien::new();
    raus.insert("pack.mcmeta".into(), json(json!({ "pack": { "description": datei.pack.beschreibung, "min_format": 65, "max_format": 999 } })));
    for (id, item) in &datei.items {
        let bild = wurzel.join("textures").join(&item.textur);
        raus.insert(format!("assets/{NS}/textures/item/{id}.png"), textur(&bild)?);
        if let Ok(meta) = fs::read(bild.with_extension("png.mcmeta")) {
            raus.insert(format!("assets/{NS}/textures/item/{id}.png.mcmeta"), meta);
        }
        let eltern = if item.werkzeug { "minecraft:item/handheld" } else { "minecraft:item/generated" };
        raus.insert(format!("assets/{NS}/models/item/{id}.json"), json(json!({ "parent": eltern, "textures": { "layer0": format!("{NS}:item/{id}") } })));
        raus.insert(format!("assets/{NS}/items/{id}.json"), json(json!({ "model": { "type": "minecraft:model", "model": format!("{NS}:item/{id}") } })));
    }
    eigene(&wurzel.join("pack"), "", &mut raus)?;
    Ok(raus)
}

/// Gleicher Inhalt ergibt immer die gleiche Datei und damit die gleiche Pruefsumme.
fn zippen(dateien: &Dateien) -> Result<Vec<u8>, zip::result::ZipError> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).last_modified_time(DateTime::default());
    for (name, daten) in dateien {
        zip.start_file(name.as_str(), opt)?;
        zip.write_all(daten)?;
    }
    Ok(zip.finish()?.into_inner())
}

fn bauen() -> Result<(), String> {
    let dateien = sammeln(Path::new("."))?;
    let zip = zippen(&dateien).map_err(|e| e.to_string())?;
    let sha1: String = Sha1::digest(&zip).iter().map(|b| format!("{b:02x}")).collect();
    fs::create_dir_all("out").map_err(|e| e.to_string())?;
    fs::write("out/pack.zip", &zip).map_err(|e| e.to_string())?;
    fs::write("out/pack.sha1", &sha1).map_err(|e| e.to_string())?;
    println!("pack.zip: {} Dateien, {} KB, SHA-1 {sha1}", dateien.len(), zip.len().div_ceil(1024));
    Ok(())
}

fn main() -> ExitCode {
    match bauen() {
        Ok(()) => ExitCode::SUCCESS,
        Err(fehler) => {
            // "::error::" zeigt GitHub direkt oben auf der Seite an
            eprintln!("::error::{fehler}");
            ExitCode::FAILURE
        }
    }
}
