//! Liest und prueft `items.toml`. Wird vom Packer und vom Plugin benutzt.
use std::collections::BTreeMap;

use serde::Deserialize;

/// Namensraum aller Dateien im Pack und der Modelle auf den Items.
pub const NS: &str = "texturen";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Datei {
    pub pack: Pack,
    #[serde(default)]
    pub items: BTreeMap<String, Item>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pack {
    pub beschreibung: String,
    #[serde(default)]
    pub frage: String,
    #[serde(default)]
    pub pflicht: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub name: String,
    pub basis: String,
    pub textur: String,
    #[serde(default)]
    pub werkzeug: bool,
    #[serde(default)]
    pub beschreibung: Vec<String>,
}

pub fn lesen(text: &str) -> Result<Datei, String> {
    let datei: Datei = toml::from_str(text).map_err(|e| format!("items.toml: {e}"))?;
    let klein = |s: &str, extra: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || extra.contains(c));
    for (id, item) in &datei.items {
        if !klein(id, "_") || id.len() > 48 {
            return Err(format!("Item \"{id}\": Die ID darf nur a-z, 0-9 und _ enthalten."));
        }
        if !item.basis.strip_prefix("minecraft:").is_some_and(|b| klein(b, "_")) {
            return Err(format!("Item \"{id}\": basis muss so aussehen: minecraft:diamond_sword"));
        }
        let t = &item.textur;
        if !t.ends_with(".png") || t.contains(['/', '\\']) || t.starts_with('.') {
            return Err(format!("Item \"{id}\": textur muss eine .png-Datei direkt im Ordner textures sein."));
        }
    }
    Ok(datei)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn die_mitgelieferte_datei_stimmt() {
        let d = lesen(include_str!("../../items.toml")).unwrap();
        assert!(d.items.contains_key("rubinschwert"));
    }

    #[test]
    fn fehler_werden_erkannt() {
        let item = |id: &str, basis: &str, textur: &str| format!("[pack]\nbeschreibung=\"x\"\n[items.{id}]\nname=\"a\"\nbasis=\"{basis}\"\ntextur=\"{textur}\"\n");
        assert!(lesen(&item("gut_1", "minecraft:paper", "a.png")).is_ok());
        assert!(lesen(&item("Gross", "minecraft:paper", "a.png")).is_err());
        assert!(lesen(&item("a", "paper", "a.png")).is_err());
        assert!(lesen(&item("a", "minecraft:paper", "../a.png")).is_err());
        assert!(lesen("[pack]\nbeschreibung=\"x\"\npflich=true\n").is_err());
    }
}
