use crate::db::script::model::Script;

pub struct ScriptRepository;

crate::impl_base_repository!(ScriptRepository, Script, crate::db::schema::scripts, String);
