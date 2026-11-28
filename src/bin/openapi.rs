//! Écrit la spécification OpenAPI de l'API dans `openapi.json`, à la racine du dépôt.
//!
//! Usage :
//!   cargo run --bin openapi           écrit openapi.json
//!   cargo run --bin openapi -- -      affiche la spécification sur la sortie standard
//!
//! Le front génère ses types TypeScript à partir de ce fichier (`npm run gen:api` dans BotC-front) :
//! le relancer après tout changement de route, de DTO ou de code d'erreur, et commiter le résultat.
//! Ni configuration ni base de données ne sont nécessaires. `tests/openapi.rs` échoue tant que le
//! fichier n'est pas à jour.

use std::process::ExitCode;

/// Fichier versionné, à la racine du dépôt quel que soit le dossier d'où la commande est lancée.
const OUTPUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/openapi.json");

fn main() -> ExitCode {
    let json = match botc::app::openapi_json() {
        Ok(json) => json,
        Err(err) => {
            eprintln!("Spécification OpenAPI illisible : {err}");
            return ExitCode::FAILURE;
        }
    };

    if std::env::args().nth(1).as_deref() == Some("-") {
        print!("{json}");
        return ExitCode::SUCCESS;
    }

    match std::fs::write(OUTPUT, json) {
        Ok(()) => {
            eprintln!("Spécification écrite dans {OUTPUT}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("Écriture de {OUTPUT} impossible : {err}");
            ExitCode::FAILURE
        }
    }
}
