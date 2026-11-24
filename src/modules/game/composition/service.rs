//! Composition choisie par le conteur, modifiable tant que la partie est dans le lobby.

use diesel_async::{AsyncConnection, AsyncPgConnection};
use uuid::Uuid;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::composition_template::model::CompositionTemplate;
use crate::db::composition_template::repository::CompositionTemplateRepository;
use crate::db::game::model::{Game, GameStatus};
use crate::db::game::repository::GameRepository;
use crate::db::game_card::model::NewGameCard;
use crate::db::game_card::repository::GameCardRepository;
use crate::db::game_event::model::EventAudience;
use crate::db::repository::prelude::*;
use crate::db::role::model::Role;
use crate::db::role::repository::RoleRepository;
use crate::modules::game::composition::draw::{DrawnCard, draw_composition};
use crate::modules::game::composition::dto::{
    CompositionCard, CompositionResponse, CompositionSuggestion, DrawnCompositionResponse,
    SetCompositionRequest,
};
use crate::modules::game::composition::presets::{build_preset, presets_for};
use crate::modules::game::composition::rules::{ChosenCard, validate_composition};
use crate::modules::game::service::{game_not_found, log_event, require_storyteller};

async fn to_response(
    conn: &mut AsyncPgConnection,
    game: &Game,
) -> Result<CompositionResponse, ApiError> {
    let cards: Vec<CompositionCard> = GameCardRepository::find_by_game(conn, game.id)
        .await?
        .into_iter()
        .map(|card| CompositionCard {
            role_id: card.role_id,
            shown_role_id: card.shown_role_id,
        })
        .collect();
    let recommended = CompositionTemplateRepository::find_by_id(conn, game.player_count)
        .await?
        .map(Into::into);
    Ok(CompositionResponse {
        random: cards.is_empty(),
        cards,
        recommended,
    })
}

/// Composition actuelle et répartition conseillée.
pub async fn get_composition(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<CompositionResponse, ApiError> {
    let game = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(game_not_found)?;
    require_storyteller(conn, &game, user_id, "read the composition").await?;
    to_response(conn, &game).await
}

/// Remplace la composition. Une liste vide revient au tirage au hasard au lancement.
pub async fn set_composition(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
    payload: SetCompositionRequest,
) -> Result<CompositionResponse, ApiError> {
    conn.transaction::<_, ApiError, _>(async move |conn| {
        let game = GameRepository::find_by_id_for_update(conn, id)
            .await?
            .ok_or_else(game_not_found)?;
        require_storyteller(conn, &game, user_id, "choose the composition").await?;
        if game.status != GameStatus::Lobby {
            return Err(ApiError::new(ErrorCode::WrongPhase)
                .with_detail("The composition can only be changed before the game starts"));
        }

        let chosen: Vec<ChosenCard> = payload
            .cards
            .into_iter()
            .map(|c| ChosenCard {
                role_id: c.role_id,
                shown_role_id: c.shown_role_id,
            })
            .collect();
        let drawn = if chosen.is_empty() {
            Vec::new()
        } else {
            let roles = RoleRepository::find_by_script(conn, &game.script_id).await?;
            validate_composition(
                &roles,
                game.player_count as usize,
                &chosen,
                &mut rand::rng(),
            )
            .map_err(|detail| ApiError::new(ErrorCode::InvalidComposition).with_detail(detail))?
        };

        GameCardRepository::delete_by_game(conn, game.id).await?;
        if !drawn.is_empty() {
            let new_cards = drawn
                .iter()
                .map(|card| NewGameCard {
                    game_id: game.id,
                    role_id: card.role_id.clone(),
                    shown_role_id: card.shown_role_id.clone(),
                })
                .collect();
            GameCardRepository::create_many(conn, new_cards).await?;
        }

        // Secret : seul le conteur connaît les rôles en jeu
        log_event(
            conn,
            &game,
            "composition_set",
            EventAudience::Storyteller,
            None,
            user_id,
            serde_json::json!({ "role_ids": drawn.iter().map(|c| &c.role_id).collect::<Vec<_>>() }),
        )
        .await?;

        to_response(conn, &game).await
    })
    .await
}

impl From<DrawnCard> for CompositionCard {
    fn from(card: DrawnCard) -> Self {
        Self {
            role_id: card.role_id,
            shown_role_id: card.shown_role_id,
        }
    }
}

impl From<ChosenCard> for CompositionCard {
    fn from(card: ChosenCard) -> Self {
        Self {
            role_id: card.role_id,
            shown_role_id: card.shown_role_id,
        }
    }
}

/// Partie, rôles du script et répartition conseillée : de quoi proposer une composition.
async fn load_for_proposal(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<(Game, Vec<Role>, CompositionTemplate), ApiError> {
    let game = GameRepository::find_by_id(conn, id)
        .await?
        .ok_or_else(game_not_found)?;
    require_storyteller(conn, &game, user_id, "prepare a composition").await?;
    let template = CompositionTemplateRepository::find_by_id(conn, game.player_count)
        .await?
        .ok_or_else(|| {
            ApiError::new(ErrorCode::BadRequest).with_detail(format!(
                "No recommended breakdown for {} players",
                game.player_count
            ))
        })?;
    let roles = RoleRepository::find_by_script(conn, &game.script_id).await?;
    Ok((game, roles, template))
}

/// Compositions conseillées du script, construites pour le nombre de joueurs de la partie.
pub async fn get_suggestions(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Vec<CompositionSuggestion>, ApiError> {
    let (game, roles, template) = load_for_proposal(conn, user_id, id).await?;
    Ok(presets_for(&game.script_id)
        .iter()
        // Une composition qui ne tient pas dans ce script n'est pas proposée
        .filter_map(|preset| {
            build_preset(&roles, &template, preset)
                .ok()
                .map(|cards| CompositionSuggestion {
                    id: preset.id.to_string(),
                    name: preset.name.to_string(),
                    description: preset.description.to_string(),
                    cards: cards.into_iter().map(Into::into).collect(),
                })
        })
        .collect())
}

/// Tire une composition au hasard selon la répartition conseillée, sans l'enregistrer : le conteur
/// la retouche avant de l'enregistrer.
pub async fn draw(
    conn: &mut AsyncPgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<DrawnCompositionResponse, ApiError> {
    let (_, roles, template) = load_for_proposal(conn, user_id, id).await?;
    let cards =
        draw_composition(&roles, &template, &mut rand::rng()).map_err(ApiError::internal)?;
    Ok(DrawnCompositionResponse {
        cards: cards.into_iter().map(Into::into).collect(),
    })
}
