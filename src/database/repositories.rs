//! Table repositories: row ⇄ domain model mapping.

use chrono::{DateTime, Utc};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use super::{DbError, DbResult};
use crate::models::{
    AimModeKind, AimSessionRecord, Goal, GoalKind, Guide, GuideKind, MatchOutcome, MatchRecord,
    NewMatch, NewsItem, Profile,
};

fn u32_col(row: &SqliteRow, col: &str) -> DbResult<u32> {
    let v: i64 = row.try_get(col)?;
    u32::try_from(v).map_err(|_| DbError::Corrupt(format!("{col} out of range: {v}")))
}

// ---------------------------------------------------------------------------
// Matches
// ---------------------------------------------------------------------------

/// CRUD for manually entered matches.
#[derive(Clone, Debug)]
pub struct MatchRepository {
    pool: SqlitePool,
}

impl MatchRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    fn map_row(row: &SqliteRow) -> DbResult<MatchRecord> {
        let outcome: String = row.try_get("outcome")?;
        Ok(MatchRecord {
            id: row.try_get("id")?,
            data: NewMatch {
                played_at: row.try_get("played_at")?,
                kills: u32_col(row, "kills")?,
                deaths: u32_col(row, "deaths")?,
                assists: u32_col(row, "assists")?,
                headshots: u32_col(row, "headshots")?,
                duration_secs: u32_col(row, "duration_secs")?,
                outcome: MatchOutcome::parse(&outcome)
                    .ok_or_else(|| DbError::Corrupt(format!("unknown outcome {outcome}")))?,
                weapon: row.try_get("weapon")?,
                map: row.try_get("map")?,
                mode: row.try_get("mode")?,
                notes: row.try_get("notes")?,
            },
        })
    }

    /// Inserts a match and returns its id.
    pub async fn insert(&self, m: &NewMatch) -> DbResult<i64> {
        let id = sqlx::query(
            "INSERT INTO matches (played_at, kills, deaths, assists, headshots, duration_secs,
                                  outcome, weapon, map, mode, notes)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(m.played_at)
        .bind(m.kills)
        .bind(m.deaths)
        .bind(m.assists)
        .bind(m.headshots)
        .bind(m.duration_secs)
        .bind(m.outcome.as_str())
        .bind(&m.weapon)
        .bind(&m.map)
        .bind(&m.mode)
        .bind(&m.notes)
        .execute(&self.pool)
        .await?
        .last_insert_rowid();
        Ok(id)
    }

    /// All matches, newest first.
    pub async fn list_all(&self) -> DbResult<Vec<MatchRecord>> {
        sqlx::query("SELECT * FROM matches ORDER BY played_at DESC, id DESC")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(Self::map_row)
            .collect()
    }

    pub async fn delete(&self, id: i64) -> DbResult<bool> {
        let done = sqlx::query("DELETE FROM matches WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected() > 0)
    }

    pub async fn count(&self) -> DbResult<i64> {
        Ok(sqlx::query_scalar("SELECT COUNT(*) FROM matches")
            .fetch_one(&self.pool)
            .await?)
    }
}

// ---------------------------------------------------------------------------
// Aim trainer sessions
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct AimRepository {
    pool: SqlitePool,
}

impl AimRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    fn map_row(row: &SqliteRow) -> DbResult<AimSessionRecord> {
        let mode: String = row.try_get("mode")?;
        Ok(AimSessionRecord {
            id: row.try_get("id")?,
            played_at: row.try_get("played_at")?,
            mode: AimModeKind::parse(&mode)
                .ok_or_else(|| DbError::Corrupt(format!("unknown aim mode {mode}")))?,
            score: u32_col(row, "score")?,
            hits: u32_col(row, "hits")?,
            misses: u32_col(row, "misses")?,
            accuracy: row.try_get("accuracy")?,
            avg_reaction_ms: row.try_get("avg_reaction_ms")?,
            best_combo: u32_col(row, "best_combo")?,
            duration_secs: row.try_get("duration_secs")?,
        })
    }

    pub async fn insert(&self, s: &AimSessionRecord) -> DbResult<i64> {
        let id = sqlx::query(
            "INSERT INTO aim_sessions (played_at, mode, score, hits, misses, accuracy,
                                       avg_reaction_ms, best_combo, duration_secs)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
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
        .execute(&self.pool)
        .await?
        .last_insert_rowid();
        Ok(id)
    }

    /// All sessions, newest first.
    pub async fn list_all(&self) -> DbResult<Vec<AimSessionRecord>> {
        sqlx::query("SELECT * FROM aim_sessions ORDER BY played_at DESC, id DESC")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(Self::map_row)
            .collect()
    }

    /// The most recent session of any mode.
    pub async fn latest(&self) -> DbResult<Option<AimSessionRecord>> {
        sqlx::query("SELECT * FROM aim_sessions ORDER BY played_at DESC, id DESC LIMIT 1")
            .fetch_optional(&self.pool)
            .await?
            .as_ref()
            .map(Self::map_row)
            .transpose()
    }
}

