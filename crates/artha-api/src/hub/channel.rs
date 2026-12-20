//! WebSocket channel names of docs/04 §9 and the frames sent on them.

use artha_core::time::Timeframe;
use serde::Serialize;

/// A channel a client may subscribe to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Channel {
    /// Clock state, throttled to 10 per second.
    Clock,
    /// Portfolio snapshot, throttled to 4 per second, always at a fill.
    Portfolio,
    /// Compact quote rows, throttled to 4 per second.
    Quotes,
    /// Screener snapshot on each scan.
    Screener,
    /// Market regime on each update.
    Regime,
    /// Plan ids whose state changed.
    Plans,
    /// Order ids whose state changed (fills included).
    Orders,
    /// New risk decision ids.
    Decisions,
    /// Closed trade ids.
    Trades,
    /// Kill switch, data faults, run status.
    Alerts,
    /// Completed bars of one symbol in one timeframe.
    Bars(Timeframe, String),
    /// Features and latest inference of one symbol, throttled to 2 per second.
    Symbol(String),
}

impl Channel {
    /// Parses a channel name such as `"bars.1m:ZABC"`; `None` when unknown or malformed.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "clock" => Self::Clock,
            "portfolio" => Self::Portfolio,
            "quotes" => Self::Quotes,
            "screener" => Self::Screener,
            "regime" => Self::Regime,
            "plans" => Self::Plans,
            "orders" => Self::Orders,
            "decisions" => Self::Decisions,
            "trades" => Self::Trades,
            "alerts" => Self::Alerts,
            _ => {
                if let Some(t) = name.strip_prefix("symbol:") {
                    return valid_ticker(t).then(|| Self::Symbol(t.to_owned()));
                }
                let rest = name.strip_prefix("bars.")?;
                let (tf, t) = rest.split_once(':')?;
                let tf = Timeframe::ALL.into_iter().find(|x| x.as_str() == tf)?;
                return valid_ticker(t).then(|| Self::Bars(tf, t.to_owned()));
            }
        })
    }

    /// The channel's name on the wire.
    pub fn name(&self) -> String {
        match self {
            Self::Clock => "clock".into(),
            Self::Portfolio => "portfolio".into(),
            Self::Quotes => "quotes".into(),
            Self::Screener => "screener".into(),
            Self::Regime => "regime".into(),
            Self::Plans => "plans".into(),
            Self::Orders => "orders".into(),
            Self::Decisions => "decisions".into(),
            Self::Trades => "trades".into(),
            Self::Alerts => "alerts".into(),
            Self::Bars(tf, t) => format!("bars.{}:{t}", tf.as_str()),
            Self::Symbol(t) => format!("symbol:{t}"),
        }
    }

    /// The ticker of a per-symbol channel.
    pub fn ticker(&self) -> Option<&str> {
        match self {
            Self::Bars(_, t) | Self::Symbol(t) => Some(t),
            _ => None,
        }
    }

    /// True for channels that carry identifiers only.
    pub fn is_ids(&self) -> bool {
        matches!(self, Self::Plans | Self::Orders | Self::Decisions | Self::Trades)
    }
}

/// Upper-case ASCII letters and digits, 1–12 characters.
fn valid_ticker(t: &str) -> bool {
    !t.is_empty() && t.len() <= 12 && t.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// A frame on a channel: `{ "ch", "type", "seq", "data" }`.
#[derive(Debug, Serialize)]
pub struct Frame<'a, T: Serialize> {
    /// Channel name.
    pub ch: &'a str,
    /// Frame type: `state`, `snapshot`, `delta`, `bar`, `changed`, `alert`.
    #[serde(rename = "type")]
    pub kind: &'a str,
    /// Per-channel sequence number.
    pub seq: u64,
    /// Payload.
    pub data: &'a T,
}

/// A frame outside any channel: `error`, `heartbeat`, `pong`.
#[derive(Debug, Serialize)]
pub struct Notice<'a> {
    /// Frame type.
    #[serde(rename = "type")]
    pub kind: &'a str,
    /// Payload, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

/// Serialises a notice frame.
pub fn notice(kind: &str, data: Option<serde_json::Value>) -> String {
    serde_json::to_string(&Notice { kind, data }).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_names_channels() {
        for name in [
            "clock",
            "plans",
            "bars.1m:ZABC",
            "bars.15m:ZMKT",
            "symbol:ZABC",
            "alerts",
        ] {
            assert_eq!(Channel::parse(name).map(|c| c.name()).as_deref(), Some(name));
        }
        assert!(Channel::parse("bars.2m:ZABC").is_none());
        assert!(Channel::parse("symbol:zabc").is_none());
        assert!(Channel::parse("nope").is_none());
        assert!(Channel::parse("orders").unwrap().is_ids());
        assert!(!Channel::parse("clock").unwrap().is_ids());
    }
}
