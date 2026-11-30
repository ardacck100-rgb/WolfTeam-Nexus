//! News service: fetches configured RSS feeds and caches them in `SQLite`.
//!
//! The cache makes news available offline and instantly at start-up; the
//! network is only touched when the cache is stale (or the user forces a
//! refresh, which is itself rate limited by the HTTP client).

use chrono::{DateTime, Utc};

use crate::database::Database;
use crate::models::NewsItem;
use crate::network::{HttpClient, feed};

/// Result of a refresh attempt.
#[derive(Debug, Default)]
pub struct RefreshOutcome {
    /// Items now in the cache (newest first).
    pub items: Vec<NewsItem>,
    /// Number of items fetched from the network (0 if the cache was fresh).
    pub fetched: usize,
    /// Human readable per-feed errors.
    pub errors: Vec<String>,
}

/// `true` when the cache should be refreshed.
pub fn is_stale(
    last_fetched: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
    max_age_minutes: u32,
) -> bool {
    last_fetched.is_none_or(|t| now - t >= chrono::Duration::minutes(i64::from(max_age_minutes)))
}

/// Loads cached news without touching the network.
pub async fn cached(db: &Database, limit: u32) -> anyhow::Result<Vec<NewsItem>> {
    Ok(db.news().list(limit).await?)
}

/// Refreshes the cache if stale (or `force`), then returns the cached items.
pub async fn refresh(
    db: Database,
    http: HttpClient,
    feeds: Vec<String>,
    max_age_minutes: u32,
    force: bool,
) -> anyhow::Result<RefreshOutcome> {
    let repo = db.news();
    let now = Utc::now();
    let mut outcome = RefreshOutcome::default();

    if force || is_stale(repo.last_fetched().await?, now, max_age_minutes) {
        let mut all = Vec::new();
        for url in &feeds {
            match http.get_bytes(url).await {
                Ok(bytes) => match feed::parse_rss(&bytes, url) {
                    Ok(items) => all.extend(items),
                    Err(e) => outcome.errors.push(format!("{url}: {e}")),
                },
                Err(e) => outcome.errors.push(format!("{url}: {e}")),
            }
        }
        for e in &outcome.errors {
            tracing::warn!("news refresh: {e}");
        }
        outcome.fetched = all.len();
        if !all.is_empty() {
            repo.store(&all, now).await?;
        }
    }
    outcome.items = repo.list(100).await?;
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staleness() {
        let now = Utc::now();
        assert!(is_stale(None, now, 30));
        assert!(!is_stale(
            Some(now - chrono::Duration::minutes(10)),
            now,
            30
        ));
        assert!(is_stale(Some(now - chrono::Duration::minutes(30)), now, 30));
    }
}

/// Shared, UI-facing news state (owned by [`crate::app::AppContext`] so the
/// dashboard and the companion show the same data without double fetching).
#[derive(Debug, Default)]
pub struct NewsFeed {
    pub items: Vec<NewsItem>,
    pub last_error: Option<String>,
    task: Option<crate::app::task::Pending<anyhow::Result<RefreshOutcome>>>,
    started: bool,
}

impl NewsFeed {
    /// Starts the initial (non-forced) refresh once per session.
    pub fn ensure_started(
        &mut self,
        spawner: &crate::app::task::Spawner,
        db: &Database,
        http: &HttpClient,
        config: &crate::config::NewsConfig,
    ) {
        if !self.started {
            self.started = true;
            self.refresh(spawner, db, http, config, false);
        }
    }

    /// Starts a refresh unless one is already running.
    pub fn refresh(
        &mut self,
        spawner: &crate::app::task::Spawner,
        db: &Database,
        http: &HttpClient,
        config: &crate::config::NewsConfig,
        force: bool,
    ) {
        if self.task.is_some() {
            return;
        }
        self.task = Some(spawner.spawn(refresh(
            db.clone(),
            http.clone(),
            config.feeds.clone(),
            config.refresh_minutes,
            force,
        )));
    }

    pub fn is_loading(&self) -> bool {
        self.task.is_some()
    }

    /// Collects a finished refresh. Returns `true` when new data arrived.
    pub fn poll(&mut self) -> bool {
        match crate::app::task::take_result(&mut self.task) {
            Some(Ok(outcome)) => {
                self.items = outcome.items;
                self.last_error = (!outcome.errors.is_empty()).then(|| outcome.errors.join("\n"));
                true
            }
            Some(Err(e)) => {
                tracing::error!("news refresh failed: {e:#}");
                self.last_error = Some(format!("{e:#}"));
                true
            }
            None => false,
        }
    }

    /// Clears the in-memory copy (after the cache was wiped).
    pub fn reset(&mut self) {
        self.items.clear();
        self.last_error = None;
    }
}