// ---------------------------------------------------------------------------
// Goals
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct GoalRepository {
    pool: SqlitePool,
}

impl GoalRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Inserts a goal; adding the same kind/target twice is a no-op.
    pub async fn insert(&self, kind: GoalKind, target: f64, now: DateTime<Utc>) -> DbResult<()> {
        sqlx::query("INSERT OR IGNORE INTO goals (kind, target, created_at) VALUES (?, ?, ?)")
            .bind(kind.as_str())
            .bind(target)
            .bind(now)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn list_all(&self) -> DbResult<Vec<Goal>> {
        sqlx::query("SELECT * FROM goals ORDER BY created_at, id")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(|row| {
                let kind: String = row.try_get("kind")?;
                Ok(Goal {
                    id: row.try_get("id")?,
                    kind: GoalKind::parse(&kind)
                        .ok_or_else(|| DbError::Corrupt(format!("unknown goal kind {kind}")))?,
                    target: row.try_get("target")?,
                    created_at: row.try_get("created_at")?,
                })
            })
            .collect()
    }

    pub async fn delete(&self, id: i64) -> DbResult<()> {
        sqlx::query("DELETE FROM goals WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Favorites
// ---------------------------------------------------------------------------

/// Favourite catalog entries (`kind` is e.g. `"weapon"`).
#[derive(Clone, Debug)]
pub struct FavoriteRepository {
    pool: SqlitePool,
}

impl FavoriteRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn list(&self, kind: &str) -> DbResult<Vec<String>> {
        Ok(
            sqlx::query_scalar("SELECT item_id FROM favorites WHERE kind = ? ORDER BY item_id")
                .bind(kind)
                .fetch_all(&self.pool)
                .await?,
        )
    }

    /// Adds or removes a favourite. Returns the new state.
    pub async fn set(&self, kind: &str, item_id: &str, favorite: bool) -> DbResult<bool> {
        if favorite {
            sqlx::query("INSERT OR IGNORE INTO favorites (kind, item_id) VALUES (?, ?)")
        } else {
            sqlx::query("DELETE FROM favorites WHERE kind = ? AND item_id = ?")
        }
        .bind(kind)
        .bind(item_id)
        .execute(&self.pool)
        .await?;
        Ok(favorite)
    }
}

// ---------------------------------------------------------------------------
// Profile
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct ProfileRepository {
    pool: SqlitePool,
}

impl ProfileRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// The stored profile, or an empty one.
    pub async fn load(&self) -> DbResult<Profile> {
        let Some(row) = sqlx::query("SELECT * FROM profile WHERE id = 1")
            .fetch_optional(&self.pool)
            .await?
        else {
            return Ok(Profile::default());
        };
        Ok(Profile {
            nickname: row.try_get("nickname")?,
            server: row.try_get("server")?,
            favorite_weapon: row.try_get("favorite_weapon")?,
            favorite_wolf: row.try_get("favorite_wolf")?,
            bio: row.try_get("bio")?,
            avatar_path: row.try_get("avatar_path")?,
            cover_path: row.try_get("cover_path")?,
        })
    }

    pub async fn save(&self, p: &Profile) -> DbResult<()> {
        sqlx::query(
            "INSERT INTO profile (id, nickname, server, favorite_weapon, favorite_wolf, bio,
                                  avatar_path, cover_path)
             VALUES (1, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
                nickname = excluded.nickname, server = excluded.server,
                favorite_weapon = excluded.favorite_weapon, favorite_wolf = excluded.favorite_wolf,
                bio = excluded.bio, avatar_path = excluded.avatar_path,
                cover_path = excluded.cover_path",
        )
        .bind(&p.nickname)
        .bind(&p.server)
        .bind(&p.favorite_weapon)
        .bind(&p.favorite_wolf)
        .bind(&p.bio)
        .bind(&p.avatar_path)
        .bind(&p.cover_path)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Guides (local social posts)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct GuideRepository {
    pool: SqlitePool,
}

impl GuideRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn insert(&self, g: &Guide) -> DbResult<i64> {
        let id = sqlx::query(
            "INSERT INTO guides (kind, title, body, link, saved, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(g.kind.as_str())
        .bind(&g.title)
        .bind(&g.body)
        .bind(g.link.as_deref())
        .bind(g.saved)
        .bind(g.created_at)
        .execute(&self.pool)
        .await?
        .last_insert_rowid();
        Ok(id)
    }

    pub async fn list_all(&self) -> DbResult<Vec<Guide>> {
        sqlx::query("SELECT * FROM guides ORDER BY created_at DESC, id DESC")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(|row| {
                let kind: String = row.try_get("kind")?;
                Ok(Guide {
                    id: row.try_get("id")?,
                    kind: GuideKind::parse(&kind)
                        .ok_or_else(|| DbError::Corrupt(format!("unknown guide kind {kind}")))?,
                    title: row.try_get("title")?,
                    body: row.try_get("body")?,
                    link: row.try_get("link")?,
                    saved: row.try_get("saved")?,
                    created_at: row.try_get("created_at")?,
                })
            })
            .collect()
    }

    pub async fn set_saved(&self, id: i64, saved: bool) -> DbResult<()> {
        sqlx::query("UPDATE guides SET saved = ? WHERE id = ?")
            .bind(saved)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete(&self, id: i64) -> DbResult<()> {
        sqlx::query("DELETE FROM guides WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// News cache
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct NewsRepository {
    pool: SqlitePool,
}

impl NewsRepository {
    /// Cached items older than this many days are pruned on every refresh.
    pub const RETENTION_DAYS: i64 = 30;

    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Upserts fetched items in a single transaction and prunes old entries.
    pub async fn store(&self, items: &[NewsItem], now: DateTime<Utc>) -> DbResult<()> {
        let mut tx = self.pool.begin().await?;
        for item in items {
            sqlx::query(
                "INSERT INTO news_cache (guid, title, link, summary, source, published_at, fetched_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(guid) DO UPDATE SET
                    title = excluded.title, link = excluded.link, summary = excluded.summary,
                    source = excluded.source, published_at = excluded.published_at,
                    fetched_at = excluded.fetched_at",
            )
            .bind(&item.guid)
            .bind(&item.title)
            .bind(&item.link)
            .bind(&item.summary)
            .bind(&item.source)
            .bind(item.published_at)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        let cutoff = now - chrono::Duration::days(Self::RETENTION_DAYS);
        sqlx::query("DELETE FROM news_cache WHERE fetched_at < ?")
            .bind(cutoff)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Newest cached items first.
    pub async fn list(&self, limit: u32) -> DbResult<Vec<NewsItem>> {
        sqlx::query(
            "SELECT * FROM news_cache
             ORDER BY COALESCE(published_at, fetched_at) DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(NewsItem {
                guid: row.try_get("guid")?,
                title: row.try_get("title")?,
                link: row.try_get("link")?,
                summary: row.try_get("summary")?,
                source: row.try_get("source")?,
                published_at: row.try_get("published_at")?,
            })
        })
        .collect()
    }

    /// When the cache was last refreshed.
    pub async fn last_fetched(&self) -> DbResult<Option<DateTime<Utc>>> {
        Ok(sqlx::query_scalar("SELECT MAX(fetched_at) FROM news_cache")
            .fetch_one(&self.pool)
            .await?)
    }

    pub async fn clear(&self) -> DbResult<u64> {
        Ok(sqlx::query("DELETE FROM news_cache")
            .execute(&self.pool)
            .await?
            .rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::Database;

    fn sample_match(kills: u32) -> NewMatch {
        NewMatch {
            played_at: Utc::now(),
            kills,
            deaths: 5,
            assists: 2,
            headshots: 3,
            duration_secs: 600,
            outcome: MatchOutcome::Win,
            weapon: "ak47".into(),
            map: "harbor".into(),
            mode: "tdm".into(),
            notes: String::new(),
        }
    }

    #[tokio::test]
    async fn match_crud() {
        let db = Database::in_memory().await.unwrap();
        let repo = db.matches();
        let id = repo.insert(&sample_match(10)).await.unwrap();
        repo.insert(&sample_match(20)).await.unwrap();
        let all = repo.list_all().await.unwrap();
        assert_eq!(all.len(), 2);
        let first = all.iter().find(|m| m.id == id).unwrap();
        let mut expected = sample_match(10);
        expected.played_at = first.data.played_at;
        assert_eq!(first.data, expected);
        assert!(repo.delete(id).await.unwrap());
        assert!(!repo.delete(id).await.unwrap());
        assert_eq!(repo.count().await.unwrap(), 1);
    }

    #[tokio::test]
    async fn goals_are_unique() {
        let db = Database::in_memory().await.unwrap();
        let repo = db.goals();
        repo.insert(GoalKind::TotalKills, 100.0, Utc::now())
            .await
            .unwrap();
        repo.insert(GoalKind::TotalKills, 100.0, Utc::now())
            .await
            .unwrap();
        repo.insert(GoalKind::KillDeathRatio, 2.0, Utc::now())
            .await
            .unwrap();
        let goals = repo.list_all().await.unwrap();
        assert_eq!(goals.len(), 2);
        repo.delete(goals[0].id).await.unwrap();
        assert_eq!(repo.list_all().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn favorites_toggle() {
        let db = Database::in_memory().await.unwrap();
        let repo = db.favorites();
        repo.set("weapon", "ak47", true).await.unwrap();
        repo.set("weapon", "ak47", true).await.unwrap();
        repo.set("weapon", "m4a1", true).await.unwrap();
        assert_eq!(repo.list("weapon").await.unwrap(), vec!["ak47", "m4a1"]);
        repo.set("weapon", "ak47", false).await.unwrap();
        assert_eq!(repo.list("weapon").await.unwrap(), vec!["m4a1"]);
    }

    #[tokio::test]
    async fn profile_upsert() {
        let db = Database::in_memory().await.unwrap();
        let repo = db.profile();
        assert_eq!(repo.load().await.unwrap(), Profile::default());
        let mut p = Profile {
            nickname: "Kurt".into(),
            ..Profile::default()
        };
        repo.save(&p).await.unwrap();
        p.bio = "Merhaba".into();
        repo.save(&p).await.unwrap();
        assert_eq!(repo.load().await.unwrap(), p);
    }

    #[tokio::test]
    async fn aim_sessions_roundtrip() {
        let db = Database::in_memory().await.unwrap();
        let repo = db.aim();
        assert!(repo.latest().await.unwrap().is_none());
        let s = AimSessionRecord {
            id: 0,
            played_at: Utc::now(),
            mode: AimModeKind::Flick,
            score: 1234,
            hits: 30,
            misses: 3,
            accuracy: 0.9,
            avg_reaction_ms: 410.5,
            best_combo: 17,
            duration_secs: 31.2,
        };
        let id = repo.insert(&s).await.unwrap();
        let latest = repo.latest().await.unwrap().unwrap();
        assert_eq!(latest.id, id);
        assert_eq!(latest.score, 1234);
        assert_eq!(latest.mode, AimModeKind::Flick);
    }

    #[tokio::test]
    async fn guides_roundtrip() {
        let db = Database::in_memory().await.unwrap();
        let repo = db.guides();
        let g = Guide {
            id: 0,
            kind: GuideKind::Build,
            title: "Sniper build".into(),
            body: "...".into(),
            link: None,
            saved: false,
            created_at: Utc::now(),
        };
        let id = repo.insert(&g).await.unwrap();
        repo.set_saved(id, true).await.unwrap();
        let all = repo.list_all().await.unwrap();
        assert!(all[0].saved);
        repo.delete(id).await.unwrap();
        assert_eq!(repo.list_all().await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn news_cache_upserts_and_prunes() {
        let db = Database::in_memory().await.unwrap();
        let repo = db.news();
        let item = |guid: &str| NewsItem {
            guid: guid.into(),
            title: "t".into(),
            link: "https://e.com".into(),
            summary: String::new(),
            source: "s".into(),
            published_at: None,
        };
        let old = Utc::now() - chrono::Duration::days(60);
        repo.store(&[item("old")], old).await.unwrap();
        repo.store(&[item("a"), item("b"), item("a")], Utc::now())
            .await
            .unwrap();
        let items = repo.list(10).await.unwrap();
        assert_eq!(
            items.len(),
            2,
            "old entry should be pruned, duplicate merged"
        );
        assert!(repo.last_fetched().await.unwrap().is_some());
        assert_eq!(repo.clear().await.unwrap(), 2);
    }

    #[tokio::test]
    async fn sqlite_export_creates_file() {
        // In-memory databases write `VACUUM INTO` targets to their own VFS,
        // so this test uses a real file like the application does.
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("live.db")).await.unwrap();
        db.matches().insert(&sample_match(1)).await.unwrap();
        let dest = dir.path().join("out").join("backup.db");
        db.export_sqlite(&dest).await.unwrap();
        let copy = Database::open(&dest).await.unwrap();
        assert_eq!(copy.matches().count().await.unwrap(), 1);
    }
}
