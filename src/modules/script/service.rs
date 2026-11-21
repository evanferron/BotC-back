use diesel_async::AsyncPgConnection;

use crate::common::error::{ApiError, ErrorCode};
use crate::db::repository::prelude::*;
use crate::db::role::repository::RoleRepository;
use crate::db::script::repository::ScriptRepository;
use crate::modules::script::dto::{ScriptDetailResponse, ScriptResponse, ScriptRoleResponse};

/// Liste des scripts, triés par nom.
pub async fn get_all(conn: &mut AsyncPgConnection) -> Result<Vec<ScriptResponse>, ApiError> {
    let mut scripts = ScriptRepository::find_all(conn).await?;
    scripts.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(scripts.into_iter().map(ScriptResponse::from).collect())
}

/// Script et tous ses rôles. Le tri d'affichage (par type puis par nom) est laissé au client.
pub async fn get_by_id(
    conn: &mut AsyncPgConnection,
    id: &str,
) -> Result<ScriptDetailResponse, ApiError> {
    let script = ScriptRepository::find_by_id(conn, id.to_owned())
        .await?
        .ok_or(ErrorCode::ScriptNotFound)?;
    let roles = RoleRepository::find_by_script(conn, &script.id).await?;

    Ok(ScriptDetailResponse {
        id: script.id,
        name: script.name,
        description: script.description,
        roles: roles.into_iter().map(ScriptRoleResponse::from).collect(),
    })
}
