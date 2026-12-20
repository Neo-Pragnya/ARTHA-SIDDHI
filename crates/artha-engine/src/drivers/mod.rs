//! Run drivers (docs/02 §5): they own the market provider, keep its truth aside and hand the
//! kernel one input event at a time. No async: the shell paces the paper driver.

pub mod backtest;
pub mod paper;
