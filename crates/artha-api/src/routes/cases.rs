//! The case library (docs/04 §8a, docs/11 §10): list, one case, run one.

use super::{Ok200, ok};
use crate::cases::file::{CaseEntry, CaseFile, Expect, Level, load_dir};
use crate::cases::runner::{self, CaseResult};
use crate::envelope::{Envelope, Meta, PageQuery};
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::{Path, Query};
use crate::state::{AppState, new_run_info};
use artha_core::ids::RunId;
use artha_core::run::{RunMode, RunStatus};
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// `GET /cases` filters.
#[derive(Debug, Clone, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CasesQuery {
    /// Only this group (`fill`, `risk`, …).
    pub group: Option<String>,
}

/// One entry of `GET /cases`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CaseListItem {
    /// `<group>.<name>`.
    pub id: String,
    /// One line.
    pub title: String,
    /// Group (the folder).
    pub group: String,
    /// The rule shown: a docs path with an anchor.
    pub shows: String,
    /// `run` or `unit`.
    pub level: Level,
    /// Catalogue members the case demonstrates.
    pub covers: Vec<String>,
    /// Whether the case has a `[control]` run.
    pub has_control: bool,
    /// Pass or fail of its last run through the API in this server process; `null` if not run.
    pub last_passed: Option<bool>,
}

/// `GET /cases/{id}`: the file, its expectations and its last result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CaseDetail {
    /// `<group>.<name>`.
    pub id: String,
    /// Group.
    pub group: String,
    /// The case file's text (TOML).
    pub file: String,
    /// The parsed case.
    pub case: CaseFile,
    /// The expectations, as in the file.
    pub expectations: Vec<Expect>,
    /// The stored output hashes (`main`, `control`, `unit`).
    pub stored_hashes: std::collections::BTreeMap<String, String>,
    /// The last result of a run through the API in this server process.
    pub last: Option<CaseResult>,
}

/// `POST /cases/{id}/run`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CaseRunBody {
    /// Start the main run as the active paper run, paused before its first session, with the
    /// case's commands scheduled, instead of running it to the end (step it with the clock).
    #[serde(default)]
    pub paused: bool,
}

/// Response of `POST /cases/{id}/run`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CaseRunResult {
    /// Case id.
    pub case_id: String,
    /// The stored main run (`null` for a unit case).
    pub run_id: Option<RunId>,
    /// The stored control run, when the case has one and was not started paused.
    pub control_run_id: Option<RunId>,
    /// True when the main run was started paused as the active paper run.
    pub paused: bool,
    /// The expectation results and hash check (`null` when started paused).
    pub result: Option<CaseResult>,
}

fn entries(state: &AppState) -> ApiResult<Vec<CaseEntry>> {
    let dir = &state.options().cases_dir;
    if !dir.is_dir() {
        return Err(ApiError::not_found(format!(
            "no case library at {} (start the server from the repository or pass --cases)",
            dir.display()
        )));
    }
    load_dir(dir)
}

fn find(state: &AppState, id: &str) -> ApiResult<CaseEntry> {
    entries(state)?
        .into_iter()
        .find(|e| e.case.id == id)
        .ok_or_else(|| ApiError::not_found(format!("case {id} not found")))
}

/// The case library, sorted by id.
#[utoipa::path(get, path = "/api/v1/cases", tag = "cases", params(CasesQuery, PageQuery),
    responses((status = 200, description = "Cases", body = Envelope<Vec<CaseListItem>>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn list_cases(
    State(state): State<AppState>,
    Query(q): Query<CasesQuery>,
    Query(p): Query<PageQuery>,
) -> ApiResult<Ok200<Vec<CaseListItem>>> {
    let st = state.clone();
    let all = tokio::task::spawn_blocking(move || entries(&st))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))??;
    let last = state.0.case_results.lock().clone();
    let items: Vec<CaseListItem> = all
        .into_iter()
        .filter(|e| q.group.as_deref().is_none_or(|g| e.case.group() == g))
        .map(|e| CaseListItem {
            last_passed: last.get(&e.case.id).map(|r| r.passed),
            group: e.case.group().to_owned(),
            id: e.case.id,
            title: e.case.title,
            shows: e.case.shows,
            level: e.case.level,
            covers: e.case.covers,
            has_control: e.case.control.is_some(),
        })
        .collect();
    let total = items.len() as u64;
    let page = p.page();
    let items: Vec<CaseListItem> = items
        .into_iter()
        .skip(page.offset.unwrap_or(0) as usize)
        .take(page.effective_limit() as usize)
        .collect();
    Ok(ok(items, Meta::system().total(total)))
}

