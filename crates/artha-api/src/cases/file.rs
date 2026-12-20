//! The case file `cases/<group>/<id>.toml` (docs/plan/wp-46-case-library.md §1) and its loader.

use crate::error::{ApiError, ApiResult};
use artha_core::config::MarketPreset;
use artha_core::events::Command;
use artha_core::money::Money;
use artha_core::run::Preset;
use artha_core::time::TradingDay;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How a case is executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// A scripted run of the kernel (`[run]`, optionally `[control]`).
    Run,
    /// A registered function that works the rule through on constructed inputs (`unit = "…"`);
    /// only where configuration and scripts cannot bring the kernel to the condition.
    Unit,
}

/// A command applied during a case run at a fixed time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ScheduledCommand {
    /// Reported session (0 = the first).
    pub day_offset: u32,
    /// Minute from the regular open (0 = 09:30; negative = pre-market, -150 = 07:00): the command
    /// applies after the bar that closes at this minute.
    pub minute: i32,
    /// The command, as `POST /runs/{id}/…` would queue it.
    pub command: Command,
}

/// The `[run]` block: the body of `POST /runs` without `mode`, plus scheduled commands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RunSpec {
    /// Master seed.
    pub seed: u64,
    /// Reported sessions.
    pub sessions: u32,
    /// Burn-in sessions (cases default to 0, not the run default of 20: a case states what it learns from).
    #[serde(default)]
    pub burn_in_sessions: u32,
    /// Preset (`exercise`).
    #[serde(default)]
    pub preset: Option<Preset>,
    /// Market preset (`standard`, `hard`, `null`).
    #[serde(default)]
    pub market_preset: Option<MarketPreset>,
    /// First reported trading day (default 2025-01-02).
    #[serde(default)]
    pub start_day: Option<TradingDay>,
    /// Opening deposit, dollars.
    #[serde(default)]
    pub starting_cash: Option<Money>,
    /// Market overrides (partial `MarketConfig`, scripts included).
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub market: Option<serde_json::Value>,
    /// Policy overrides.
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub policy: Option<serde_json::Value>,
    /// Strategies overrides.
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub strategies: Option<serde_json::Value>,
    /// Inference overrides.
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub siddhi: Option<serde_json::Value>,
    /// Screener overrides.
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub screener: Option<serde_json::Value>,
    /// Overrides by dotted key, applied after the presets and the section overrides, as
    /// `artha backtest --set` (`{ "policy.max_open_positions" = 1, "strategies.orb_long.enabled" = false }`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schema(value_type = Object)]
    pub set: BTreeMap<String, serde_json::Value>,
    /// Enable only these playbooks (as `artha backtest --strategies`); `[]` disables every playbook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enable_only: Option<Vec<String>>,
    /// Commands applied at fixed times.
    #[serde(default)]
    pub commands: Vec<ScheduledCommand>,
}

/// One expectation: a `kind` of row, keys that a row must match, how many rows must match, and
/// the rule it states.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Expect {
    /// Row kind (`plan`, `fill`, `decision`, …; docs/11 §10).
    pub kind: String,
    /// `main` (default) or `control`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// The rule of the specification this expectation states.
    pub note: String,
    /// How many rows must match every key (default: at least one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<serde_json::Value>,
    /// Field matchers: a value (exact; numbers within half a micro-unit), `{min, max}`,
    /// `{one_of = […]}`, `{contains = x}`, `{not = x}`, `{absent = true}`.
    #[serde(flatten)]
    #[schema(value_type = Object)]
    pub fields: BTreeMap<String, serde_json::Value>,
}

/// Prose of a case.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Explain {
    /// The setup in words (what the scripts and commands do).
    #[serde(default)]
    pub setup: String,
    /// Why the result is what it is, with the rule's formula.
    #[serde(default)]
    pub text: String,
}

/// A case file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CaseFile {
    /// `<group>.<name>`; the group is the folder.
    pub id: String,
    /// One line.
    pub title: String,
    /// The rule shown: a docs path with an anchor.
    pub shows: String,
    /// `run` or `unit`.
    pub level: Level,
    /// Catalogue members this case demonstrates (`risk_code:daily_loss_limit`, …; see `catalogue`).
    #[serde(default)]
    pub covers: Vec<String>,
    /// Why a unit case cannot be a run (required for `level = "unit"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_unit: Option<String>,
    /// Registered unit function (`level = "unit"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The scripted run (`level = "run"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<RunSpec>,
    /// A second run: `[run]` with this table merged over it (the same plan approved, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Object>)]
    pub control: Option<serde_json::Value>,
    /// Expectations; all must hold.
    #[serde(default)]
    pub expect: Vec<Expect>,
    /// Prose.
    #[serde(default)]
    pub explain: Explain,
}

