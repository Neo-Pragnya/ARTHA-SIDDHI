# ARTHA SIDDHI — developer commands. `make help` lists them.
# Every target sets up the toolchain itself (cargo on PATH, no conda interference).

SHELL := /bin/bash
.DEFAULT_GOAL := help
ENV := export PATH="$$HOME/.cargo/bin:$$PATH"; unset CONDA_PREFIX;
PYTHON ?= python3

.PHONY: help check fmt web-check contracts determinism bench e2e docs-site gate codemap run market-stats null-market cases case-docs case-docs-check flows flows-check publish

help: ## List the targets
	@grep -E '^[a-zA-Z0-9_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}'

fmt: ## Format all Rust code
	@$(ENV) cargo fmt --all

check: ## cargo fmt --check, clippy -D warnings, cargo test --workspace, code map up to date
	@$(ENV) cargo fmt --all --check
	@$(ENV) cargo clippy --workspace --all-targets -- -D warnings
	@$(ENV) cargo test --workspace
	@$(PYTHON) tools/codemap.py --check

web-check: ## Biome, tsc and vitest in web/ (installs web/node_modules on first use)
	@if [ -f web/package.json ]; then cd web && { [ -d node_modules ] || npm ci; } && npm run check; \
	else echo "make web-check: not available until WP-01 (console foundation) adds web/package.json"; exit 2; fi

contracts: ## Regenerate web/openapi.json and the TS schema; fail on drift (WP-31)
	@$(ENV) if ! cargo run -q -p artha -- openapi --check; then \
	  cargo run -q -p artha -- openapi --out web/openapi.json; \
	  echo "make contracts: web/openapi.json was out of date and has been regenerated; review and commit it"; exit 1; fi
	@if [ -f web/package.json ] && grep -q '"contracts"' web/package.json; then cd web && { [ -d node_modules ] || npm ci; } && npm run contracts; \
	else echo "make contracts: TS schema skipped (web/package.json has no contracts script yet)"; fi

determinism: ## Double-run, speed-independence and shifted-future tests (WP-30/WP-31)
	@$(ENV) cargo test --release -p artha-engine --test determinism
	@$(ENV) cargo test --release -p artha-api --test determinism

BENCH_ARGS ?= --save-baseline local
bench: ## criterion benchmarks; BENCH_ARGS="--baseline local" compares with a saved baseline (WP-31)
	@$(ENV) cargo bench -p artha-engine -p artha-store -p artha-market -p siddhi-features -p siddhi-models \
	  --bench kernel --bench write_batch --bench session --bench minute_close --bench outcome -- $(BENCH_ARGS)

E2E_PORT ?= 8797
E2E_SEED ?= 7
e2e: ## Build the console, start the binary at a fixed seed, run Playwright (WP-31/WP-40)
	@if [ ! -f web/package.json ] || [ ! -f web/playwright.config.ts ]; then \
	  echo "make e2e: not available until WP-40 (console on the real API) adds web/ with Playwright"; exit 2; fi
	@set -e; $(ENV) (cd web && npm ci && npm run build); \
	cargo build --release -p artha; \
	tgt="$${CARGO_TARGET_DIR:-target}"; \
	"$$tgt/release/artha" --data-dir "$$tgt/e2e-data" serve --bind 127.0.0.1:$(E2E_PORT) & pid=$$!; \
	trap 'kill $$pid 2>/dev/null' EXIT; \
	for i in $$(seq 1 50); do curl -sf http://127.0.0.1:$(E2E_PORT)/api/v1/health >/dev/null && break; sleep 0.1; done; \
	cd web && ARTHA_BASE_URL=http://127.0.0.1:$(E2E_PORT) ARTHA_E2E_SEED=$(E2E_SEED) npx playwright test

docs-site: ## Check the flow SVGs are fresh, build website/ (astro check + build) and check its links and anchors (WP-41, WP-48)
	@$(PYTHON) tools/flows/build.py --check && cd website && { [ -d node_modules ] || npm ci; } && SITE_BASE=$(DOCS_BASE) npm run build && $(PYTHON) scripts/check_site.py dist --base $(DOCS_BASE)

