use crate::db::role::model::Role;

pub struct RoleRepository;

crate::impl_base_repository!(RoleRepository, Role, crate::db::schema::roles, String);
