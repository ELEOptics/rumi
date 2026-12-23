//! `rumi-mesh-score`: the in-house mesher scored on a corpus (roadmap R11, E4-11).
//!
//! ```text
//! rumi-mesh-score score --runs <dir> [--baseline <file>] [--per-diagonal <r>] [--cpu-s <s>] [--jobs <n>]
//!                       [--reference] [--tube <length_mm>]... <model.step>...
//! rumi-mesh-score one step <file> <per_diagonal> alone|reference <runs dir>
//! rumi-mesh-score one tube <length_mm> <per_diagonal> alone|reference <runs dir>
//! rumi-mesh-score one step-at <file> <size_mm> alone|reference <runs dir>
//! rumi-mesh-score one dump-at <file.txt> <size_mm> alone
//! rumi-mesh-score dump <file.step> <size_mm> <prefix>
//! ```
//!
//! `score` scores each model in a child `one` process (keeping Gmsh's reference runs under `--runs`), writes the
//! scoreboard in a run under `--runs`, prints one line per model and the run's directory, and exits 1 when a model
//! regressed against `--baseline` (whose size and budget it then uses unless given; `--per-diagonal` also sets aside the
//! baseline's own sizes, so every STEP model is meshed at that ratio of its diagonal). `one` prints the entry as it stands before the in-house mesh starts (provisionally over
//! budget), then the entry, each a JSON line; `step-at` meshes at a fixed size (a repro at its source's size), `dump-at` a
//! surface dump alone. `dump` writes the surface each solid is volume-meshed from at that size
//! (`rumi_mesh_inhouse::solid_surfaces`) as `<prefix>-<k>.txt`, solid `k` from 0, in `fixtures/repro/`'s dump format.
//! For a part whose volume fails under the thin-wall cap that is the capped surface, although the part is then meshed again without.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_core::{Length, Ratio};
use rumi_mesh_score::{
    Baseline, Model, Options, parse_child, regressions, score, score_here, to_dump, write_board,
};
use rumi_validate::BrepChecks;

fn usage() -> ExitCode {
    eprintln!(
        "usage: rumi-mesh-score score --runs <dir> [--baseline <file>] [--per-diagonal <r>] [--cpu-s <s>] [--jobs <n>] [--reference] [--tube <length_mm>]... <model.step>...\n       rumi-mesh-score one <step|tube|step-at|dump-at> <what> <n> alone|reference <runs dir>\n       rumi-mesh-score dump <file.step> <size_mm> <prefix>"
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("one") => {
            // With a reference, the runs root where Gmsh's runs go comes last.
            let (child, runs) = match &args[1..] {
                [child @ .., runs] if child.len() == 4 => (child, Some(PathBuf::from(runs))),
                child => (child, None),
            };
            let Some((model, options)) = parse_child(child) else {
                return usage();
            };
            let runs = match (options.reference, runs) {
                (true, Some(r)) => r,
                (false, None) => PathBuf::new(),
                _ => return usage(),
            };
            let entry = score_here(&model, &options, &runs, &mut |e| {
                println!("{}", e.to_json())
            });
            println!("{}", entry.to_json());
            ExitCode::SUCCESS
        }
        Some("score") => run_score(&args[1..]),
        Some("dump") => run_dump(&args[1..]),
        _ => usage(),
    }
}

fn run_score(args: &[String]) -> ExitCode {
    let (mut runs, mut baseline, mut per, mut cpu, mut jobs, mut reference) =
        (None, None, None, None, 1, false);
    let mut models = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().cloned();
        match a.as_str() {
            "--runs" => runs = value().map(PathBuf::from),
            "--baseline" => baseline = value().map(PathBuf::from),
            "--per-diagonal" => per = value().and_then(|v| v.parse::<f64>().ok()),
            "--cpu-s" => cpu = value().and_then(|v| v.parse::<u64>().ok()),
            "--jobs" => match value().and_then(|v| v.parse().ok()) {
                Some(n) => jobs = n,
                None => return usage(),
            },
            "--reference" => reference = true,
            "--tube" => match value().and_then(|v| v.parse::<f64>().ok()) {
                Some(l) => models.push(Model::Tube {
                    length: Length::new(l),
                }),
                None => return usage(),
            },
            flag if flag.starts_with("--") => return usage(),
            path => models.push(Model::Step(PathBuf::from(path))),
        }
    }
    let Some(runs) = runs else { return usage() };
    let base = match baseline.map(std::fs::read_to_string) {
        None => None,
        Some(Ok(text)) => match Baseline::from_json(&text) {
            Ok(b) => Some(b),
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        },
        Some(Err(e)) => {
            eprintln!("baseline: {e}");
            return ExitCode::from(2);
        }
    };
    let mut options = base
        .as_ref()
        .map_or_else(Options::default, Baseline::options);
    if let Some(p) = per {
        // The flag given wins over the baseline's own sizes too (CR #3319).
        options.per_diagonal = Ratio::new(p);
        options.sizes.clear();
    }
    if let Some(s) = cpu {
        options.cpu = Duration::from_secs(s);
    }
    options.jobs = jobs;
    options.reference = reference;
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("current_exe: {e}");
            return ExitCode::from(2);
        }
    };
    let entries = score(&models, &options, &exe, &runs);
    for e in &entries {
        println!("{}", e.line());
    }
    match write_board(&entries, &options, &runs) {
        Ok(run) => println!("run {}", run.dir.display()),
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    }
    let found = base.map(|b| regressions(&b, &entries)).unwrap_or_default();
    for r in &found {
        println!(
            "regressed: {} was {}, now {}",
            r.model,
            r.was.kind(),
            r.now.as_ref().map_or("missing".into(), |o| o.kind())
        );
    }
    if found.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// `dump <file.step> <size_mm> <prefix>`: each solid's surface as `<prefix>-<k>.txt`.
fn run_dump(args: &[String]) -> ExitCode {
    let [step, size, prefix] = args else {
        return usage();
    };
    let Some(size) = size
        .parse::<f64>()
        .ok()
        .filter(|v| *v > 0.0 && v.is_finite())
    else {
        return usage();
    };
    let written = std::fs::read(step)
        .map_err(|e| format!("{step}: {e}"))
        .and_then(|bytes| {
            rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).map_err(|e| format!("{step}: {e}"))
        })
        .and_then(|model| {
            let spec = rumi_mesh_inhouse::Spec {
                max_edge: Length::new(size),
                import_tolerance: IMPORT_BOOLEAN.length(),
            };
            rumi_mesh_inhouse::solid_surfaces(&model, &spec).map_err(|e| e.to_string())
        })
        .and_then(|surfaces| {
            surfaces
                .iter()
                .enumerate()
                .map(|(k, s)| {
                    let out = format!("{prefix}-{k}.txt");
                    std::fs::write(&out, to_dump(s))
                        .map(|()| out.clone())
                        .map_err(|e| format!("{out}: {e}"))
                })
                .collect::<Result<Vec<_>, _>>()
        });
    match written {
        Ok(files) => {
            for f in files {
                println!("{f}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
