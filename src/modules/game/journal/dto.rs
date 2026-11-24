use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;

/// Famille d'une ligne du journal (filtres du design C7 23a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub enum JournalCategory {
    /// Lobby, distribution, composition.
    Setup,
    Night,
    Day,
    /// Corrections du conteur, annulations.
    Correction,
    /// Fin de partie.
    End,
}

/// Une ligne du journal, rédigée pour le conteur : il y voit tout, y compris le secret.
#[derive(Debug, Serialize, ToSchema)]
pub struct JournalEntry {
    pub seq: i64,
    pub at: DateTime<Utc>,
    /// « Nuit 2 », « Jour 2 », ou `None` hors partie.
    pub phase: Option<String>,
    pub category: JournalCategory,
    pub title: String,
    pub detail: Option<String>,
    /// Événement défait par une annulation.
    pub undone: bool,
}

/// Dernière action du conteur que l'on peut annuler.
#[derive(Debug, Serialize, ToSchema)]
pub struct UndoableAction {
    pub label: String,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct JournalResponse {
    /// Du plus récent au plus ancien.
    pub entries: Vec<JournalEntry>,
    pub undo: Option<UndoableAction>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UndoResponse {
    /// Action annulée.
    pub label: String,
}
