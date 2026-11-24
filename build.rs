//! Les migrations sont embarquées dans le binaire (`embed_migrations!` dans `src/db/mod.rs`) : sans
//! cette ligne, Cargo ne recompile pas quand seul un fichier de `migrations/` change, et la nouvelle
//! migration n'est ni appliquée au démarrage ni dans les tests.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
