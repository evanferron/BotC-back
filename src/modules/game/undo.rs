//! Annulation des actions du conteur.
//!
//! Avant chaque action du conteur pendant la partie, l'état complet de la partie est photographié
//! (partie, joueurs, statuts, étapes de nuit, messages, nominations, votes, actions de jour, bluffs).
//! Annuler restaure la dernière photo : tout ce qui a suivi, réponses des joueurs comprises, est
//! défait, et les événements correspondants du journal sont marqués annulés (pas effacés).
//!
//! La photo et la restauration passent par du SQL brut (`to_jsonb` / `jsonb_populate_recordset`) :
//! une ligne garde exactement ses colonnes, identifiants compris, sans dupliquer chaque modèle.

use diesel::sql_types::{BigInt, Jsonb, Text, Uuid as SqlUuid};
use diesel::{QueryableByName, sql_query};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::game::model::Game;

/// Photo de l'état de la partie, en JSON.
const CAPTURE: &str = "
INSERT INTO game_snapshots (game_id, event_seq, label, state)
SELECT $1,
       COALESCE((SELECT MAX(seq) FROM game_events WHERE game_id = $1), 0) + 1,
       $2,
       jsonb_build_object(
           'game',          (SELECT to_jsonb(g) FROM games g WHERE g.id = $1),
           'players',       (SELECT COALESCE(jsonb_agg(t), '[]') FROM game_players t WHERE t.game_id = $1),
           'tokens',        (SELECT COALESCE(jsonb_agg(t), '[]') FROM player_tokens t WHERE t.game_id = $1),
           'night_actions', (SELECT COALESCE(jsonb_agg(t), '[]') FROM night_actions t WHERE t.game_id = $1),
           'messages',      (SELECT COALESCE(jsonb_agg(t), '[]') FROM player_messages t WHERE t.game_id = $1),
           'nominations',   (SELECT COALESCE(jsonb_agg(t), '[]') FROM nominations t WHERE t.game_id = $1),
           'votes',         (SELECT COALESCE(jsonb_agg(v), '[]') FROM votes v
                               JOIN nominations n ON n.id = v.nomination_id WHERE n.game_id = $1),
           'day_actions',   (SELECT COALESCE(jsonb_agg(t), '[]') FROM day_actions t WHERE t.game_id = $1),
           'demon_bluffs',  (SELECT COALESCE(jsonb_agg(t), '[]') FROM demon_bluffs t WHERE t.game_id = $1)
       )";

/// Restauration, dans l'ordre des clés étrangères. `$1` : partie, `$2` : photo.
const RESTORE: &[&str] = &[
    "UPDATE games g SET status = s.status, current_round = s.current_round, winner = s.winner,
            end_reason = s.end_reason, updated_at = NOW()
       FROM jsonb_populate_record(NULL::games, $2::jsonb -> 'game') s WHERE g.id = s.id AND g.id = $1",
    // Places libérées d'abord : l'unicité (partie, place) n'est pas différable
    "UPDATE game_players SET seat_position = NULL WHERE game_id = $1 AND $2::jsonb IS NOT NULL",
    "UPDATE game_players p SET role_id = s.role_id, shown_role_id = s.shown_role_id,
            registered_role_id = s.registered_role_id, current_alignment = s.current_alignment,
            is_alive = s.is_alive, has_ghost_vote = s.has_ghost_vote, seat_position = s.seat_position,
            pick_order = s.pick_order, storyteller_note = s.storyteller_note
       FROM jsonb_populate_recordset(NULL::game_players, $2::jsonb -> 'players') s
      WHERE p.id = s.id AND p.game_id = $1",
    "DELETE FROM votes WHERE nomination_id IN (SELECT id FROM nominations WHERE game_id = $1)
        AND $2::jsonb IS NOT NULL",
    "DELETE FROM nominations WHERE game_id = $1 AND $2::jsonb IS NOT NULL",
    "INSERT INTO nominations SELECT * FROM jsonb_populate_recordset(NULL::nominations, $2::jsonb -> 'nominations')
      WHERE $1 IS NOT NULL",
    "INSERT INTO votes SELECT * FROM jsonb_populate_recordset(NULL::votes, $2::jsonb -> 'votes')
      WHERE $1 IS NOT NULL",
    "DELETE FROM player_messages WHERE game_id = $1 AND $2::jsonb IS NOT NULL",
    "DELETE FROM night_actions WHERE game_id = $1 AND $2::jsonb IS NOT NULL",
    "INSERT INTO night_actions SELECT * FROM jsonb_populate_recordset(NULL::night_actions, $2::jsonb -> 'night_actions')
      WHERE $1 IS NOT NULL",
    "INSERT INTO player_messages SELECT * FROM jsonb_populate_recordset(NULL::player_messages, $2::jsonb -> 'messages')
      WHERE $1 IS NOT NULL",
    "DELETE FROM player_tokens WHERE game_id = $1 AND $2::jsonb IS NOT NULL",
    "INSERT INTO player_tokens SELECT * FROM jsonb_populate_recordset(NULL::player_tokens, $2::jsonb -> 'tokens')
      WHERE $1 IS NOT NULL",
    "DELETE FROM day_actions WHERE game_id = $1 AND $2::jsonb IS NOT NULL",
    "INSERT INTO day_actions SELECT * FROM jsonb_populate_recordset(NULL::day_actions, $2::jsonb -> 'day_actions')
      WHERE $1 IS NOT NULL",
    "DELETE FROM demon_bluffs WHERE game_id = $1 AND $2::jsonb IS NOT NULL",
    "INSERT INTO demon_bluffs SELECT * FROM jsonb_populate_recordset(NULL::demon_bluffs, $2::jsonb -> 'demon_bluffs')
      WHERE $1 IS NOT NULL",
];

