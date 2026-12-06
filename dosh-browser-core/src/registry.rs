//! `registry.rs` — Live session registry for the bridged/attached connection model.
//!
//! The REST server historically held a single process-wide `Arc<Mutex<Session>>`
//! (one process = one session). The "SSH-like" bridge needs many **isolated**
//! live sessions, each addressable by id, so that a model/client can attach to a
//! specific running session over a persistent channel and drive it across many
//! turns without a new connection clobbering another connection's context.
//!
//! This module owns:
//!   * a `HashMap<SessionId, SessionSlot>` of resident sessions,
//!   * an attachment guard per session so two connections do not interleave
//!     commands on the same live DOM/isolate unless they explicitly share it.
//!
//! Isolation model: each session is behind its own `Arc<Mutex<Session>>`, so
//! commands on different sessions run fully in parallel. A single session is
//! still serialized by its own lock (the V8 isolate is not re-entrant). The
//! `attached` flag is advisory bookkeeping used by the bridge to refuse a
//! second exclusive attach to the same session.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use reqwest::Client;
use tokio::sync::Mutex;

use crate::session::Session;

/// A resident session plus its attachment bookkeeping.
pub struct SessionSlot {
    pub session: Arc<Mutex<Session>>,
    /// Number of live bridge connections currently attached to this session.
    pub attachments: AtomicU64,
    /// Epoch-millis of creation, for idle reporting.
    pub created_ms: u64,
    /// S4 (topics 09/12): the session's WRITE lease. `lease_id` is None
    /// when unleased; an active lease fences every other writer.
    pub lease: tokio::sync::Mutex<Option<Lease>>,
    /// The highest fencing token ever issued for this session. A writer
    /// must carry a token >= the session's `fence_high_water` to act —
    /// a stale lease holder (crashed, network-partitioned) can never
    /// overwrite a newer writer's work.
    pub fence_high_water: AtomicU64,
}

/// A writer lease over one session (S4).
#[derive(Clone, Debug)]
pub struct Lease {
    pub lease_id: String,
    /// Monotonic fencing token; strictly increasing per session.
    pub fencing_token: u64,
    /// Epoch-ms when the lease expires (self-healing after a crashed
    /// holder: an expired lease may be stolen without an explicit
    /// release, and the token bump fences the dead holder forever).
    pub expires_ms: u64,
    pub heartbeat_ms: u64,
}

impl SessionSlot {
    fn new(session: Session) -> Self {
        Self {
            session: Arc::new(Mutex::new(session)),
            attachments: AtomicU64::new(0),
            created_ms: now_ms(),
            lease: tokio::sync::Mutex::new(None),
            fence_high_water: AtomicU64::new(0),
        }
    }
}

/// Thread-safe registry of live sessions, shared across every transport.
#[derive(Clone)]
pub struct SessionRegistry {
    inner: Arc<Mutex<HashMap<String, Arc<SessionSlot>>>>,
    client: Client,
}

impl SessionRegistry {
    pub fn new(client: Client) -> Self {
        Self {
            inner: Arc::new(Mutex::new(HashMap::new())),
            client,
        }
    }

    /// Create a fresh isolated session, register it, and return its id + handle.
    pub async fn create(&self) -> (String, Arc<SessionSlot>) {
        let session = Session::new(self.client.clone());
        let id = session.id.clone();
        let slot = Arc::new(SessionSlot::new(session));
        self.inner.lock().await.insert(id.clone(), slot.clone());
        (id, slot)
    }

    /// Look up an existing session slot by id.
    pub async fn get(&self, id: &str) -> Option<Arc<SessionSlot>> {
        self.inner.lock().await.get(id).cloned()
    }

    /// List live session ids with attachment + age metadata.
    pub async fn list(&self) -> Vec<serde_json::Value> {
        let map = self.inner.lock().await;
        map.iter()
            .map(|(id, slot)| {
                serde_json::json!({
                    "session_id": id,
                    "attachments": slot.attachments.load(Ordering::SeqCst),
                    "created_ms": slot.created_ms,
                })
            })
            .collect()
    }

    /// Remove a session from the registry. Returns true if it existed.
    pub async fn remove(&self, id: &str) -> bool {
        self.inner.lock().await.remove(id).is_some()
    }

