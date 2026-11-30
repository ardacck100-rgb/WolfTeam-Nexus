//! Networking: a shared HTTP client, rate limiting and feed parsing.
//!
//! All outbound traffic goes through [`HttpClient`], which enforces timeouts,
//! a response size limit, `http(s)`-only URLs and per-host rate limiting.

pub mod feed;
pub mod rate_limit;

use std::time::Duration;

pub use rate_limit::RateLimiter;

/// Errors produced by the network layer.
#[derive(Debug, thiserror::Error)]
pub enum NetworkError {
    #[error("URL is not allowed: {0}")]
    InvalidUrl(String),
    #[error("rate limited, retry in {0:?}")]
    RateLimited(Duration),
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("server answered with status {0}")]
    Status(reqwest::StatusCode),
    #[error("response is larger than {0} bytes")]
    TooLarge(usize),
    #[error("could not parse feed: {0}")]
    Feed(String),
}

/// Thin wrapper around [`reqwest::Client`] with safe defaults.
#[derive(Clone)]
pub struct HttpClient {
    inner: reqwest::Client,
    limiter: std::sync::Arc<RateLimiter>,
}

impl HttpClient {
    /// Responses larger than this are rejected (protects memory usage).
    pub const MAX_BODY: usize = 4 * 1024 * 1024;

    /// Builds the client. Fails only if the TLS backend cannot initialise.
    pub fn new() -> Result<Self, NetworkError> {
        let inner = reqwest::Client::builder()
            .user_agent(concat!("WolfTeamNexus/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(8))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()?;
        Ok(Self {
            inner,
            // At most one request per host every two seconds.
            limiter: std::sync::Arc::new(RateLimiter::new(Duration::from_secs(2))),
        })
    }

    /// Downloads `url` and returns the body, enforcing [`Self::MAX_BODY`].
    pub async fn get_bytes(&self, url: &str) -> Result<Vec<u8>, NetworkError> {
        if !crate::utils::validation::is_http_url(url) {
            return Err(NetworkError::InvalidUrl(url.to_owned()));
        }
        let parsed =
            reqwest::Url::parse(url).map_err(|_| NetworkError::InvalidUrl(url.to_owned()))?;
        let host = parsed.host_str().unwrap_or_default().to_owned();
        self.limiter
            .check(&host)
            .map_err(NetworkError::RateLimited)?;

        let mut response = self.inner.get(parsed).send().await?;
        if !response.status().is_success() {
            return Err(NetworkError::Status(response.status()));
        }
        if response
            .content_length()
            .is_some_and(|len| len > Self::MAX_BODY as u64)
        {
            return Err(NetworkError::TooLarge(Self::MAX_BODY));
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if body.len() + chunk.len() > Self::MAX_BODY {
                return Err(NetworkError::TooLarge(Self::MAX_BODY));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }
}
