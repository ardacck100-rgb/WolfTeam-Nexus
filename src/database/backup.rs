//! JSON backup / restore of all user data.
//!
//! The bundle is versioned so future releases can migrate old exports.
//! Importing *merges* into the existing data and skips records that already
//! exist, so importing the same file twice is harmless.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{Database, DbError, DbResult};
use crate::models::{AimSessionRecord, Goal, Guide, MatchRecord, Profile};

/// Current bundle format.
pub const FORMAT_VERSION: u32 = 1;

/// Everything the user has created, serialisable to JSON.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BackupBundle {
    pub format_version: u32,
    pub app_version: String,
    pub exported_at: DateTime<Utc>,
    pub profile: Profile,
    pub matches: Vec<MatchRecord>,
    pub aim_sessions: Vec<AimSessionRecord>,
    pub goals: Vec<Goal>,
    pub favorites: Vec<(String, String)>,
    pub guides: Vec<Guide>,
}

/// Counts of imported records.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub matches: u64,
    pub aim_sessions: u64,
    pub goals: u64,
    pub favorites: u64,
    pub guides: u64,
}

impl ImportReport {
    pub fn total(&self) -> u64 {
        self.matches + self.aim_sessions + self.goals + self.favorites + self.guides
    }
}

/// Collects all user data into a bundle.
pub async fn collect(db: &Database) -> DbResult<BackupBundle> {
    let favorites = sqlx::query_as::<_, (String, String)>(
        "SELECT kind, item_id FROM favorites ORDER BY kind, item_id",
    )
    .fetch_all(db.pool())
    .await?;
    Ok(BackupBundle {
        format_version: FORMAT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        exported_at: Utc::now(),
        profile: db.profile().load().await?,
        matches: db.matches().list_all().await?,
        aim_sessions: db.aim().list_all().await?,
        goals: db.goals().list_all().await?,
        favorites,
        guides: db.guides().list_all().await?,
    })
}

/// Writes a JSON backup to `dest`.
pub async fn export_json(db: &Database, dest: &Path) -> DbResult<()> {
    let bundle = collect(db).await?;
    let json = serde_json::to_vec_pretty(&bundle)?;
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(dest, json).await?;
    Ok(())
}

/// Reads and merges a JSON backup from `src`.
pub async fn import_json(db: &Database, src: &Path) -> DbResult<ImportReport> {
    // Refuse absurdly large files instead of exhausting memory.
    const MAX_SIZE: u64 = 64 * 1024 * 1024;
    let meta = tokio::fs::metadata(src).await?;
    if meta.len() > MAX_SIZE {
        return Err(DbError::Corrupt("backup file is too large".into()));
    }
    let bytes = tokio::fs::read(src).await?;
    let bundle: BackupBundle = serde_json::from_slice(&bytes)?;
    import_bundle(db, &bundle).await
}