impl CaseFile {
    /// The group: the part of the id before the first dot.
    pub fn group(&self) -> &str {
        self.id.split_once('.').map_or(self.id.as_str(), |(g, _)| g)
    }

    /// Parses a case file's text and checks its shape.
    pub fn parse(text: &str) -> ApiResult<Self> {
        let value: toml::Value =
            toml::from_str(text).map_err(|e| ApiError::unprocessable(format!("case file: {e}")))?;
        let json = serde_json::to_value(value).map_err(|e| ApiError::internal(e.to_string()))?;
        let case: Self =
            serde_json::from_value(json).map_err(|e| ApiError::unprocessable(format!("case file: {e}")))?;
        case.validate()?;
        Ok(case)
    }

    /// Shape rules: a `run` case has `[run]`, a `unit` case names its function and says why.
    pub fn validate(&self) -> ApiResult<()> {
        let bad = |m: String| Err(ApiError::unprocessable(format!("case {}: {m}", self.id)));
        if !self.id.contains('.') {
            return bad("the id must be <group>.<name>".into());
        }
        match self.level {
            Level::Run if self.run.is_none() => return bad("a run case needs [run]".into()),
            Level::Unit if self.unit.is_none() || self.why_unit.is_none() => {
                return bad("a unit case needs unit and why_unit".into());
            }
            _ => {}
        }
        if self.expect.is_empty() {
            return bad("a case needs at least one [[expect]]".into());
        }
        for e in &self.expect {
            if e.note.trim().is_empty() {
                return bad(format!("an expectation of kind {} has no note", e.kind));
            }
            if let Some(r) = &e.run
                && r != "main"
                && r != "control"
            {
                return bad(format!("expectation run {r} is not main or control"));
            }
            if e.run.as_deref() == Some("control") && self.control.is_none() {
                return bad("an expectation names the control run but there is no [control]".into());
            }
        }
        Ok(())
    }
}

/// A case file found on disk.
#[derive(Debug, Clone)]
pub struct CaseEntry {
    /// The parsed file.
    pub case: CaseFile,
    /// Its path.
    pub path: PathBuf,
}

impl CaseEntry {
    /// The stored hash file beside the case (`<id>.hash`).
    pub fn hash_path(&self) -> PathBuf {
        self.path.with_extension("hash")
    }
}

/// Every case under `dir` (`<dir>/<group>/<name>.toml`), sorted by id. The file name must be the
/// part of the id after the group, and the folder the group.
pub fn load_dir(dir: &Path) -> ApiResult<Vec<CaseEntry>> {
    let rd = |p: &Path| {
        std::fs::read_dir(p).map_err(|e| ApiError::internal(format!("reading {}: {e}", p.display())))
    };
    let mut out = Vec::new();
    let mut groups: Vec<PathBuf> = rd(dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    groups.sort();
    for g in groups {
        let mut files: Vec<PathBuf> = rd(&g)?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        files.sort();
        for path in files {
            let text = std::fs::read_to_string(&path)
                .map_err(|e| ApiError::internal(format!("reading {}: {e}", path.display())))?;
            let case = CaseFile::parse(&text)
                .map_err(|e| ApiError::unprocessable(format!("{}: {}", path.display(), e.message)))?;
            let group = g.file_name().and_then(|s| s.to_str()).unwrap_or("");
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if case.id != format!("{group}.{stem}") {
                return Err(ApiError::unprocessable(format!(
                    "{}: id {} does not match the path ({group}.{stem})",
                    path.display(),
                    case.id
                )));
            }
            out.push(CaseEntry { case, path });
        }
    }
    out.sort_by(|a, b| a.case.id.cmp(&b.case.id));
    for w in out.windows(2) {
        if w[0].case.id == w[1].case.id {
            return Err(ApiError::unprocessable(format!(
                "duplicate case id {}",
                w[0].case.id
            )));
        }
    }
    Ok(out)
}
