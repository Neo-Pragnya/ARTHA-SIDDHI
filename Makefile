# ARTHA SIDDHI — developer commands. `make help` lists them.
# Every target sets up the toolchain itself (cargo on PATH, no conda interference).

SHELL := /bin/bash
.DEFAULT_GOAL := help
ENV := export PATH="$$HOME/.cargo/bin:$$PATH"; unset CONDA_PREFIX;
PYTHON ?= python3

.PHONY: help check fmt web-check contracts determinism bench e2e docs-site gate codemap run market-stats

help: ## List the targets
	@grep -E '^[a-zA-Z0-9_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}'

fmt: ## Format all Rust code
	@$(ENV) cargo fmt --all

check: ## cargo fmt --check, clippy -D warnings, cargo test --workspace, code map up to date
	@$(ENV) cargo fmt --all --check
	@$(ENV) cargo clippy --workspace --all-targets -- -D warnings
	@$(ENV) cargo test --workspace
	@$(PYTHON) tools/codemap.py --check

web-check: ## Biome, tsc and vitest in web/ (WP-01)
	@if [ -f web/package.json ]; then cd web && npm run check; \
	else echo "make web-check: not available until WP-01 (console foundation) adds web/package.json"; exit 2; fi

contracts: ## Regenerate web/openapi.json and the TS schema; fail on drift (WP-31)
	@echo "make contracts: not available until WP-31 (artha-api, artha openapi --check)"; exit 2

determinism: ## Double-run, speed-independence and shifted-future tests (WP-30/WP-31)
	@echo "make determinism: not available until WP-30 (artha-engine) and WP-31 (run driver)"; exit 2

bench: ## criterion benchmarks against the stored baselines (WP-31)
	@echo "make bench: not available until WP-31 wires the benchmark baselines"; exit 2

e2e: ## Build the console, start the binary at a fixed seed, run Playwright (WP-31/WP-40)
	@echo "make e2e: not available until WP-31 (artha serve) and WP-40 (console on the real API)"; exit 2

docs-site: ## Build website/ (astro check + build) and check its links and anchors (WP-41)
	@cd website && { [ -d node_modules ] || npm ci; } && SITE_BASE=$(DOCS_BASE) npm run build && $(PYTHON) scripts/check_site.py dist --base $(DOCS_BASE)

market-stats: ## Statistical targets of docs/05 §11 over seeds 1–10 (release build, WP-11)
	@$(ENV) cargo test --release -p artha-market --test stats -- --ignored --nocapture

codemap: ## Regenerate CODEMAP.md from the public items of every crate
	@$(PYTHON) tools/codemap.py

run: ## Build the console and start the server on 127.0.0.1:8787 (WP-31)
	@echo "make run: not available until WP-31 (artha serve)"; exit 2

gate: ## Every check that exists today (all of the above except bench); unavailable ones are listed
	@set -u; failed=0; skipped=""; \
	for t in check web-check contracts determinism e2e docs-site; do \
	  out=$$($(MAKE) --no-print-directory $$t 2>&1); rc=$$?; \
	  if [ $$rc -eq 2 ] && grep -q "not available until" <<<"$$out"; then skipped="$$skipped $$t"; \
	  elif [ $$rc -ne 0 ]; then echo "$$out" | tail -40; echo "gate: $$t FAILED"; failed=1; \
	  else echo "gate: $$t ok"; fi; \
	done; \
	[ -n "$$skipped" ] && echo "gate: not yet available:$$skipped"; \
	exit $$failed

# Documentation site (WP-41). docs-site is defined above, next to the other checks.
DOCS_BASE ?= /ARTHA-SIDDHI/
.PHONY: docs-serve
docs-serve: ## Serve the documentation site with live reload on http://127.0.0.1:4321/ (WP-41)
	@cd website && { [ -d node_modules ] || npm ci; } && npx astro dev --host 127.0.0.1 --port 4321