/// Photographie la partie avant une action du conteur. À appeler dans la transaction de l'action,
/// une fois les vérifications passées : si l'action échoue, la photo disparaît avec elle.
pub(crate) async fn take_snapshot(
    conn: &mut AsyncPgConnection,
    game: &Game,
    label: &str,
) -> Result<(), ApiError> {
    sql_query(CAPTURE)
        .bind::<SqlUuid, _>(game.id)
        .bind::<Text, _>(label)
        .execute(conn)
        .await?;
    Ok(())
}

/// Dernière action annulable.
#[derive(Debug, QueryableByName)]
pub struct Snapshot {
    #[diesel(sql_type = SqlUuid)]
    pub id: Uuid,
    #[diesel(sql_type = BigInt)]
    pub event_seq: i64,
    #[diesel(sql_type = Text)]
    pub label: String,
    #[diesel(sql_type = Jsonb)]
    pub state: serde_json::Value,
    #[diesel(sql_type = diesel::sql_types::Timestamptz)]
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Dernière action du conteur qui n'a pas encore été annulée.
pub(crate) async fn last_snapshot(
    conn: &mut AsyncPgConnection,
    game_id: Uuid,
) -> Result<Option<Snapshot>, ApiError> {
    let mut rows = sql_query(
        "SELECT id, event_seq, label, state, created_at FROM game_snapshots
          WHERE game_id = $1 AND NOT is_undone ORDER BY created_at DESC, event_seq DESC LIMIT 1",
    )
    .bind::<SqlUuid, _>(game_id)
    .load::<Snapshot>(conn)
    .await?;
    Ok(rows.pop())
}

/// Restaure la photo et marque annulés la photo et les événements qui l'ont suivie.
pub(crate) async fn restore(
    conn: &mut AsyncPgConnection,
    game_id: Uuid,
    snapshot: &Snapshot,
) -> Result<(), ApiError> {
    for statement in RESTORE {
        sql_query(*statement)
            .bind::<SqlUuid, _>(game_id)
            .bind::<Jsonb, _>(&snapshot.state)
            .execute(conn)
            .await?;
    }
    sql_query(
        "UPDATE game_events SET is_undone = TRUE
          WHERE game_id = $1 AND seq >= $2 AND NOT is_undone",
    )
    .bind::<SqlUuid, _>(game_id)
    .bind::<BigInt, _>(snapshot.event_seq)
    .execute(conn)
    .await?;
    // La photo annulée et toutes celles prises après (déjà annulées ou non) sont closes
    sql_query(
        "UPDATE game_snapshots SET is_undone = TRUE
          WHERE game_id = $1 AND (id = $2 OR event_seq > $3)",
    )
    .bind::<SqlUuid, _>(game_id)
    .bind::<SqlUuid, _>(snapshot.id)
    .bind::<BigInt, _>(snapshot.event_seq)
    .execute(conn)
    .await?;
    Ok(())
}
