//! Rédaction du journal : chaque événement en une phrase pour le conteur, secret compris
//! (choix de nuit, informations reçues, statuts posés, attaques bloquées…).

use std::collections::HashMap;

use serde_json::Value;
use uuid::Uuid;

use crate::db::game_event::model::GameEvent;
use crate::db::night_action::model::NightAction;
use crate::db::nomination::model::Nomination;
use crate::db::player_message::model::{MessageKind, PlayerMessage};
use crate::db::role::model::Role;
use crate::modules::game::journal::dto::JournalCategory;

/// Ce qu'il faut pour nommer joueurs, rôles, étapes, messages et nominations.
pub struct Context<'a> {
    pub pseudos: HashMap<Uuid, String>,
    pub roles: &'a HashMap<String, Role>,
    pub steps: HashMap<Uuid, NightAction>,
    pub messages: HashMap<Uuid, PlayerMessage>,
    pub nominations: HashMap<Uuid, Nomination>,
}

fn id(value: &Value) -> Option<Uuid> {
    value.as_str().and_then(|s| s.parse().ok())
}

impl Context<'_> {
    fn player(&self, value: &Value) -> String {
        id(value)
            .and_then(|id| self.pseudos.get(&id).cloned())
            .unwrap_or_else(|| "?".to_string())
    }

    fn role(&self, role_id: &str) -> String {
        self.roles
            .get(role_id)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| role_id.to_string())
    }

    fn role_value(&self, value: &Value) -> Option<String> {
        value.as_str().map(|r| self.role(r))
    }

    fn players(&self, value: &Value) -> String {
        value
            .as_array()
            .map(|ids| ids.iter().map(|v| self.player(v)).collect::<Vec<_>>())
            .unwrap_or_default()
            .join(", ")
    }

    fn roles_list(&self, value: &Value) -> String {
        value
            .as_array()
            .map(|ids| {
                ids.iter()
                    .filter_map(|v| self.role_value(v))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
            .join(", ")
    }

    /// « Alice (Moine) » : le joueur réveillé et le rôle de l'étape.
    fn step_actor(&self, step_id: &Value, player_id: &Value) -> String {
        let step = id(step_id).and_then(|s| self.steps.get(&s));
        let role = step
            .and_then(|s| s.role_id.as_deref())
            .map(|r| self.role(r));
        let actor = match id(player_id).or_else(|| step.and_then(|s| s.actor_id)) {
            Some(p) => self.pseudos.get(&p).cloned().unwrap_or_else(|| "?".into()),
            None => "?".into(),
        };
        match role {
            Some(role) => format!("{actor} ({role})"),
            None => actor,
        }
    }

    fn nominee(&self, nomination_id: &Value) -> String {
        id(nomination_id)
            .and_then(|n| self.nominations.get(&n))
            .and_then(|n| self.pseudos.get(&n.nominee_id).cloned())
            .unwrap_or_else(|| "?".to_string())
    }

    /// Ce que le message montre au joueur, en clair.
    fn message(&self, message: &PlayerMessage) -> String {
        let p = &message.payload;
        let data = match message.kind {
            MessageKind::Text => String::new(),
            MessageKind::Players => {
                let roles = self.roles_list(&p["role_ids"]);
                let players = self.players(&p["player_ids"]);
                if roles.is_empty() {
                    players
                } else {
                    format!("{players} → {roles}")
                }
            }
            MessageKind::Roles => self.roles_list(&p["role_ids"]),
            MessageKind::Number => p["number"].to_string(),
            MessageKind::YesNo => {
                let answer = if p["answer"].as_bool() == Some(true) {
                    "Oui"
                } else {
                    "Non"
                };
                match self.players(&p["player_ids"]) {
                    players if players.is_empty() => answer.to_string(),
                    players => format!("{answer} ({players})"),
                }
            }
            MessageKind::TeamInfo => {
                let mut parts = Vec::new();
                if p["demon_ids"].is_array() {
                    parts.push(format!("Démon : {}", self.players(&p["demon_ids"])));
                }
                if p["minion_ids"].is_array() {
                    parts.push(format!("Sbires : {}", self.players(&p["minion_ids"])));
                }
                if p["bluff_role_ids"].is_array() {
                    parts.push(format!(
                        "Bluffs : {}",
                        self.roles_list(&p["bluff_role_ids"])
                    ));
                }
                parts.join(" · ")
            }
        };
        match (message.content.as_deref(), data.is_empty()) {
            (Some(content), true) => content.to_string(),
            (Some(content), false) => format!("{content} {data}"),
            (None, _) => data,
        }
    }
}

fn token_label(value: &Value) -> &'static str {
    match value.as_str() {
        Some("Poisoned") => "Empoisonné",
        Some("Drunk") => "Ivre",
        Some("Protected") => "Protégé",
        Some("RedHerring") => "Fausse piste",
        Some("Marked") => "Marqué",
        _ => "Statut",
    }
}

