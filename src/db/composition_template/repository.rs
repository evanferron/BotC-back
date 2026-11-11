use crate::db::composition_template::model::CompositionTemplate;

/// Lecture seule : `find_all` liste les répartitions, `find_by_id(player_count)` en renvoie une.
pub struct CompositionTemplateRepository;

crate::impl_find_all!(
    CompositionTemplateRepository,
    CompositionTemplate,
    crate::db::schema::composition_templates
);
crate::impl_find_by_id!(
    CompositionTemplateRepository,
    CompositionTemplate,
    crate::db::schema::composition_templates,
    i32
);
