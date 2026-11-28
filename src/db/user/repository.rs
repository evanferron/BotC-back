use diesel::{ExpressionMethods, OptionalExtension, QueryDsl, SelectableHelper};
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::common::error::ApiError;
use crate::db::schema::users::dsl;
use crate::db::user::model::{NewUser, User, UserChangeset};

pub struct UserRepository;

crate::impl_find_by_id!(UserRepository, User, crate::db::schema::users, Uuid);
crate::impl_delete!(UserRepository, crate::db::schema::users, Uuid);
crate::impl_exists!(UserRepository, crate::db::schema::users, Uuid);
crate::impl_paginate!(UserRepository, User, crate::db::schema::users, created_at);

diesel::define_sql_function!(fn lower(x: diesel::sql_types::Text) -> diesel::sql_types::Text);

impl UserRepository {
    /// Compte portant ce pseudo, sans tenir compte de la casse (« Evan » = « evan ») : c'est la
    /// règle d'unicité de la base (index sur `lower(pseudo)`).
    pub async fn find_by_pseudo(
        conn: &mut AsyncPgConnection,
        pseudo: &str,
    ) -> Result<Option<User>, ApiError> {
        dsl::users
            .filter(lower(dsl::pseudo).eq(lower(pseudo)))
            .first::<User>(conn)
            .await
            .optional()
            .map_err(ApiError::from)
    }

    /// Crée les comptes dont le pseudo est libre ; les autres sont laissés tels quels.
    /// Renvoie le nombre de comptes créés.
    pub async fn create_missing(
        conn: &mut AsyncPgConnection,
        new_users: &[NewUser],
    ) -> Result<usize, ApiError> {
        diesel::insert_into(dsl::users)
            .values(new_users)
            .on_conflict_do_nothing()
            .execute(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Comptes de ces pseudos qui ne sont ni conteur ni déjà joueurs de la partie (id, pseudo).
    pub async fn find_free_for_game(
        conn: &mut AsyncPgConnection,
        pseudos: &[String],
        game_id: Uuid,
        storyteller_id: Uuid,
    ) -> Result<Vec<(Uuid, String)>, ApiError> {
        use crate::db::schema::game_players;

        let already_in = game_players::table
            .filter(game_players::game_id.eq(game_id))
            .select(game_players::user_id);
        dsl::users
            .filter(dsl::pseudo.eq_any(pseudos))
            .filter(dsl::id.ne(storyteller_id))
            .filter(dsl::id.ne_all(already_in))
            .select((dsl::id, dsl::pseudo))
            .load(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Insère un nouvel utilisateur.
    /// La construction de `NewUser` est à la charge du service.
    pub async fn create(conn: &mut AsyncPgConnection, new_user: NewUser) -> Result<User, ApiError> {
        diesel::insert_into(dsl::users)
            .values(&new_user)
            .returning(User::as_returning())
            .get_result::<User>(conn)
            .await
            .map_err(ApiError::from)
    }

    /// Met à jour un utilisateur existant.
    /// La construction de `UserChangeset` est à la charge du service.
    pub async fn update(
        conn: &mut AsyncPgConnection,
        id: Uuid,
        changeset: UserChangeset,
    ) -> Result<User, ApiError> {
        diesel::update(dsl::users.find(id))
            .set(&changeset)
            .returning(User::as_returning())
            .get_result::<User>(conn)
            .await
            .map_err(ApiError::from)
    }
}

/// L'unicité du pseudo est garantie par la base (index unique) : sa violation, rendue en `CONFLICT`,
/// est un pseudo déjà pris (deux inscriptions ou renommages simultanés).
pub fn pseudo_conflict(error: ApiError) -> ApiError {
    if error.code() == crate::common::error::ErrorCode::Conflict {
        crate::common::error::ErrorCode::PseudoAlreadyUsed.into()
    } else {
        error
    }
}
