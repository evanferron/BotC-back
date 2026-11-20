use crate::db::role::model::Role;

pub struct RoleRepository;

crate::impl_base_repository!(RoleRepository, Role, crate::db::schema::roles, String);

impl RoleRepository {
    /// Rôles d'un script.
    pub async fn find_by_script(
        conn: &mut diesel_async::AsyncPgConnection,
        script_id: &str,
    ) -> Result<Vec<Role>, crate::common::error::ApiError> {
        use crate::db::schema::roles::dsl;
        use diesel::{ExpressionMethods, QueryDsl, SelectableHelper};
        use diesel_async::RunQueryDsl;

        dsl::roles
            .filter(dsl::script_id.eq(script_id))
            .order(dsl::id.asc())
            .select(Role::as_select())
            .load::<Role>(conn)
            .await
            .map_err(crate::common::error::ApiError::from)
    }
}
