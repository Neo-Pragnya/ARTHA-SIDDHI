-- Schema version 1: the tables of docs/03 §10.
-- Deviation (documented in docs/03 §10): portfolio has an `at_close` flag so that
-- `/portfolio/history?every=session` can select the session-close rows.

CREATE TABLE schema_version (version INTEGER NOT NULL);

CREATE TABLE runs (
  run_id TEXT PRIMARY KEY, mode TEXT NOT NULL, status TEXT NOT NULL, seed INTEGER NOT NULL,
  label TEXT, config_hash TEXT NOT NULL, config_json TEXT NOT NULL,
  created_wall TEXT NOT NULL, clock_ms INTEGER, sessions_done INTEGER NOT NULL DEFAULT 0, last_seq INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE plans      (run_id TEXT, plan_id INTEGER, symbol_id INTEGER, created_ms INTEGER, strategy TEXT, bucket TEXT, status TEXT, json TEXT, PRIMARY KEY (run_id, plan_id));
CREATE TABLE abstentions(run_id TEXT, seq INTEGER, symbol_id INTEGER, ts_ms INTEGER, strategy TEXT, code TEXT, json TEXT, PRIMARY KEY (run_id, seq));
CREATE TABLE allocations(run_id TEXT, plan_id INTEGER, ts_ms INTEGER, json TEXT, PRIMARY KEY (run_id, plan_id, ts_ms));
CREATE TABLE decisions  (run_id TEXT, decision_id INTEGER, plan_id INTEGER, ts_ms INTEGER, approved INTEGER, json TEXT, PRIMARY KEY (run_id, decision_id));
CREATE TABLE orders     (run_id TEXT, order_id INTEGER, plan_id INTEGER, symbol_id INTEGER, status TEXT, created_ms INTEGER, updated_ms INTEGER, json TEXT, PRIMARY KEY (run_id, order_id));
CREATE TABLE fills      (run_id TEXT, fill_id INTEGER, order_id INTEGER, symbol_id INTEGER, ts_ms INTEGER, json TEXT, PRIMARY KEY (run_id, fill_id));
CREATE TABLE ledger     (run_id TEXT, seq INTEGER, ts_ms INTEGER, kind TEXT, json TEXT, PRIMARY KEY (run_id, seq));
CREATE TABLE positions  (run_id TEXT, symbol_id INTEGER, json TEXT, PRIMARY KEY (run_id, symbol_id));
CREATE TABLE trades     (run_id TEXT, trade_id INTEGER, symbol_id INTEGER, strategy TEXT, bucket TEXT, exit_ms INTEGER, net_micro INTEGER, r REAL, json TEXT, PRIMARY KEY (run_id, trade_id));
CREATE TABLE portfolio  (run_id TEXT, ts_ms INTEGER, equity_micro INTEGER, at_close INTEGER NOT NULL DEFAULT 0, json TEXT, PRIMARY KEY (run_id, ts_ms));
CREATE TABLE screener   (run_id TEXT, ts_ms INTEGER, json TEXT, PRIMARY KEY (run_id, ts_ms));
CREATE TABLE inference  (run_id TEXT, symbol_id INTEGER, ts_ms INTEGER, json TEXT, PRIMARY KEY (run_id, symbol_id, ts_ms));
CREATE TABLE regimes    (run_id TEXT, ts_ms INTEGER, json TEXT, PRIMARY KEY (run_id, ts_ms));
CREATE TABLE faults     (run_id TEXT, seq INTEGER, ts_ms INTEGER, json TEXT, PRIMARY KEY (run_id, seq));
CREATE TABLE resolutions(run_id TEXT, plan_id INTEGER, json TEXT, PRIMARY KEY (run_id, plan_id));
CREATE TABLE truth      (run_id TEXT, day TEXT, json TEXT, PRIMARY KEY (run_id, day));
CREATE TABLE summaries  (run_id TEXT, day TEXT, json TEXT, PRIMARY KEY (run_id, day));
CREATE TABLE reports    (report_id TEXT PRIMARY KEY, kind TEXT, created_wall TEXT, config_hash TEXT, json TEXT);

CREATE INDEX plans_run_status ON plans(run_id, status);
CREATE INDEX orders_run_status ON orders(run_id, status);
CREATE INDEX trades_run_exit ON trades(run_id, exit_ms);
-- Additional indexes for the joins of the plan trail and the list filters of docs/04.
CREATE INDEX runs_created ON runs(created_wall, run_id);
CREATE INDEX abstentions_run_strategy ON abstentions(run_id, strategy);
CREATE INDEX decisions_run_plan ON decisions(run_id, plan_id);
CREATE INDEX orders_run_plan ON orders(run_id, plan_id);
CREATE INDEX fills_run_order ON fills(run_id, order_id);
CREATE INDEX reports_created ON reports(created_wall, report_id);
