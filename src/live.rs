//! Live updates: tells open pages which topic changed.

//! Live updates: `GET /api/live` tells a signed-in page *that* something changed, never
//! what. The page then asks the ordinary endpoint, which checks access as always, so this
//! stream can neither leak data nor be the only way to learn something: a lost signal
//! costs one slow poll.
//!
//! A handler calls [`note`]. The signals leave after its response succeeded, that is after
//! its transaction committed. Routes whose changes need no exact audience are listed in
//! [`topics_for`].

use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap, HashSet},
    convert::Infallible,
    sync::{LazyLock, Mutex},
    time::Duration,
};

use axum::{
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response, sse::{Event, Sse}},
};
use tokio::{sync::{broadcast, watch}, time::Instant};

use super::{SessionUser, internal_error, optional_session_user_id};

/// Signals that arrive this close together leave as one message.
const GATHER: Duration = Duration::from_millis(120);
/// How often a stream proves it is alive and that its session still is.
const HEARTBEAT: Duration = Duration::from_secs(20);
const MAX_STREAMS_PER_USER: usize = 8;
const MAX_STREAMS: usize = 2000;

#[derive(Clone, Debug, PartialEq)]
pub enum Audience {
    Everyone,
    User(i64),
    /// Whoever linked this Minecraft account.
    Player(String),
}

#[derive(Clone, Debug)]
struct Signal {
    topic: &'static str,
    audience: Audience,
}

static SIGNALS: LazyLock<broadcast::Sender<Signal>> = LazyLock::new(|| broadcast::channel(1024).0);
static STOPPING: LazyLock<watch::Sender<bool>> = LazyLock::new(|| watch::channel(false).0);
static OPEN: LazyLock<Mutex<HashMap<i64, usize>>> = LazyLock::new(Default::default);

tokio::task_local! {
    static NOTED: RefCell<Vec<Signal>>;
}

/// Announces a change. Inside a request it waits for the response to succeed; a
/// background job calls it after its own commit.
pub fn note(topic: &'static str, audience: Audience) {
    let signal = Signal { topic, audience };
    let mut signal = Some(signal);
    let _ = NOTED.try_with(|noted| noted.borrow_mut().extend(signal.take()));
    if let Some(signal) = signal {
        let _ = SIGNALS.send(signal);
    }
}

/// Ends every open stream, so that a restart need not wait for them.
pub fn stop() {
    STOPPING.send_replace(true);
}