flows: ## Regenerate the animated SVG flows and terminal walkthroughs in docs/assets/flows/ from their sources (WP-48)
	@$(PYTHON) tools/flows/build.py

flows-check: ## Fail if a committed flow or walkthrough SVG differs from its source (WP-48)
	@$(PYTHON) tools/flows/build.py --check

market-stats: ## Statistical targets of docs/05 §11 over seeds 1–10, and the null market's (release build, WP-11, WP-44)
	@$(ENV) cargo test --release -p artha-market --test stats -- --ignored --nocapture
	@$(ENV) cargo test --release -p artha-market --test null_market -- --ignored --nocapture

null-market: ## The null-market checks of docs/13 §5 rule 9 (A13): check 1 on seeds 1-80 (power floor, C1-C3 at 3 seed-clustered SE), check 2 and the three-market table on seeds 1-10; seeds in parallel; slow, about 160 s (WP-44 amendment)
	@$(ENV) cargo test --release -p artha-engine --test null_market -- --ignored --nocapture --test-threads 1

cases: ## The case library (docs/11 §10, A14): every case passes its expectations and stored output hash, the catalogue is complete, the example pages are current (WP-46)
	@$(ENV) cargo run --release -q -p artha -- case check
	@$(MAKE) --no-print-directory case-docs-check

case-docs: ## Regenerate the example pages from real case runs: docs/examples/*.md (generated blocks only) and docs/assets/cases/*.svg (WP-46b)
	@$(ENV) cargo run --release -q -p artha -- case doc

case-docs-check: ## Fail when a committed example page or chart differs from what `artha case doc` would write now, or is an orphan (WP-46b)
	@$(ENV) cargo run --release -q -p artha -- case doc --check

codemap: ## Regenerate CODEMAP.md from the public items of every crate
	@$(PYTHON) tools/codemap.py

run: ## Build the console and start the server on 127.0.0.1:8787 (WP-31)
	@if [ -f web/package.json ]; then cd web && npm ci && npm run build; \
	else echo "make run: no web/ yet; the server answers / with a console-not-built page"; fi
	@$(ENV) cargo run --release -p artha -- serve

gate: ## Every check that exists today (all of the above except bench); unavailable ones are listed; GATE_LOG_DIR=dir keeps each target's output
	@set -u; failed=0; skipped=""; \
	for t in check cases web-check contracts determinism e2e docs-site; do \
	  t0=$$SECONDS; out=$$($(MAKE) --no-print-directory $$t 2>&1); rc=$$?; dt=$$((SECONDS - t0)); \
	  if [ -n "$${GATE_LOG_DIR:-}" ]; then mkdir -p "$$GATE_LOG_DIR" && printf '%s\n' "$$out" > "$$GATE_LOG_DIR/$$t.txt"; fi; \
	  if [ $$rc -eq 2 ] && grep -q "not available until" <<<"$$out"; then skipped="$$skipped $$t"; \
	  elif [ $$rc -ne 0 ]; then echo "$$out" | tail -40; echo "gate: $$t FAILED ($${dt} s)"; failed=1; \
	  else echo "gate: $$t ok ($${dt} s)"; fi; \
	done; \
	[ -n "$$skipped" ] && echo "gate: not yet available:$$skipped"; \
	exit $$failed

# Documentation site (WP-41). docs-site is defined above, next to the other checks.
DOCS_BASE ?= /ARTHA-SIDDHI/
.PHONY: docs-serve
publish: ## Push phase-1 and main to GitHub, then start the docs-site deployment by hand (push events do not start it here)
	@test -z "$$(git status --porcelain)" || { echo "publish: commit your changes first"; exit 2; }
	git branch -f main phase-1 2>/dev/null || true
	git push origin phase-1 main
	gh workflow run docs-site.yml --ref main
	@echo "publish: deployment started; follow it with: gh run watch \$$(gh run list -w docs-site -L 1 --json databaseId -q '.[0].databaseId')"

docs-serve: ## Serve the documentation site with live reload on http://127.0.0.1:4321/ (WP-41)
	@cd website && { [ -d node_modules ] || npm ci; } && npx astro dev --host 127.0.0.1 --port 4321