/// Différences d'une correction : « Vie : en vie → mort · Statuts : → Empoisonné ».
fn correction_detail(ctx: &Context, before: &Value, after: &Value) -> String {
    let show = |key: &str, value: &Value| -> String {
        match key {
            "is_alive" => if value.as_bool() == Some(true) {
                "en vie"
            } else {
                "mort"
            }
            .into(),
            "has_ghost_vote" => if value.as_bool() == Some(true) {
                "disponible"
            } else {
                "utilisé"
            }
            .into(),
            "role_id" | "shown_role_id" | "registered_role_id" => {
                ctx.role_value(value).unwrap_or_else(|| "aucun".into())
            }
            "alignment" => match value.as_str() {
                Some("Good") => "bon camp".into(),
                Some("Evil") => "mauvais camp".into(),
                _ => "—".into(),
            },
            "tokens" => {
                let tokens: Vec<&str> = value
                    .as_array()
                    .map(|t| t.iter().map(token_label).collect())
                    .unwrap_or_default();
                if tokens.is_empty() {
                    "aucun".into()
                } else {
                    tokens.join(", ")
                }
            }
            _ => value
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| "—".into()),
        }
    };
    [
        ("is_alive", "Vie"),
        ("has_ghost_vote", "Vote fantôme"),
        ("role_id", "Rôle"),
        ("shown_role_id", "Croit être"),
        ("registered_role_id", "Perçu comme"),
        ("alignment", "Équipe"),
        ("tokens", "Statuts"),
        ("note", "Note"),
    ]
    .iter()
    .filter(|(key, _)| before[key] != after[key])
    .map(|(key, label)| {
        format!(
            "{label} : {} → {}",
            show(key, &before[key]),
            show(key, &after[key])
        )
    })
    .collect::<Vec<_>>()
    .join(" · ")
}

/// Phase d'une ligne : la nuit et le jour portent le numéro de manche.
pub fn phase(category: JournalCategory, round: i32) -> Option<String> {
    match category {
        JournalCategory::Night if round <= 1 => Some("Première nuit".into()),
        JournalCategory::Night => Some(format!("Nuit {round}")),
        JournalCategory::Day => Some(format!("Jour {round}")),
        JournalCategory::Correction | JournalCategory::End if round >= 1 => {
            Some(format!("Manche {round}"))
        }
        _ => None,
    }
}