/// What a successful request to this route may have changed, for everyone.
fn topics_for(method: &Method, path: &str) -> &'static [&'static str] {
    if method == Method::GET || method == Method::HEAD {
        return &[];
    }
    let within = |prefixes: &[&str]| prefixes.iter().any(|prefix| {
        path.strip_prefix(prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    });
    // Questions and housekeeping that merely use POST.
    if within(&["/api/marketplace/quote", "/internal/marketplace/sync", "/internal/marketplace/listings"]) {
        return &[];
    }
    if within(&["/api/marketplace", "/api/admin/marketplace", "/internal/marketplace"]) {
        return &["market", "mail", "inventory", "stats"];
    }
    if within(&["/api/parcels", "/api/admin/mail", "/internal/mail/claim", "/internal/mail/pack"]) {
        return &["mail", "stats"];
    }
    if within(&["/api/clans", "/internal/clans/action"]) {
        return &["clans", "stats"];
    }
    if within(&["/api/bank", "/internal/bank/action", "/api/admin/balance", "/api/admin/bank"]) {
        return &["stats"];
    }
    if within(&["/internal/private/buy"]) {
        return &["privates", "inventory", "stats"];
    }
    if within(&["/internal/inventory/deletions/report"]) {
        return &["inventory"];
    }
    if within(&["/api/link", "/internal/link/claim", "/api/discord/link", "/api/telegram/link", "/internal/telegram/link/claim"]) {
        return &["links", "stats"];
    }
    if within(&["/internal/reports/notifications"]) {
        return &[];
    }
    if within(&[
        "/api/reports", "/api/admin/reports", "/internal/reports",
        "/internal/discord/reports/status", "/internal/discord/reports/create",
        "/internal/telegram/reports/status", "/internal/telegram/reports/create",
    ]) {
        return &["reports", "notifications"];
    }
    if within(&["/api/admin/news"]) {
        return &["news", "notifications"];
    }
    if within(&["/api/admin/server/maintenance"]) {
        return &["maintenance"];
    }
    &[]
}

/// Sends what the request noted once it succeeded, and drops it when it failed.
pub async fn announce_changes(request: Request, next: Next) -> Response {
    let topics = topics_for(request.method(), request.uri().path());
    let (response, noted) = NOTED.scope(RefCell::default(), async move {
        let response = next.run(request).await;
        (response, NOTED.with(|noted| noted.take()))
    }).await;
    if response.status().is_success() {
        for signal in noted.into_iter().chain(
            topics.iter().map(|topic| Signal { topic, audience: Audience::Everyone })
        ) {
            let _ = SIGNALS.send(signal);
        }
    }
    response
}

/// One open stream, counted until it is dropped.
struct Slot(i64);

impl Slot {
    fn take(user_id: i64) -> Option<Self> {
        let mut open = OPEN.lock().unwrap_or_else(|broken| broken.into_inner());
        if open.values().sum::<usize>() >= MAX_STREAMS {
            return None;
        }
        let mine = open.entry(user_id).or_default();
        if *mine >= MAX_STREAMS_PER_USER {
            return None;
        }
        *mine += 1;
        Some(Slot(user_id))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut open = OPEN.lock().unwrap_or_else(|broken| broken.into_inner());
        if let Some(mine) = open.get_mut(&self.0) {
            *mine -= 1;
            if *mine == 0 {
                open.remove(&self.0);
            }
        }
    }
}

struct Stream {
    pool: sqlx::PgPool,
    /// Only the cookie, to ask again whether the session is alive.
    headers: HeaderMap,
    user_id: i64,
    players: HashSet<String>,
    signals: broadcast::Receiver<Signal>,
    stopping: watch::Receiver<bool>,
    heartbeat: Instant,
    greeted: bool,
    _slot: Slot,
}

async fn linked_players(pool: &sqlx::PgPool, user_id: i64) -> Result<HashSet<String>, sqlx::Error> {
    let uuids: Vec<String> = sqlx::query_scalar("SELECT lower(uuid) FROM minecraft_accounts WHERE user_id = $1")
        .bind(user_id)
        .fetch_all(pool)
        .await?;
    Ok(uuids.into_iter().collect())
}

impl Stream {
    fn concerns(&self, signal: &Signal) -> bool {
        match &signal.audience {
            Audience::Everyone => true,
            Audience::User(id) => *id == self.user_id,
            Audience::Player(uuid) => self.players.contains(uuid),
        }
    }

    /// The next message, or `None` when the stream is over.
    async fn next(&mut self) -> Option<Event> {
        if !self.greeted {
            self.greeted = true;
            // Spread out, so a restart does not bring everyone back in the same instant.
            let mut random = [0u8; 2];
            let _ = getrandom::fill(&mut random);
            let retry = 1500 + u64::from(u16::from_le_bytes(random)) % 4000;
            return Some(Event::default().event("ready").data("ready").retry(Duration::from_millis(retry)));
        }
        let mut topics = BTreeSet::new();
        let mut leave_at: Option<Instant> = None;
        loop {
            let wake = leave_at.unwrap_or(self.heartbeat);
            tokio::select! {
                _ = async { let _ = self.stopping.wait_for(|stop| *stop).await; } => return None,
                received = self.signals.recv() => {
                    match received {
                        Ok(signal) if self.concerns(&signal) => { topics.insert(signal.topic); }
                        Ok(_) => continue,
                        // Too slow to hear them all: the page asks for everything once.
                        Err(broadcast::error::RecvError::Lagged(_)) => { topics.insert("all"); }
                        Err(broadcast::error::RecvError::Closed) => return None,
                    }
                    leave_at.get_or_insert_with(|| Instant::now() + GATHER);
                }
                _ = tokio::time::sleep_until(wake) => {
                    if leave_at.is_some() {
                        if topics.contains("links") {
                            self.players = linked_players(&self.pool, self.user_id).await.ok()?;
                        }
                        let topics: Vec<&str> = topics.into_iter().collect();
                        return Some(Event::default().data(topics.join(" ")));
                    }
                    // Signed out, expired or banned: the stream ends with the session.
                    if optional_session_user_id(&self.pool, &self.headers).await != Some(self.user_id) {
                        return None;
                    }
                    self.players = linked_players(&self.pool, self.user_id).await.ok()?;
                    self.heartbeat = Instant::now() + HEARTBEAT;
                    return Some(Event::default().comment(""));
                }
            }
        }
    }
}

pub async fn live_updates(
    State(pool): State<sqlx::PgPool>,
    headers: HeaderMap,
    SessionUser { user_id }: SessionUser,
) -> Result<Response, StatusCode> {
    let slot = Slot::take(user_id).ok_or(StatusCode::TOO_MANY_REQUESTS)?;
    let mut cookies = HeaderMap::new();
    for cookie in headers.get_all(header::COOKIE) {
        cookies.append(header::COOKIE, cookie.clone());
    }
    // Listen first: a change between the two steps must not be missed.
    let signals = SIGNALS.subscribe();
    let players = linked_players(&pool, user_id).await.map_err(|e| internal_error(e))?;
    let stream = Stream {
        pool,
        headers: cookies,
        user_id,
        players,
        signals,
        stopping: STOPPING.subscribe(),
        heartbeat: Instant::now() + HEARTBEAT,
        greeted: false,
        _slot: slot,
    };
    let messages = futures_util::stream::unfold(stream, |mut stream| async move {
        let event = stream.next().await?;
        Some((Ok::<_, Infallible>(event), stream))
    });
    let mut response = Sse::new(messages).into_response();
    // `no-transform` keeps the proxy from compressing, and so from holding back, a signal.
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store, no-transform"));
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_name_what_they_change() {
        let post = |path| topics_for(&Method::POST, path);
        assert_eq!(post("/api/marketplace/7/buy"), ["market", "mail", "inventory", "stats"]);
        assert_eq!(post("/api/parcels/send"), ["mail", "stats"]);
        assert_eq!(post("/api/clans/bank/deposit"), ["clans", "stats"]);
        assert_eq!(topics_for(&Method::DELETE, "/api/link/x"), ["links", "stats"]);
        // The server's own constant polling must not wake every page.
        for quiet in [
            "/internal/marketplace/sync", "/internal/marketplace/listings", "/api/marketplace/quote",
            "/internal/reports/notifications/ack", "/internal/clans/sync", "/internal/chat/sync",
            "/internal/admin/sync", "/internal/stats/report", "/internal/mail/pending", "/api/linkage",
        ] {
            assert!(post(quiet).is_empty(), "{quiet}");
        }
        assert!(topics_for(&Method::GET, "/api/parcels").is_empty());
    }

    #[test]
    fn a_user_can_open_only_so_many_streams() {
        let user = -4242;
        let slots: Vec<_> = (0..MAX_STREAMS_PER_USER).map(|_| Slot::take(user).expect("free")).collect();
        assert!(Slot::take(user).is_none());
        drop(slots);
        assert!(Slot::take(user).is_some());
        assert!(!OPEN.lock().unwrap().contains_key(&user));
    }
}