/// One case: its file, expectations and last result.
#[utoipa::path(get, path = "/api/v1/cases/{case_id}", tag = "cases",
    params(("case_id" = String, Path, description = "Case id (`<group>.<name>`)")),
    responses((status = 200, description = "The case", body = Envelope<CaseDetail>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn get_case(
    State(state): State<AppState>,
    Path(case_id): Path<String>,
) -> ApiResult<Ok200<CaseDetail>> {
    let st = state.clone();
    let id = case_id.clone();
    let entry = tokio::task::spawn_blocking(move || find(&st, &id))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))??;
    let file = std::fs::read_to_string(&entry.path)
        .map_err(|e| ApiError::internal(format!("reading {}: {e}", entry.path.display())))?;
    let last = state.0.case_results.lock().get(&case_id).cloned();
    Ok(ok(
        CaseDetail {
            id: entry.case.id.clone(),
            group: entry.case.group().to_owned(),
            file,
            expectations: entry.case.expect.clone(),
            stored_hashes: runner::read_hashes(&entry.hash_path()),
            case: entry.case,
            last,
        },
        Meta::system(),
    ))
}

/// Run a case: as stored paper runs to the end (every event kept, labelled `case: <id>`) with its
/// expectation results, or with `paused` as the active paper run, before its first session.
#[utoipa::path(post, path = "/api/v1/cases/{case_id}/run", tag = "cases",
    params(("case_id" = String, Path, description = "Case id (`<group>.<name>`)")),
    request_body = CaseRunBody,
    responses((status = 201, description = "Run", body = Envelope<CaseRunResult>), (status = "default", description = "Error", body = ErrorBody)))]
pub async fn run_case(
    State(state): State<AppState>,
    Path(case_id): Path<String>,
    raw: axum::body::Bytes,
) -> ApiResult<(StatusCode, Ok200<CaseRunResult>)> {
    // The body is optional: empty means `{}`.
    let body: CaseRunBody = if raw.iter().all(u8::is_ascii_whitespace) {
        CaseRunBody::default()
    } else {
        serde_json::from_slice(&raw).map_err(|e| ApiError::bad_request(format!("request body: {e}")))?
    };
    let st = state.clone();
    let id = case_id.clone();
    let entry = tokio::task::spawn_blocking(move || find(&st, &id))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))??;
    if body.paused {
        return start_paused(&state, &entry).await;
    }
    let st = state.clone();
    let out = tokio::task::spawn_blocking(move || -> ApiResult<CaseRunResult> {
        let result = runner::run_case(&st.0.defaults, &entry);
        let mut ids = (None, None);
        if entry.case.level == Level::Run && result.error.is_none() {
            let main = st.next_run_id();
            runner::run_stored(st.store(), &st.0.defaults, &entry.case, "main", &main)?;
            ids.0 = Some(main);
            if entry.case.control.is_some() {
                let control = st.next_run_id();
                runner::run_stored(st.store(), &st.0.defaults, &entry.case, "control", &control)?;
                ids.1 = Some(control);
            }
        }
        Ok(CaseRunResult {
            case_id: entry.case.id.clone(),
            run_id: ids.0,
            control_run_id: ids.1,
            paused: false,
            result: Some(result),
        })
    })
    .await
    .map_err(|e| ApiError::internal(e.to_string()))??;
    if let Some(r) = &out.result {
        state.0.case_results.lock().insert(case_id, r.clone());
    }
    Ok((StatusCode::CREATED, ok(out, Meta::system())))
}

async fn start_paused(state: &AppState, entry: &CaseEntry) -> ApiResult<(StatusCode, Ok200<CaseRunResult>)> {
    let spec = entry.case.run.clone().ok_or_else(|| {
        ApiError::unprocessable(format!(
            "case {} is a unit case: there is no run to step",
            entry.case.id
        ))
    })?;
    let _guard = state.0.create_lock.lock().await;
    if state.active().is_some_and(|a| a.is_live()) {
        return Err(ApiError::conflict("a paper run is already active; stop it first"));
    }
    let cfg = runner::build_config(
        &state.0.defaults,
        &spec,
        RunMode::Paper,
        state.next_run_id(),
        Some(format!("case: {}", entry.case.id)),
    )?;
    let scheduled = runner::scheduled_events(&cfg, &spec)?;
    let info = new_run_info(cfg.clone(), RunStatus::Created);
    let rid = cfg.id.clone();
    state
        .store()
        .call(move |w| {
            w.create_run(&info)?;
            w.set_retention(&rid, artha_store::Retention::Full);
            Ok::<_, artha_store::StoreError>(())
        })
        .await??;
    let st = state.clone();
    let c = cfg.clone();
    let active = tokio::task::spawn_blocking(move || {
        crate::driver::start_with(c, st.store().clone(), st.0.hub.clone(), scheduled)
    })
    .await
    .map_err(|e| ApiError::internal(format!("run start failed: {e}")))??;
    if let Some(prev) = state.0.active.swap(Some(Arc::clone(&active)))
        && let Some(r) = prev.snapshot().truth_report.clone()
    {
        state.0.truth_reports.lock().insert(prev.config.id.clone(), r);
    }
    let _ = state.0.hub.send(crate::hub::HubMsg::Reset);
    Ok((
        StatusCode::CREATED,
        ok(
            CaseRunResult {
                case_id: entry.case.id.clone(),
                run_id: Some(cfg.id),
                control_run_id: None,
                paused: true,
                result: None,
            },
            Meta::system(),
        ),
    ))
}