/// Une phrase par événement, ou `None` pour le bruit technique (demandes ouvertes, etc.).
pub fn describe(
    ctx: &Context,
    event: &GameEvent,
) -> Option<(JournalCategory, String, Option<String>)> {
    use JournalCategory::*;
    let p = &event.payload;
    let line = |category, title: String| Some((category, title, None));
    let detailed = |category, title: String, detail: String| {
        Some((category, title, (!detail.is_empty()).then_some(detail)))
    };
    match event.event_type.as_str() {
        // Préparation
        "player_joined" => line(
            Setup,
            format!("{} rejoint la table", ctx.player(&p["player_id"])),
        ),
        "player_left" => line(
            Setup,
            format!("{} quitte la table", ctx.player(&p["player_id"])),
        ),
        "player_kicked" => line(Setup, format!("{} est exclu", ctx.player(&p["player_id"]))),
        "player_left_table" => line(
            Correction,
            format!("{} quitte la table", ctx.player(&p["player_id"])),
        ),
        "game_paused" => line(Correction, "Partie mise en pause".into()),
        "game_resumed" => line(Correction, "Partie reprise".into()),
        "storyteller_transferred" => line(
            Correction,
            format!("{} devient le conteur", ctx.player(&p["player_id"])),
        ),
        "table_closed" => line(End, "Table fermée par le conteur".into()),
        "composition_set" => detailed(
            Setup,
            "Composition choisie".into(),
            ctx.roles_list(&p["role_ids"]),
        ),
        "distribution_started" => line(Setup, "La distribution commence".into()),
        "role_assigned" => {
            let role = ctx.role_value(&p["role_id"]).unwrap_or_default();
            let title = match ctx.role_value(&p["shown_role_id"]) {
                Some(shown) => format!(
                    "{} est {role} (croit être {shown})",
                    ctx.player(&p["player_id"])
                ),
                None => format!("{} est {role}", ctx.player(&p["player_id"])),
            };
            line(Setup, title)
        }
        "seats_reordered" => detailed(
            Setup,
            "Nouvel ordre de la table".into(),
            ctx.players(&p["player_ids"]),
        ),

        // Nuit
        "night_started" => line(Night, "La nuit tombe".into()),
        "night_choice_received" => {
            let mut targets: Vec<String> = ["target_id", "second_target_id"]
                .iter()
                .filter(|k| !p[**k].is_null())
                .map(|k| ctx.player(&p[*k]))
                .collect();
            if let Some(role) = ctx.role_value(&p["target_role_id"]) {
                targets.push(role);
            }
            let choice = if targets.is_empty() {
                "a compris".to_string()
            } else {
                format!("choisit {}", targets.join(" et "))
            };
            line(
                Night,
                format!(
                    "{} {choice}",
                    ctx.step_actor(&p["step_id"], &p["player_id"])
                ),
            )
        }
        "night_choice_modified" => line(
            Night,
            format!(
                "Vous remplacez le choix de {}",
                ctx.step_actor(&p["step_id"], &p["player_id"])
            ),
        ),
        "storyteller_message" => {
            let message = id(&p["message_id"]).and_then(|m| ctx.messages.get(&m))?;
            let who = match message.night_action_id {
                Some(step) => ctx.step_actor(&Value::String(step.to_string()), &Value::Null),
                None => ctx
                    .pseudos
                    .get(&message.recipient_id)
                    .cloned()
                    .unwrap_or_default(),
            };
            let verb = if p["automatic"].as_bool() == Some(true) {
                "apprend"
            } else {
                "reçoit votre message"
            };
            let category = if message.night_action_id.is_some() {
                Night
            } else {
                Day
            };
            let mut detail = ctx.message(message);
            if p["truthful"].as_bool() == Some(false) {
                detail.push_str(" — information fausse (empoisonné, ivre ou rôle cru)");
            }
            detailed(category, format!("{who} {verb}"), detail)
        }
        "token_applied" => {
            let token = token_label(&p["token"]);
            if p["player_id"].is_null() {
                line(Night, format!("{token} : aucun effet (capacité inactive)"))
            } else {
                line(Night, format!("{token} : {}", ctx.player(&p["player_id"])))
            }
        }
        "tokens_expired" => line(
            Night,
            "Le poison et la protection de la veille tombent".into(),
        ),
        "demon_attack_blocked" => {
            let why = if p["reason"] == "soldier" {
                "Soldat"
            } else {
                "protégé par le Moine"
            };
            line(
                Night,
                format!(
                    "Le Démon attaque {} : rien ({why})",
                    ctx.player(&p["player_id"])
                ),
            )
        }
        "night_death_proposed" => line(
            Night,
            format!("{} meurt cette nuit", ctx.player(&p["player_id"])),
        ),
        "demon_passed" => {
            let previous = ctx.role_value(&p["previous_role"]).unwrap_or_default();
            line(
                Night,
                format!("{} ({previous}) devient le Démon", ctx.player(&p["to"])),
            )
        }
        "night_resolved" => line(Night, "Nuit résolue".into()),
        "mayor_attacked" => line(
            Night,
            format!(
                "Le Démon attaque le Maire ({}) : à vous de décider qui meurt",
                ctx.player(&p["player_id"])
            ),
        ),

        // Jour
        "day_started" => line(Day, "Le jour se lève".into()),
        "player_died" => {
            let how = match p["cause"].as_str() {
                Some("slayer") => " (pourfendu)",
                Some("correction") => " (correction)",
                _ => "",
            };
            line(
                Day,
                format!("{} est mort{how}", ctx.player(&p["player_id"])),
            )
        }
        "player_revived" => line(
            Correction,
            format!("{} revient à la vie", ctx.player(&p["player_id"])),
        ),
        "council_opened" => line(Day, "Le conseil est ouvert".into()),
        "council_closed" => line(Day, "Le conseil est clos".into()),
        "player_nominated" => line(
            Day,
            format!(
                "{} nomme {}",
                ctx.player(&p["nominator_id"]),
                ctx.player(&p["nominee_id"])
            ),
        ),
        "nomination_cancelled" => line(
            Day,
            format!("Nomination de {} annulée", ctx.nominee(&p["nomination_id"])),
        ),
        "vote_opened" => line(
            Day,
            format!("Vote sur {}", ctx.nominee(&p["nomination_id"])),
        ),
        "vote_cast" => {
            let choice = if p["is_yes"].as_bool() == Some(true) {
                "pour"
            } else {
                "contre"
            };
            let ghost = if p["used_ghost_vote"].as_bool() == Some(true) {
                " (vote fantôme)"
            } else {
                ""
            };
            line(
                Day,
                format!(
                    "{} vote {choice} {}{ghost}",
                    ctx.player(&p["voter_id"]),
                    ctx.nominee(&p["nomination_id"])
                ),
            )
        }
        "vote_closed" => line(
            Day,
            format!(
                "Vote sur {} : {} pour, {} contre",
                ctx.nominee(&p["nomination_id"]),
                p["yes_count"],
                p["no_count"]
            ),
        ),
        "player_executed" => {
            let how = if p["cause"] == "virgin" {
                " (Vierge)"
            } else {
                ""
            };
            line(
                Day,
                format!("{} est exécuté{how}", ctx.player(&p["player_id"])),
            )
        }
        "slayer_shot" => {
            let result = if p["killed"].as_bool() == Some(true) {
                "la cible meurt"
            } else {
                "rien ne se passe"
            };
            line(
                Day,
                format!(
                    "{} pourfend {} : {result}",
                    ctx.player(&p["shooter_id"]),
                    ctx.player(&p["target_id"])
                ),
            )
        }
        "day_ended" => line(Day, "Fin du jour".into()),

        // Conteur et fin
        "player_corrected" => detailed(
            Correction,
            format!("Correction · {}", ctx.player(&p["player_id"])),
            correction_detail(ctx, &p["before"], &p["after"]),
        ),
        "action_undone" => line(
            Correction,
            format!("Annulé : {}", p["label"].as_str().unwrap_or("action")),
        ),
        "game_ended" | "game_result_corrected" => {
            let winner = if p["winner"] == "Evil" {
                "mauvais"
            } else {
                "bon"
            };
            detailed(
                End,
                format!("Victoire du {winner} camp"),
                p["reason"].as_str().unwrap_or_default().to_string(),
            )
        }
        // Bruit technique : demandes ouvertes et fermées, cartes, rôle vu par le joueur
        _ => None,
    }
}
