//! The pipeline stages of docs/02 §4, one module each, as `impl Kernel` blocks.
//!
//! | # | Stage | Module |
//! |---|---|---|
//! | — | Session open and close, halts, bucket changes, input cleaning | [`session`] |
//! | 1 | Broker simulation (and shadow resolution) | [`broker`] |
//! | 2 | Ledger and positions | [`ledger`] |
//! | 3 | Position management | [`manage`] |
//! | 4 | Features | [`features`] |
//! | 5 | Screener | [`screen`] |
//! | 6 | Inference | [`infer`] |
//! | 7 | Strategies (and shadow plans) | [`propose`], [`shadow`] |
//! | 8 | Allocation and sizing | [`allocate`] |
//! | 9 | Risk gate | [`gate`] |
//! | 10 | Order manager | [`orders`] |
//! | 11 | Evaluation | [`evaluate`] |

pub(crate) mod allocate;
pub(crate) mod broker;
pub(crate) mod evaluate;
pub(crate) mod features;
pub(crate) mod gate;
pub(crate) mod infer;
pub(crate) mod ledger;
pub(crate) mod manage;
pub(crate) mod orders;
pub(crate) mod propose;
pub(crate) mod screen;
pub(crate) mod session;
pub(crate) mod shadow;
