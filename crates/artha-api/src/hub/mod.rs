//! The broadcast hub (docs/04 §9, docs/02 §6): per-channel sequence numbers, throttles, the latest
//! state of each data channel, snapshot-on-subscribe, and dropping clients that cannot keep up.
//!
//! The run driver sends each step's output events and completed bars; the hub reads the published
//! snapshot for the throttled channels. Every client has a bounded queue of serialised frames; a
//! full queue disconnects the client (it reconnects and resubscribes).

pub mod channel;
mod send;

use crate::driver::ActiveRun;
use arc_swap::ArcSwapOption;
use artha_core::events::OutputEvent;
use artha_core::ids::SymbolId;
use artha_core::market::Bar;
use artha_core::run::RunStatus;
use artha_core::time::{Timeframe, Ts};
use channel::{Channel, notice};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// A serialised frame shared by every client it is sent to.
pub type FrameText = Arc<str>;

/// Sender of hub messages (unbounded: the driver never waits for the hub).
pub type HubSender = mpsc::UnboundedSender<HubMsg>;

/// A message to the hub.
#[derive(Debug)]
pub enum HubMsg {
    /// One driver step: its output events and the bars it completed.
    Step {
        /// Output events, in order.
        events: Arc<Vec<OutputEvent>>,
        /// Completed bars.
        bars: Vec<(SymbolId, Timeframe, Bar)>,
    },
    /// The active run's status changed.
    Status {
        /// New status.
        status: RunStatus,
        /// Virtual time.
        at: Option<Ts>,
    },
    /// A new active run: data channels receive fresh state.
    Reset,
    /// A client connected.
    Connect {
        /// Client id.
        id: u64,
        /// Its frame queue.
        tx: mpsc::Sender<FrameText>,
    },
    /// A client subscribes.
    Subscribe {
        /// Client id.
        id: u64,
        /// Channel names.
        channels: Vec<String>,
    },
    /// A client unsubscribes.
    Unsubscribe {
        /// Client id.
        id: u64,
        /// Channel names.
        channels: Vec<String>,
    },
    /// A client sends a frame outside any channel (pong).
    Direct {
        /// Client id.
        id: u64,
        /// Frame.
        frame: FrameText,
    },
    /// A client disconnected.
    Disconnect {
        /// Client id.
        id: u64,
    },
    /// Test hook: advance a channel's sequence number without sending, to force a gap.
    ForceGap {
        /// Channel name.
        channel: String,
    },
}

/// Client counters, for `/metrics`.
#[derive(Debug, Default)]
pub struct HubCounters {
    /// Connected clients.
    pub clients: AtomicU64,
    /// Clients dropped for a full queue.
    pub dropped: AtomicU64,
    /// Frames sent (to all clients).
    pub frames: AtomicU64,
}

/// Throttle intervals of docs/04 §9.
pub(crate) const CLOCK_EVERY: Duration = Duration::from_millis(100);
pub(crate) const PORTFOLIO_EVERY: Duration = Duration::from_millis(250);
pub(crate) const QUOTES_EVERY: Duration = Duration::from_millis(250);
pub(crate) const SYMBOL_EVERY: Duration = Duration::from_millis(500);
/// How often throttled channels are looked at.
const TICK: Duration = Duration::from_millis(25);

struct Client {
    tx: mpsc::Sender<FrameText>,
    subs: BTreeSet<String>,
}

/// The hub task's state.
pub(crate) struct Hub {
    active: Arc<ArcSwapOption<ActiveRun>>,
    counters: Arc<HubCounters>,
    clients: BTreeMap<u64, Client>,
    seq: BTreeMap<String, u64>,
    last_sent: BTreeMap<String, Instant>,
    sent_mark: BTreeMap<String, (u64, i64)>,
    quotes_last: Vec<Option<(u64, i64)>>,
    portfolio_last: Option<artha_core::ledger::PortfolioSnapshot>,
    screener_latest: Option<Arc<crate::dto::ScreenerSnapshot>>,
    regime_latest: Option<artha_core::inference::MarketRegime>,
    status: Option<(RunStatus, Option<Ts>)>,
}

/// Starts the hub task; returns its sender.
pub fn spawn(active: Arc<ArcSwapOption<ActiveRun>>, counters: Arc<HubCounters>) -> HubSender {
    let (tx, mut rx) = mpsc::unbounded_channel::<HubMsg>();
    let mut hub = Hub {
        active,
        counters,
        clients: BTreeMap::new(),
        seq: BTreeMap::new(),
        last_sent: BTreeMap::new(),
        sent_mark: BTreeMap::new(),
        quotes_last: Vec::new(),
        portfolio_last: None,
        screener_latest: None,
        regime_latest: None,
        status: None,
    };
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                msg = rx.recv() => match msg {
                    Some(m) => hub.handle(m),
                    None => break,
                },
                _ = tick.tick() => hub.flush_throttled(),
            }
        }
    });
    tx
}

