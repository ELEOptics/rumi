//! The per-discipline stdio MCP servers (ADR-0008, spec E8-01): the discipline's tools from the table plus
//! `submit`, `status`, `result` and `cancel`. A direct call goes through [`crate::call`] and a job through the same call in a process of its
//! own, so a request gives the run id the CLI gives.

use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ErrorData, ListToolsResult,
    PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::transport::stdio;
use rmcp::{RoleServer, ServerHandler, ServiceExt};
use rumi_jobs::{JobError, JobFailure, JobId, JobStatus, JobTable, RunId};
use serde::Deserialize;
use serde_json::{Value, json};

/// Which server: the tools of one discipline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discipline {
    /// `rumi-mcp-mesh`: `mesh` and `inspect`.
    Mesh,
    /// `rumi-mcp-thermal`: `thermal_steady` and `thermal_transient`.
    Thermal,
    /// `rumi-mcp-structural`: `structural_static` and `modal`.
    Structural,
}

impl Discipline {
    /// The discipline tools this server has.
    fn tool_names(self) -> &'static [&'static str] {
        match self {
            Discipline::Mesh => &["mesh", "inspect"],
            Discipline::Thermal => &["thermal_steady", "thermal_transient"],
            Discipline::Structural => &["structural_static", "modal"],
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmitArgs {
    tool: String,
    request: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JobArgs {
    job_id: String,
}

type Results = Arc<Mutex<HashMap<String, Value>>>;

#[derive(Clone)]
struct Server {
    discipline: Discipline,
    runs: PathBuf,
    jobs: JobTable,
    /// The result object of each job that finished, by job id (the table holds only the run id).
    results: Results,
}

fn error_response(kind: &str, detail: impl Into<String>) -> CallToolResponse {
    CallToolResult::structured_error(json!({"kind": kind, "detail": detail.into()})).into()
}

fn ok_response(value: Value) -> CallToolResponse {
    CallToolResult::structured(value).into()
}

fn state_name(status: &JobStatus) -> &'static str {
    match status {
        JobStatus::Running => "running",
        JobStatus::Done(_) => "done",
        JobStatus::Failed(_) => "failed",
        JobStatus::Cancelled => "cancelled",
    }
}

fn job_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"job_id": {"type": "string", "description": "A job id `submit` returned."}},
        "required": ["job_id"],
        "additionalProperties": false
    })
}

fn object(schema: Value) -> Arc<serde_json::Map<String, Value>> {
    match schema {
        Value::Object(map) => Arc::new(map),
        other => unreachable!("a schema is an object: {other}"),
    }
}

impl Server {
    fn tool_list(&self) -> Vec<Tool> {
        let mut out: Vec<Tool> = crate::tools()
            .into_iter()
            .filter(|t| self.discipline.tool_names().contains(&t.name))
            .map(|t| Tool::new(t.name, t.description, object(t.input_schema)))
            .collect();
        out.push(Tool::new(
            "submit",
            "Starts one of this server's tools as a job and returns its job id at once.",
            object(json!({
                "type": "object",
                "properties": {
                    "tool": {"type": "string", "enum": self.discipline.tool_names()},
                    "request": {"type": "object", "description": "The tool's request."}
                },
                "required": ["tool", "request"],
                "additionalProperties": false
            })),
        ));
        for (name, description) in [
            (
                "status",
                "A job's state: running (with waiting: true while it waits for its turn), done (with run_id), failed (with error) or cancelled.",
            ),
            ("result", "A finished job's tool result."),
            (
                "cancel",
                "Stops a running job; a final job is left as it is. Returns its state (with runs_on: true when the job could not be stopped).",
            ),
        ] {
            out.push(Tool::new(name, description, object(job_schema())));
        }
        out
    }

    fn submit(&self, args: Value) -> CallToolResponse {
        let SubmitArgs { tool, request } = match serde_json::from_value(args) {
            Ok(a) => a,
            Err(e) => return error_response("invalid_request", e.to_string()),
        };
        if !self.discipline.tool_names().contains(&tool.as_str()) {
            return error_response("unknown_tool", format!("unknown tool: {tool}"));
        }
        let runs = self.runs.clone();
        let results = Arc::clone(&self.results);
        let id = self.jobs.submit_stoppable(move |stopper| {
            let out =
                crate::one_call::job(&tool, &request.to_string(), &runs, stopper).map_err(|e| {
                    JobFailure {
                        kind: e.kind.to_string(),
                        detail: e.detail,
                    }
                })?;
            let run: RunId = serde_json::from_value(json!(out.run_id)).map_err(|e| JobFailure {
                kind: "internal".to_string(),
                detail: e.to_string(),
            })?;
            results
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(out.run_id, out.result);
            Ok(run)
        });
        ok_response(json!({"job_id": id.as_str()}))
    }

