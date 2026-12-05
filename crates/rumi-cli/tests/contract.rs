//! The agent guide against the tools: `docs/agent-guide.md`'s tool and error tables match `rumi-mcp`'s tool
//! table and `rumi tools`, and each failure request in `tests/fail/` fails with its documented error kind.
//! oracle: spec E8-01 (the tool table, the error kinds) and the guide (`docs/agent-guide.md`, plan 572 M4)
//!
//! The guide's format this test reads: a `## Tools` section and a `## Errors` section, each holding a table whose
//! rows start with the tool name or error kind in backticks, e.g. ``| `mesh` | ... |``.
//! A failure request is `tests/fail/<tool>--<kind>.json`.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The backticked first cells of the table rows under the guide's `## <section>` heading.
fn table_names(guide: &str, section: &str) -> BTreeSet<String> {
    let heading = format!("## {section}");
    let mut lines = guide.lines().skip_while(|l| l.trim_end() != heading);
    assert!(
        lines.next().is_some(),
        "the guide has no `{heading}` section"
    );
    let names: BTreeSet<String> = lines
        .take_while(|l| !l.starts_with("## "))
        .filter_map(|l| {
            let cell = l.strip_prefix('|')?.split('|').next()?.trim();
            let name = cell.strip_prefix('`')?.strip_suffix('`')?;
            Some(name.to_string())
        })
        .collect();
    assert!(
        !names.is_empty(),
        "the `{heading}` section has no table rows"
    );
    names
}

/// Given the guide, the in-process tool table and `rumi tools`; when the tool names are compared; then all three
/// are the same set. Given each failure request in `tests/fail/`; when `rumi` runs it; then it exits 1 with
/// `error: <kind>:` for the kind in its file name, and the guide's error table lists that kind.
#[test]
fn guide_matches_tools() {
    let guide = std::fs::read_to_string(manifest().join("../../docs/agent-guide.md"))
        .expect("docs/agent-guide.md");

    let guide_tools = table_names(&guide, "Tools");
    let table: BTreeSet<String> = rumi_mcp::tools()
        .iter()
        .map(|t| t.name.to_string())
        .collect();
    assert_eq!(guide_tools, table, "guide tools vs rumi_mcp::tools()");

    let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
        .arg("tools")
        .output()
        .expect("run rumi tools");
    assert!(out.status.success());
    let cli: BTreeSet<String> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with(' '))
        .map(str::to_string)
        .collect();
    assert_eq!(guide_tools, cli, "guide tools vs `rumi tools`");

    let guide_errors = table_names(&guide, "Errors");
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("contract_runs");
    let _ = std::fs::remove_dir_all(&runs);
    let mut seen = 0;
    for entry in std::fs::read_dir(manifest().join("tests/fail")).expect("tests/fail") {
        let path = entry.unwrap().path();
        let stem = path.file_stem().unwrap().to_str().unwrap().to_string();
        let (tool, kind) = stem.split_once("--").expect("<tool>--<kind>.json");
        assert!(guide_errors.contains(kind), "guide lacks error kind {kind}");
        let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
            .current_dir(manifest())
            .args([
                tool,
                path.to_str().unwrap(),
                "--runs",
                runs.to_str().unwrap(),
            ])
            .output()
            .expect("run rumi");
        assert_eq!(out.status.code(), Some(1), "{stem}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.starts_with(&format!("error: {kind}: ")),
            "{stem}: stderr was {err:?}"
        );
        seen += 1;
    }
    assert_eq!(seen, 3, "step_not_found, unknown_face, unknown_region");
}