    /// Attach to a session, creating it if `id` is None or unknown-and-create.
    /// `exclusive` refuses the attach when another connection already holds it.
    pub async fn attach(
        &self,
        id: Option<&str>,
        exclusive: bool,
    ) -> Result<(String, Arc<SessionSlot>), String> {
        let slot = match id {
            Some(existing) => match self.get(existing).await {
                Some(s) => s,
                None => {
                    // Attaching to a named-but-unknown session creates it under
                    // a fresh id (the caller gets the real id back).
                    return Ok(self.create().await);
                }
            },
            None => return Ok(self.create().await),
        };

        if exclusive && slot.attachments.load(Ordering::SeqCst) > 0 {
            return Err(format!(
                "session '{}' is already attached exclusively",
                id.unwrap_or_default()
            ));
        }
        slot.attachments.fetch_add(1, Ordering::SeqCst);
        Ok((id.unwrap_or_default().to_string(), slot))
    }

    /// Detach a connection from a session (decrements the attachment count).
    pub async fn detach(&self, id: &str) {
        if let Some(slot) = self.get(id).await {
            let prev = slot.attachments.load(Ordering::SeqCst);
            if prev > 0 {
                slot.attachments.fetch_sub(1, Ordering::SeqCst);
            }
        }
    }

    /// S4: acquire (or steal an expired) WRITE lease on a session.
    /// Returns the lease with its fencing token. An ACTIVE foreign lease is
    /// refused; an EXPIRED one is stolen with a token bump (the dead
    /// holder's token is fenced by the high-water mark forever).
    pub async fn lease_acquire(&self, id: &str, ttl_ms: u64) -> Result<Lease, String> {
        let slot = self.get(id).await.ok_or_else(|| format!("no session '{id}'"))?;
        let mut lease = slot.lease.lock().await;
        let now = now_ms();
        if let Some(active) = lease.as_ref() {
            if active.expires_ms > now {
                return Err(format!(
                    "session '{id}' is leased until {} (lease {})",
                    active.expires_ms, active.lease_id
                ));
            }
            // Expired: steal with a token bump — the old holder is fenced.
        }
        let token = slot.fence_high_water.fetch_add(1, Ordering::SeqCst) + 1;
        let new_lease = Lease {
            lease_id: format!("lease-{token}-{now}"),
            fencing_token: token,
            expires_ms: now + ttl_ms,
            heartbeat_ms: now,
        };
        *lease = Some(new_lease.clone());
        Ok(new_lease)
    }

    /// S4: release a lease (only the holder may release).
    pub async fn lease_release(&self, id: &str, lease_id: &str) -> Result<(), String> {
        let slot = self.get(id).await.ok_or_else(|| format!("no session '{id}'"))?;
        let mut lease = slot.lease.lock().await;
        match lease.as_ref() {
            Some(active) if active.lease_id == lease_id => {
                *lease = None;
                Ok(())
            }
            Some(active) => Err(format!(
                "lease '{}' is not the active lease ('{}')",
                lease_id, active.lease_id
            )),
            None => Err("session has no active lease".to_string()),
        }
    }

    /// S4: renew (heartbeat) an active lease; refuses when the lease is
    /// gone or was stolen (a stale holder learns it lost the session).
    pub async fn lease_renew(&self, id: &str, lease_id: &str, ttl_ms: u64) -> Result<Lease, String> {
        let slot = self.get(id).await.ok_or_else(|| format!("no session '{id}'"))?;
        let mut lease = slot.lease.lock().await;
        match lease.as_mut() {
            Some(active) if active.lease_id == lease_id => {
                let now = now_ms();
                active.expires_ms = now + ttl_ms;
                active.heartbeat_ms = now;
                Ok(active.clone())
            }
            _ => Err(format!("lease '{lease_id}' is no longer active")),
        }
    }