impl Hub {
    fn handle(&mut self, msg: HubMsg) {
        match msg {
            HubMsg::Step { events, bars } => self.on_step(&events, &bars),
            HubMsg::Status { status, at } => self.on_status(status, at),
            HubMsg::Reset => self.on_reset(),
            HubMsg::Connect { id, tx } => {
                self.clients.insert(
                    id,
                    Client {
                        tx,
                        subs: BTreeSet::new(),
                    },
                );
                self.counters
                    .clients
                    .store(self.clients.len() as u64, Ordering::Relaxed);
            }
            HubMsg::Subscribe { id, channels } => self.subscribe(id, &channels),
            HubMsg::Unsubscribe { id, channels } => {
                if let Some(c) = self.clients.get_mut(&id) {
                    for ch in channels {
                        c.subs.remove(&ch);
                    }
                }
            }
            HubMsg::Direct { id, frame } => self.send_to(id, frame),
            HubMsg::Disconnect { id } => {
                self.clients.remove(&id);
                self.counters
                    .clients
                    .store(self.clients.len() as u64, Ordering::Relaxed);
            }
            HubMsg::ForceGap { channel } => {
                *self.seq.entry(channel).or_insert(0) += 1;
            }
        }
    }

    fn subscribe(&mut self, id: u64, names: &[String]) {
        let snap = self.active.load_full();
        for name in names {
            let parsed = Channel::parse(name);
            let known = match (&parsed, &snap) {
                (None, _) => false,
                (Some(ch), Some(run)) => ch.ticker().is_none_or(|t| run.universe.by_ticker(t).is_some()),
                (Some(_), None) => true,
            };
            if !known {
                let frame = notice(
                    "error",
                    Some(serde_json::json!({ "code": "unknown_channel", "channel": name })),
                );
                self.send_to(id, frame.into());
                continue;
            }
            if let Some(c) = self.clients.get_mut(&id) {
                c.subs.insert(name.clone());
            }
            if let Some(ch) = parsed {
                self.snapshot_to(id, &ch);
            }
        }
    }

    /// True when some client is subscribed to `ch`.
    fn wanted(&self, ch: &str) -> bool {
        self.clients.values().any(|c| c.subs.contains(ch))
    }

    /// Sends a frame to every subscriber of `ch` under the next sequence number.
    fn broadcast<T: serde::Serialize>(&mut self, ch: &str, kind: &str, data: &T) {
        if !self.wanted(ch) {
            return;
        }
        let seq = {
            let s = self.seq.entry(ch.to_owned()).or_insert(0);
            *s += 1;
            *s
        };
        let text: FrameText = match serde_json::to_string(&channel::Frame { ch, kind, seq, data }) {
            Ok(t) => t.into(),
            Err(e) => {
                tracing::error!("frame on {ch} not serialisable: {e}");
                return;
            }
        };
        let mut dead = Vec::new();
        for (id, c) in &self.clients {
            if c.subs.contains(ch) {
                match c.tx.try_send(Arc::clone(&text)) {
                    Ok(()) => {
                        self.counters.frames.fetch_add(1, Ordering::Relaxed);
                    }
                    Err(_) => dead.push(*id),
                }
            }
        }
        self.last_sent.insert(ch.to_owned(), Instant::now());
        self.drop_clients(&dead);
    }

    /// Sends a frame on `ch` to one client under the channel's current sequence number.
    fn send_channel_to<T: serde::Serialize>(&mut self, id: u64, ch: &str, kind: &str, data: &T) {
        let seq = self.seq.get(ch).copied().unwrap_or(0);
        if let Ok(t) = serde_json::to_string(&channel::Frame { ch, kind, seq, data }) {
            self.send_to(id, t.into());
        }
    }

    fn send_to(&mut self, id: u64, frame: FrameText) {
        let full = match self.clients.get(&id) {
            Some(c) => c.tx.try_send(frame).is_err(),
            None => false,
        };
        if full {
            self.drop_clients(&[id]);
        }
    }

    fn drop_clients(&mut self, ids: &[u64]) {
        for id in ids {
            if self.clients.remove(id).is_some() {
                self.counters.dropped.fetch_add(1, Ordering::Relaxed);
                tracing::info!(client = id, "WebSocket client dropped: it did not keep up");
            }
        }
        self.counters
            .clients
            .store(self.clients.len() as u64, Ordering::Relaxed);
    }

    fn on_reset(&mut self) {
        self.sent_mark.clear();
        self.quotes_last.clear();
        self.portfolio_last = None;
        self.screener_latest = None;
        self.regime_latest = None;
        self.status = None;
        let subs: Vec<(u64, Vec<String>)> = self
            .clients
            .iter()
            .map(|(id, c)| (*id, c.subs.iter().cloned().collect()))
            .collect();
        for (id, names) in subs {
            for name in names {
                if let Some(ch) = Channel::parse(&name) {
                    self.snapshot_to(id, &ch);
                }
            }
        }
    }
}