/// Merges a bundle into the database inside a single transaction.
pub async fn import_bundle(db: &Database, bundle: &BackupBundle) -> DbResult<ImportReport> {
    if bundle.format_version > FORMAT_VERSION {
        return Err(DbError::Corrupt(format!(
            "backup format {} is newer than supported ({FORMAT_VERSION})",
            bundle.format_version
        )));
    }
    let mut report = ImportReport::default();
    let mut tx = db.pool().begin().await?;

    for m in &bundle.matches {
        let d = &m.data;
        report.matches += sqlx::query(
            "INSERT INTO matches (played_at, kills, deaths, assists, headshots, duration_secs,
                                  outcome, weapon, map, mode, notes)
             SELECT ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?
             WHERE NOT EXISTS (SELECT 1 FROM matches WHERE played_at = ? AND kills = ?
                               AND deaths = ? AND map = ? AND mode = ?)",
        )
        .bind(d.played_at)
        .bind(d.kills)
        .bind(d.deaths)
        .bind(d.assists)
        .bind(d.headshots)
        .bind(d.duration_secs)
        .bind(d.outcome.as_str())
        .bind(&d.weapon)
        .bind(&d.map)
        .bind(&d.mode)
        .bind(&d.notes)
        .bind(d.played_at)
        .bind(d.kills)
        .bind(d.deaths)
        .bind(&d.map)
        .bind(&d.mode)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    }

    for s in &bundle.aim_sessions {
        report.aim_sessions += sqlx::query(
            "INSERT INTO aim_sessions (played_at, mode, score, hits, misses, accuracy,
                                       avg_reaction_ms, best_combo, duration_secs)
             SELECT ?, ?, ?, ?, ?, ?, ?, ?, ?
             WHERE NOT EXISTS (SELECT 1 FROM aim_sessions WHERE played_at = ? AND mode = ?
                               AND score = ?)",
        )
        .bind(s.played_at)
        .bind(s.mode.as_str())
        .bind(s.score)
        .bind(s.hits)
        .bind(s.misses)
        .bind(s.accuracy)
        .bind(s.avg_reaction_ms)
        .bind(s.best_combo)
        .bind(s.duration_secs)
        .bind(s.played_at)
        .bind(s.mode.as_str())
        .bind(s.score)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    }

    for g in &bundle.goals {
        if !(g.target.is_finite() && g.target > 0.0) {
            continue;
        }
        report.goals +=
            sqlx::query("INSERT OR IGNORE INTO goals (kind, target, created_at) VALUES (?, ?, ?)")
                .bind(g.kind.as_str())
                .bind(g.target)
                .bind(g.created_at)
                .execute(&mut *tx)
                .await?
                .rows_affected();
    }

    for (kind, item) in &bundle.favorites {
        report.favorites +=
            sqlx::query("INSERT OR IGNORE INTO favorites (kind, item_id) VALUES (?, ?)")
                .bind(kind)
                .bind(item)
                .execute(&mut *tx)
                .await?
                .rows_affected();
    }

    for g in &bundle.guides {
        report.guides += sqlx::query(
            "INSERT INTO guides (kind, title, body, link, saved, created_at)
             SELECT ?, ?, ?, ?, ?, ?
             WHERE NOT EXISTS (SELECT 1 FROM guides WHERE created_at = ? AND title = ?)",
        )
        .bind(g.kind.as_str())
        .bind(&g.title)
        .bind(&g.body)
        .bind(g.link.as_deref())
        .bind(g.saved)
        .bind(g.created_at)
        .bind(g.created_at)
        .bind(&g.title)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    }

    tx.commit().await?;

    // Only adopt the imported profile when no local profile exists yet.
    let profiles = db.profile();
    if profiles.load().await?.nickname.is_empty() && !bundle.profile.nickname.is_empty() {
        profiles.save(&bundle.profile).await?;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AimModeKind, GoalKind, MatchOutcome, NewMatch};

    async fn seeded() -> Database {
        let db = Database::in_memory().await.unwrap();
        db.matches()
            .insert(&NewMatch {
                played_at: Utc::now(),
                kills: 12,
                deaths: 4,
                assists: 1,
                headshots: 6,
                duration_secs: 480,
                outcome: MatchOutcome::Win,
                weapon: "ak47".into(),
                map: "m".into(),
                mode: "tdm".into(),
                notes: String::new(),
            })
            .await
            .unwrap();
        db.aim()
            .insert(&AimSessionRecord {
                id: 0,
                played_at: Utc::now(),
                mode: AimModeKind::Reaction,
                score: 900,
                hits: 5,
                misses: 0,
                accuracy: 1.0,
                avg_reaction_ms: 230.0,
                best_combo: 5,
                duration_secs: 12.0,
            })
            .await
            .unwrap();
        db.goals()
            .insert(GoalKind::TotalKills, 100.0, Utc::now())
            .await
            .unwrap();
        db.favorites().set("weapon", "ak47", true).await.unwrap();
        db.profile()
            .save(&Profile {
                nickname: "Alpha".into(),
                ..Profile::default()
            })
            .await
            .unwrap();
        db
    }

    #[tokio::test]
    async fn export_import_roundtrip_is_idempotent() {
        let source = seeded().await;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("backup.json");
        export_json(&source, &file).await.unwrap();

        let target = Database::in_memory().await.unwrap();
        let first = import_json(&target, &file).await.unwrap();
        assert_eq!(first.matches, 1);
        assert_eq!(first.aim_sessions, 1);
        assert_eq!(first.goals, 1);
        assert_eq!(first.favorites, 1);
        assert_eq!(target.profile().load().await.unwrap().nickname, "Alpha");

        let second = import_json(&target, &file).await.unwrap();
        assert_eq!(second.total(), 0, "re-importing must not duplicate data");
    }

    #[tokio::test]
    async fn newer_format_is_rejected() {
        let db = seeded().await;
        let mut bundle = collect(&db).await.unwrap();
        bundle.format_version = FORMAT_VERSION + 1;
        assert!(import_bundle(&db, &bundle).await.is_err());
    }
}
