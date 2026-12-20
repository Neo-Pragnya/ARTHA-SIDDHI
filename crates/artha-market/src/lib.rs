//! `artha-market` — the market provider trait and the synthetic market of Phase 1 (docs/05).
//!
//! [`SyntheticMarket`] generates a US-equity-like market from a seed: minute bars, quotes, halts and
//! catalyst items for a universe of symbols, driven by hidden states at three time scales (market
//! regime, multi-day episode, intraday day type). The hidden states come back as truth labels beside
//! the events, never inside them. Kind: pure — no I/O, no wall clock, every draw from an addressed
//! random stream.
#![cfg_attr(test, allow(clippy::float_cmp, clippy::unwrap_used, clippy::expect_used))]
// The model code follows the notation of docs/05 (p, m, f, d, r, …) on purpose.
#![allow(clippy::many_single_char_names)]

pub mod day;
pub mod factors;
pub mod faults;
pub mod market;
pub mod path;
pub mod profile;
pub mod provider;
pub mod regime;
pub mod render;
pub mod rng;
pub mod scripted;
pub mod scripts;
pub mod seasonal;
pub mod skeleton;
pub mod tables;
pub mod universe;

pub use market::SyntheticMarket;
pub use provider::{MarketProvider, SessionData, WarmupData, WarmupSink};
