//! `openapi.json` (versionné) doit décrire l'API telle qu'elle est : le front en génère ses types.

#[test]
fn committed_openapi_spec_is_up_to_date() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/openapi.json");
    let committed = std::fs::read_to_string(path)
        .expect("openapi.json introuvable : lancer `cargo run --bin openapi`");
    let current = botc::app::openapi_json().expect("spécification OpenAPI illisible");

    assert!(
        committed == current,
        "openapi.json n'est plus à jour : lancer `cargo run --bin openapi`, puis `npm run gen:api` \
         dans BotC-front"
    );
}
