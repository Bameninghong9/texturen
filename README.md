# Texturen

Pumpkin-Plugin in Rust: eigene Items mit eigenen Texturen. GitHub baut Plugin und Texturenpack und hostet beides.

## Neues Item

1. Textur als PNG in `textures` hochladen (quadratisch, zum Beispiel 16x16).
2. In `items.toml` einen Block ergänzen:

   ```toml
   [items.eisstab]
   name = "&bEisstab"
   basis = "minecraft:stick"
   textur = "eisstab.png"
   werkzeug = true
   ```

3. Speichern. Unter **Actions** siehst du, ob der Bau geklappt hat. Danach liegt eine neue Version unter **Releases**.
4. `texturen.wasm` auf dem Server ersetzen und Pumpkin neu starten.

## Befehle

| Befehl | Wirkung | Wer |
|---|---|---|
| `/texturen` | Pack neu laden | alle |
| `/texturen liste` | Alle Items zeigen | Admins |
| `/texturen geben <Spieler> <Item> [Anzahl]` | Item geben | Admins |

## Gut zu wissen

- Das Repository muss **öffentlich** sein, sonst können Spieler das Pack nicht laden. Lade nur Texturen hoch, die du benutzen darfst.
- Die Pumpkin-Version steht in `Cargo.toml` beim Tag von `pumpkin-plugin-api`.
- Die Texturen sehen nur Java-Spieler. Bedrock-Spieler sehen das normale Item.