/// Given `CLAUDE.md`; when its Commands and Subprocess boundary are read; then Commands name `rumi` and the three
/// servers, and the boundary names CalculiX and its tool directory.
#[test]
fn claude_md_names_cli() {
    let text = std::fs::read_to_string(manifest().join("../../CLAUDE.md")).expect("CLAUDE.md");
    let section = |start: &str| -> String {
        text.lines()
            .skip_while(|l| !l.starts_with(start))
            .skip(1)
            .take_while(|l| !l.starts_with("## ") && !l.starts_with("- **"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let commands = section("## Commands");
    for name in [
        "`rumi`",
        "rumi-mcp-mesh",
        "rumi-mcp-thermal",
        "rumi-mcp-structural",
    ] {
        assert!(commands.contains(name), "Commands do not name {name}");
    }
    let boundary = text
        .lines()
        .skip_while(|l| !l.starts_with("- **Subprocess boundary."))
        .take(2)
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        boundary.contains("CalculiX") && boundary.contains("tools/oracle-calculix"),
        "Subprocess boundary does not name CalculiX: {boundary}"
    );
}

/// Given `README.md`; when its front door and Layout are read; then the subprocess boundary names OCCT, Gmsh and
/// CalculiX, and the layout names `docs/agent-guide.md`.
#[test]
fn readme_names_boundary_and_guide() {
    let text = std::fs::read_to_string(manifest().join("../../README.md")).expect("README.md");
    assert!(
        text.contains("OCCT, Gmsh and CalculiX run only as"),
        "README does not state the boundary with CalculiX"
    );
    let layout = text
        .lines()
        .skip_while(|l| !l.starts_with("## Layout"))
        .take_while(|l| !l.starts_with("## Working"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        layout.contains("docs/agent-guide.md"),
        "Layout does not name docs/agent-guide.md"
    );
}

/// Given `docs/agent-guide.md` and `README.md`; then step 3 says the mesh run is reused (no "meshes again"), the
/// rules say how to recompute and that a runs root from before the reuse is rebuilt once (no "nothing is
/// cached"), the Errors table has `stale_run`, and the README's `rumi-jobs` line names the reuse rule.
/// oracle: spec E8-01 (the guide is its user doc, E8-06)
#[test]
fn guide_says_runs_are_reused() {
    let guide =
        std::fs::read_to_string(manifest().join("../../docs/agent-guide.md")).expect("guide");
    let readme = std::fs::read_to_string(manifest().join("../../README.md")).expect("README.md");
    assert!(
        !guide.contains("meshes again"),
        "step 3 still says it meshes again"
    );
    assert!(
        !guide.contains("nothing is cached"),
        "the rules still say nothing is cached"
    );
    assert!(
        guide.contains("reused"),
        "the guide never says a run is reused"
    );
    assert!(
        guide.contains("delete `<runs>/<id>`"),
        "the guide does not say how to recompute"
    );
    assert!(
        guide.contains("before"),
        "the guide does not say an old runs root is rebuilt once"
    );
    assert!(
        table_names(&guide, "Errors").contains("stale_run"),
        "no `stale_run` row"
    );
    let jobs = readme
        .lines()
        .find(|l| l.contains("rumi-jobs"))
        .expect("rumi-jobs line");
    assert!(
        jobs.contains("reuse of a same-build run"),
        "README's rumi-jobs line: {jobs}"
    );
}

/// Given `docs/agent-guide.md`; when the `## Errors` row for `invalid_mesh` is read; then its Fix names
/// `mesher: inhouse`, a smaller `size_mm` and `mesher: gmsh`.
/// oracle: roadmap row AN (exit criterion: "a smaller `size_mm`, or `mesher: gmsh`")
#[test]
#[ignore = "#2914: in-house fallback lands in M1 item 3"]
fn guide_gives_inhouse_invalid_mesh_fix() {
    let guide =
        std::fs::read_to_string(manifest().join("../../docs/agent-guide.md")).expect("guide");
    let row = guide
        .lines()
        .skip_while(|l| l.trim_end() != "## Errors")
        .skip(1)
        .take_while(|l| !l.starts_with("## "))
        .find(|l| l.starts_with("| `invalid_mesh`"))
        .expect("an `invalid_mesh` row");
    let fix = row.split('|').nth(3).expect("a Fix cell");
    for needle in ["mesher: inhouse", "smaller `size_mm`", "mesher: gmsh"] {
        assert!(fix.contains(needle), "Fix lacks {needle}: {fix}");
    }
}
