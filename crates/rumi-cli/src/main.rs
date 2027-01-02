//! The `rumi` command line: `rumi <tool> <request.json> [--runs <dir>]` and `rumi tools`, dispatching over
//! `rumi_mcp`'s tool table (spec E8-01). Arguments are hand-parsed: three need no parser.

use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "rumi <tool> <request.json|-> [--runs <dir>] | rumi tools";

/// A failed command: the stderr line and the exit code (1 for a tool error, 2 for a bad command line).
struct Failure {
    line: String,
    code: u8,
}

fn usage(detail: &str) -> Failure {
    Failure {
        line: format!("error: usage: {detail}"),
        code: 2,
    }
}

fn run(args: &[String]) -> Result<String, Failure> {
    if args.first().map(String::as_str) == Some("tools") {
        if args.len() != 1 {
            return Err(usage(USAGE));
        }
        let mut out = String::new();
        for t in rumi_mcp::tools() {
            out.push_str(&format!(
                "{}\n  {}\n  {}\n",
                t.name, t.description, t.input_schema
            ));
        }
        return Ok(out);
    }
    let mut positional = Vec::new();
    let mut runs = PathBuf::from("runs");
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--runs" {
            let dir = it.next().ok_or_else(|| usage("--runs needs a directory"))?;
            runs = PathBuf::from(dir);
        } else if a.starts_with("--") {
            return Err(usage(&format!("unknown flag {a}; {USAGE}")));
        } else {
            positional.push(a.as_str());
        }
    }
    let [tool, path] = positional[..] else {
        return Err(usage(USAGE));
    };
    if !rumi_mcp::tools().iter().any(|t| t.name == tool) {
        return Err(Failure {
            line: format!("error: invalid_request: unknown tool: {tool}"),
            code: 1,
        });
    }
    let request = if path == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| Failure {
                line: format!("error: io: stdin: {e}"),
                code: 1,
            })?;
        text
    } else {
        std::fs::read_to_string(path).map_err(|e| Failure {
            line: format!("error: io: {path}: {e}"),
            code: 1,
        })?
    };
    match rumi_mcp::call(tool, &request, &runs) {
        Ok(out) => {
            let mut text = format!("{}\n", out.run_id);
            // A result's report follows the run id line (spec E8-01: inspect); main.rs names no tool (plan Constraints).
            if let Some(report) = out.result["report"].as_str() {
                text.push_str(report);
                if !report.ends_with('\n') {
                    text.push('\n');
                }
            }
            Ok(text)
        }
        Err(e) => Err(Failure {
            line: format!("error: {}: {}", e.kind, e.detail),
            code: 1,
        }),
    }
}

fn main() -> ExitCode {
    if let Some(code) = rumi_mcp::one_call() {
        return code;
    }
    let args: Result<Vec<String>, Failure> = std::env::args_os()
        .skip(1)
        .map(|a| {
            a.into_string()
                .map_err(|_| usage(&format!("arguments must be UTF-8; {USAGE}")))
        })
        .collect();
    match args.and_then(|a| run(&a)) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(f) => {
            eprintln!("{}", f.line);
            ExitCode::from(f.code)
        }
    }
}