    /// S4: the fencing check — a writer's token must be >= the session's
    /// high-water mark. A stale holder (expired + stolen lease) fails this
    /// even if it still believes it owns the session.
    pub async fn fencing_valid(&self, id: &str, token: u64) -> bool {
        match self.get(id).await {
            Some(slot) => {
                let high = slot.fence_high_water.load(Ordering::SeqCst);
                // Valid when the token IS the current high-water (the
                // latest issued lease) — older tokens are fenced.
                token == high
            }
            None => false,
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client() -> Client {
        Client::new()
    }

    #[tokio::test]
    async fn test_create_and_get() {
        let reg = SessionRegistry::new(client());
        let (id, _slot) = reg.create().await;
        assert!(!id.is_empty());
        assert!(reg.get(&id).await.is_some());
        assert!(reg.get("nonexistent").await.is_none());
    }

    #[tokio::test]
    async fn test_sessions_are_isolated() {
        // Two sessions must be independent handles (no shared Session).
        let reg = SessionRegistry::new(client());
        let (id1, slot1) = reg.create().await;
        let (id2, slot2) = reg.create().await;
        assert_ne!(id1, id2);
        assert!(!Arc::ptr_eq(&slot1.session, &slot2.session));
    }

    #[tokio::test]
    async fn test_attach_detach_counts() {
        let reg = SessionRegistry::new(client());
        let (id, slot) = reg.create().await;

        let (_aid, _s) = reg.attach(Some(&id), false).await.unwrap();
        assert_eq!(slot.attachments.load(Ordering::SeqCst), 1);

        // Non-exclusive second attach is allowed (shared, tmux-like).
        let (_aid2, _s2) = reg.attach(Some(&id), false).await.unwrap();
        assert_eq!(slot.attachments.load(Ordering::SeqCst), 2);

        reg.detach(&id).await;
        assert_eq!(slot.attachments.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn test_exclusive_attach_refused_when_busy() {
        let reg = SessionRegistry::new(client());
        let (id, _slot) = reg.create().await;
        let _first = reg.attach(Some(&id), true).await.ok().unwrap();
        // A second EXCLUSIVE attach must be refused (no overlap).
        let second = reg.attach(Some(&id), true).await;
        match second {
            Err(msg) => assert!(msg.contains("already attached")),
            Ok(_) => panic!("exclusive attach should have been refused"),
        }
    }

    #[tokio::test]
    async fn test_attach_none_creates() {
        let reg = SessionRegistry::new(client());
        let (id, _slot) = reg.attach(None, false).await.unwrap();
        assert!(!id.is_empty());
        assert!(reg.get(&id).await.is_some());
    }

    #[tokio::test]
    async fn test_lease_is_exclusive_then_releasable() {
        let reg = SessionRegistry::new(client());
        let (id, _slot) = reg.create().await;
        let l1 = reg.lease_acquire(&id, 60_000).await.unwrap();
        assert_eq!(l1.fencing_token, 1, "first token is 1");
        // A second writer is refused while the lease is active.
        let refused = reg.lease_acquire(&id, 60_000).await;
        assert!(refused.is_err(), "an active lease is exclusive");
        // The holder releases; a second acquire gets a HIGHER token.
        reg.lease_release(&id, &l1.lease_id).await.unwrap();
        let l2 = reg.lease_acquire(&id, 60_000).await.unwrap();
        assert_eq!(l2.fencing_token, 2, "tokens are strictly increasing");
        assert!(reg.fencing_valid(&id, l2.fencing_token).await);
        assert!(
            !reg.fencing_valid(&id, l1.fencing_token).await,
            "the OLD token is fenced once a newer lease exists"
        );
        // Only the holder may release.
        assert!(reg.lease_release(&id, &l1.lease_id).await.is_err());
    }

    #[tokio::test]
    async fn test_expired_lease_is_stolen_and_old_holder_fenced() {
        let reg = SessionRegistry::new(client());
        let (id, _slot) = reg.create().await;
        // TTL 1ms — the lease expires immediately.
        let l1 = reg.lease_acquire(&id, 1).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        // The second writer steals the EXPIRED lease (self-healing) and
        // the dead holder's token is fenced forever.
        let l2 = reg.lease_acquire(&id, 60_000).await.unwrap();
        assert!(l2.fencing_token > l1.fencing_token);
        assert!(
            !reg.fencing_valid(&id, l1.fencing_token).await,
            "a crashed holder's token must be fenced after the steal"
        );
        // The stale holder cannot even renew — it learns it lost the lease.
        assert!(reg.lease_renew(&id, &l1.lease_id, 60_000).await.is_err());
        // The new holder renews fine (heartbeat).
        let renewed = reg.lease_renew(&id, &l2.lease_id, 60_000).await.unwrap();
        assert!(renewed.expires_ms >= l2.expires_ms);
    }
}
