//! Schickt Spielern das Texturenpack von GitHub und verteilt die eigenen Items.
use std::sync::LazyLock;

use modell::{Datei, Item, NS};
use pumpkin_plugin_api::{
    Context, EventPriority, ItemStack, ItemStackExt, Plugin, PluginMetadata, Result, Server, TextComponent,
    command::{Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    commands::CommandHandler,
    events::{EventHandler, EventRef, PlayerJoinEvent},
    permission::{Permission, PermissionDefault, PermissionLevel},
    player::{JavaResourcePack, Player},
    register_plugin,
    scheduler::schedule_delayed_task,
    uuid::Uuid,
};

/// Beides traegt GitHub beim Bauen ein, deshalb braucht das Plugin keine Internetrechte.
const PACK_URL: Option<&str> = option_env!("PACK_URL");
const PACK_SHA1: Option<&str> = option_env!("PACK_SHA1");
const VERSION: &str = match option_env!("PLUGIN_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
const ADMIN: &str = "texturen:admin";
const BEFEHL: &str = "texturen:command";

static DATEI: LazyLock<Result<Datei, String>> = LazyLock::new(|| modell::lesen(include_str!("../../items.toml")));

fn datei() -> Option<&'static Datei> {
    DATEI.as_ref().ok()
}

/// Text mit `&`-Farbcodes.
fn text(s: &str) -> TextComponent {
    TextComponent::from_legacy_string_with_code(s, '&')
}

/// Aus der Pruefsumme, damit ein neues Pack auch eine neue ID hat.
fn pack_id(sha1: &str) -> Uuid {
    let teil = |von: usize| sha1.get(von..von + 16).and_then(|h| u64::from_str_radix(h, 16).ok()).unwrap_or(von as u64 + 1);
    Uuid { high: teil(0), low: teil(16) }
}

/// `false`, wenn es kein Pack gibt oder der Spieler keins bekommen kann.
async fn pack_schicken(spieler: &Player) -> bool {
    let (Some(url), Some(sha1), Some(datei), Some(java)) = (PACK_URL, PACK_SHA1, datei(), spieler.as_java()) else {
        return false;
    };
    let frage = (!datei.pack.frage.is_empty()).then(|| text(&datei.pack.frage));
    java.send_resource_pack(JavaResourcePack {
        id: pack_id(sha1),
        url: url.to_string(),
        hash: sha1.to_string(),
        forced: datei.pack.pflicht,
        prompt_message: frage,
    })
    .await;
    true
}

async fn stapel(id: &str, item: &Item, anzahl: u8) -> ItemStack {
    let stapel = ItemStack::of(item.basis.as_str(), anzahl);
    stapel.set_item_model(Some(format!("{NS}:{id}"))).await;
    // Minecraft schreibt eigene Namen sonst kursiv
    stapel.set_custom_name(Some(text(&item.name).italic(false))).await;
    if !item.beschreibung.is_empty() {
        stapel.set_lore(item.beschreibung.iter().map(|z| text(z).italic(false)).collect()).await;
    }
    stapel
}

struct BeimJoinen;

impl EventHandler<PlayerJoinEvent> for BeimJoinen {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(join) = event.get() else { return };
        let name = join.player.get_name();
        // Eine Sekunde warten, bis der Spieler ganz in der Welt ist
        schedule_delayed_task(20, move |server| async move {
            if let Some(spieler) = server.get_player_by_name(&name) {
                pack_schicken(&spieler).await;
            }
        });
    }
}

struct Befehl;