    fn job_tool(&self, name: &str, args: Value) -> CallToolResponse {
        let JobArgs { job_id } = match serde_json::from_value(args) {
            Ok(a) => a,
            Err(e) => return error_response("invalid_request", e.to_string()),
        };
        let id = JobId::parse(&job_id);
        let unknown = || error_response("unknown_job", format!("unknown job: {job_id}"));
        match name {
            "result" => match self.jobs.result(&id) {
                Ok(run) => {
                    let found = self
                        .results
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get(run.as_str())
                        .cloned();
                    ok_response(found.unwrap_or_else(|| json!({"run_id": run.as_str()})))
                }
                Err(JobError::NotFound) => unknown(),
                Err(JobError::Running) if self.jobs.waiting(&id) => {
                    error_response("job_not_done", "the job waits for its turn")
                }
                Err(JobError::Running) => error_response("job_not_done", "the job is running"),
                Err(JobError::Failed(f)) => error_response(&f.kind, f.detail),
                Err(JobError::Cancelled) => {
                    error_response("job_cancelled", "the job was cancelled")
                }
            },
            _ => {
                let status = if name == "cancel" {
                    self.jobs.cancel(&id)
                } else {
                    self.jobs.status(&id)
                };
                let Some(status) = status else {
                    return unknown();
                };
                let mut body = json!({"job_id": job_id, "state": state_name(&status)});
                match &status {
                    JobStatus::Done(run) => body["run_id"] = json!(run.as_str()),
                    JobStatus::Failed(f) => {
                        body["error"] = json!({"kind": f.kind, "detail": f.detail});
                    }
                    JobStatus::Running if self.jobs.waiting(&id) => {
                        body["waiting"] = json!(true);
                    }
                    JobStatus::Cancelled if name == "cancel" && self.jobs.runs_on(&id) => {
                        body["runs_on"] = json!(true);
                    }
                    JobStatus::Running | JobStatus::Cancelled => {}
                }
                ok_response(body)
            }
        }
    }
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(self.tool_list()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let name = request.name.as_ref();
        let args = Value::Object(request.arguments.clone().unwrap_or_default());
        match name {
            "submit" => Ok(self.submit(args)),
            "status" | "result" | "cancel" => Ok(self.job_tool(name, args)),
            _ if self.discipline.tool_names().contains(&name) => {
                let tool = name.to_string();
                let runs = self.runs.clone();
                let done = tokio::task::spawn_blocking(move || {
                    crate::call(&tool, &args.to_string(), &runs)
                })
                .await;
                Ok(match done {
                    Ok(Ok(out)) => ok_response(out.result),
                    Ok(Err(e)) => error_response(e.kind, e.detail),
                    Err(e) => error_response("internal", e.to_string()),
                })
            }
            _ => Ok(error_response(
                "invalid_request",
                format!("unknown tool: {name}"),
            )),
        }
    }
}

/// The runs root from `--runs <dir>` (default `runs`), and the job table, which `--max-jobs <n>` limits (default: no limit).
fn arguments() -> Result<(PathBuf, JobTable), String> {
    let mut runs = PathBuf::from("runs");
    let mut jobs = JobTable::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--runs" {
            runs = args
                .next()
                .map(PathBuf::from)
                .ok_or("--runs needs a directory")?;
        } else if a == "--max-jobs" {
            jobs = args
                .next()
                .and_then(|n| n.parse::<NonZeroUsize>().ok())
                .map(JobTable::at_most)
                .ok_or("--max-jobs needs a whole number, at least 1")?;
        } else {
            return Err(format!(
                "unknown argument {a}; usage: [--runs <dir>] [--max-jobs <n>]"
            ));
        }
    }
    Ok((runs, jobs))
}

/// Serves `discipline`'s tools over stdin and stdout until the client closes the stream.
pub async fn serve(discipline: Discipline) -> ExitCode {
    if let Some(code) = crate::one_call() {
        return code;
    }
    let (runs, jobs) = match arguments() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: usage: {e}");
            return ExitCode::from(2);
        }
    };
    if let Err(e) = std::fs::create_dir_all(&runs) {
        eprintln!("error: io: {}: {e}", runs.display());
        return ExitCode::FAILURE;
    }
    let server = Server {
        discipline,
        runs,
        jobs,
        results: Results::default(),
    };
    let running = match server.serve(stdio()).await {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: io: {e}");
            return ExitCode::FAILURE;
        }
    };
    match running.waiting().await {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: internal: {e}");
            ExitCode::FAILURE
        }
    }
}