impl Befehl {
    async fn geben(server: &Server, worte: &[&str]) -> Result<String, String> {
        let (Some(wer), Some(id)) = (worte.first(), worte.get(1)) else {
            return Err("Benutzung: /texturen geben <Spieler> <Item> [Anzahl]".into());
        };
        let id = id.to_ascii_lowercase();
        let item = datei().and_then(|d| d.items.get(&id)).ok_or_else(|| format!("Das Item {id} gibt es nicht. Alle Items: /texturen liste"))?;
        let anzahl: u8 = match worte.get(2) {
            Some(n) => n.parse().ok().filter(|n| (1..=64).contains(n)).ok_or("Die Anzahl muss zwischen 1 und 64 liegen.")?,
            None => 1,
        };
        let spieler = server.get_player_by_name(wer).ok_or_else(|| format!("{wer} ist nicht online."))?;
        let inventar = spieler.get_inventory();
        // Ein Stapel darf nicht groesser sein, als das Item es erlaubt: Schwerter also einzeln
        let je = stapel(&id, item, 1).await.get_max_count().await.max(1);
        let mut rest = anzahl;
        while rest > 0 {
            let jetzt = rest.min(je);
            inventar.give_item(stapel(&id, item, jetzt).await, true).await;
            rest -= jetzt;
        }
        Ok(format!("&a{anzahl}x &r{}&a an {} gegeben.", item.name, spieler.get_name()))
    }

    async fn ausfuehren(sender: &CommandSender, server: &Server, eingabe: &str) -> Result<String, String> {
        let worte: Vec<&str> = eingabe.split_whitespace().collect();
        let admin = sender.is_console() || sender.has_permission(ADMIN.to_string()).await;
        match worte.first().copied().unwrap_or_default() {
            "" | "laden" => {
                let spieler = sender.as_player().ok_or("Benutzung: texturen <liste|geben>")?;
                if pack_schicken(&spieler).await { Ok("&aDas Texturenpack wird geladen.".into()) } else { Err("Es gibt noch kein Texturenpack. Das Plugin muss von GitHub gebaut sein.".into()) }
            }
            "liste" if admin => {
                let datei = DATEI.as_ref().map_err(Clone::clone)?;
                let items: Vec<String> = datei.items.iter().map(|(id, i)| format!("&f{id} &7({}&7)", i.name)).collect();
                Ok(if items.is_empty() { "&7Noch keine Items.".into() } else { items.join("&7, ") })
            }
            "geben" if admin => Self::geben(server, &worte[1..]).await,
            "liste" | "geben" => Err("Dafür fehlen dir die Rechte.".into()),
            _ => Err("Benutzung: /texturen [laden|liste|geben <Spieler> <Item> [Anzahl]]".into()),
        }
    }
}

impl CommandHandler for Befehl {
    async fn handle(&self, sender: CommandSender, server: Server, args: ConsumedArgs) -> Result<i32, CommandError> {
        let eingabe = match args.get_value("args") {
            Arg::Simple(s) | Arg::Msg(s) => s,
            _ => String::new(),
        };
        match Self::ausfuehren(&sender, &server, &eingabe).await {
            Ok(antwort) => {
                sender.send_message(text(&antwort));
                Ok(1)
            }
            Err(fehler) => Err(CommandError::CommandFailed(TextComponent::text(&fehler))),
        }
    }
}

struct Texturen;

impl Plugin for Texturen {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "texturen".into(),
            version: VERSION.into(),
            authors: Vec::new(),
            description: "Eigene Items mit Texturen von GitHub".into(),
            dependencies: Vec::new(),
            permissions: Vec::new(),
        }
    }

    async fn on_load(&self, context: Context) -> Result<()> {
        let datei = DATEI.as_ref().map_err(Clone::clone)?;
        let recht = |node: &str, default| Permission { node: node.into(), description: "Texturen".into(), default, children: Vec::new() };
        context.register_permission(&recht(BEFEHL, PermissionDefault::Allow))?;
        context.register_permission(&recht(ADMIN, PermissionDefault::Op(PermissionLevel::Two)))?;
        context.register_event_handler::<PlayerJoinEvent, _>(BeimJoinen, EventPriority::Normal, false);
        let args = CommandNode::argument("args", &ArgumentType::String(StringType::Greedy)).execute(Befehl);
        let befehl = Command::new(&["texturen".to_string(), "tx".to_string()], "Eigene Items und Texturen").execute(Befehl).then(args);
        context.register_command(befehl, BEFEHL.to_string()).await;
        tracing::info!("Texturen {VERSION}: {} Item(s), Pack {}", datei.items.len(), PACK_URL.unwrap_or("fehlt (nicht von GitHub gebaut)"));
        Ok(())
    }
}

register_plugin!(Texturen);
