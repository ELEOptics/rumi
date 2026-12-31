//! E2-04 run reuse: `Run::start` (hit or rebuild) and `Run::finish`.
//! oracle: spec E2-04 (the hit rule)

use std::path::{Path, PathBuf};

use rumi_jobs::{Run, build};

fn root(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cache_{name}"));
    let _ = std::fs::remove_dir_all(&root);
    root
}

fn built(root: &Path) -> Run {
    let run = Run::start(root, "t", "1", &[("a", b"1")], &[]).unwrap();
    assert!(!run.hit);
    std::fs::write(run.dir.join("out.txt"), b"data").unwrap();
    std::fs::create_dir(run.dir.join("sub")).unwrap();
    std::fs::write(run.dir.join("sub/b.bin"), b"more").unwrap();
    run.finish().unwrap()
}

/// `(relative path, mtime, bytes)` of every file under `dir`, in path order.
fn snapshot(dir: &Path) -> Vec<(String, std::time::SystemTime, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let rel = p.strip_prefix(dir).unwrap().to_string_lossy().into_owned();
                let m = std::fs::metadata(&p).unwrap().modified().unwrap();
                out.push((rel, m, std::fs::read(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

fn set_build(run: &Run, value: &str) {
    let path = run.dir.join("manifest.json");
    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    json["build"] = value.into();
    std::fs::write(path, serde_json::to_vec_pretty(&json).unwrap()).unwrap();
}

/// Given a finished run of this build; when `start` is called again with the same inputs; then it is a
/// hit on the same id and directory, and no file's bytes or mtime changed.
#[test]
fn a_finished_run_of_this_build_is_a_hit_and_unchanged() {
    assert!(build().is_some(), "the tests run inside a git checkout");
    let root = root("hit");
    let first = built(&root);
    assert_eq!(first.dir, root.join(first.id.as_str()));
    assert_eq!(first.manifest.build.as_deref(), build());
    let listed: Vec<&str> = first.manifest.outputs.keys().map(String::as_str).collect();
    assert_eq!(listed, ["out.txt", "sub/b.bin"]);
    let before = snapshot(&first.dir);

    let again = Run::start(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    assert!(again.hit);
    assert_eq!(again.id, first.id);
    assert_eq!(again.dir, first.dir);
    assert_eq!(again.manifest, first.manifest);
    assert_eq!(snapshot(&first.dir), before);
}

/// Given a finished run whose manifest names another build; when `start` is called; then it is a miss
/// and the finished rebuild records this build.
#[test]
fn a_run_of_another_build_is_rebuilt() {
    let root = root("other_build");
    let first = built(&root);
    set_build(&first, "someone-elses-build");

    let again = Run::start(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    assert!(!again.hit);
    assert_eq!(again.id, first.id);
    assert_ne!(
        again.dir, first.dir,
        "a miss builds beside, not in, the old run"
    );
    std::fs::write(again.dir.join("out.txt"), b"new").unwrap();
    let done = again.finish().unwrap();
    assert_eq!(done.dir, first.dir);
    assert_eq!(done.manifest.build.as_deref(), build());
    assert_eq!(std::fs::read(done.dir.join("out.txt")).unwrap(), b"new");
    assert!(
        !done.dir.join("sub").exists(),
        "the old run's files are replaced"
    );
    assert!(
        Run::start(&root, "t", "1", &[("a", b"1")], &[])
            .unwrap()
            .hit
    );
}

/// Given a run made by `Run::create`, which lists no outputs; when `start` is called; then it is a miss.
#[test]
fn a_run_with_no_outputs_is_rebuilt() {
    let root = root("no_outputs");
    let made = Run::create(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    assert!(!made.hit);
    assert!(made.manifest.outputs.is_empty());

    let again = Run::start(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    assert!(!again.hit);
    std::fs::write(again.dir.join("out.txt"), b"x").unwrap();
    let done = again.finish().unwrap();
    assert_eq!(done.manifest.outputs.len(), 1);
    assert!(
        Run::start(&root, "t", "1", &[("a", b"1")], &[])
            .unwrap()
            .hit
    );
}

/// Given a finished run one of whose files changed, or went missing; when `start` is called; then it is
/// a miss.
#[test]
fn a_hit_whose_file_changed_is_rebuilt() {
    let root = root("changed");
    let first = built(&root);
    std::fs::write(first.dir.join("out.txt"), b"tampered").unwrap();
    assert!(
        !Run::start(&root, "t", "1", &[("a", b"1")], &[])
            .unwrap()
            .hit
    );

    let first = built(&root);
    assert!(
        Run::start(&root, "t", "1", &[("a", b"1")], &[])
            .unwrap()
            .hit
    );
    std::fs::remove_file(first.dir.join("sub/b.bin")).unwrap();
    assert!(
        !Run::start(&root, "t", "1", &[("a", b"1")], &[])
            .unwrap()
            .hit
    );
}

/// Given a miss whose files are written but not finished; when the run is looked up; then `<root>/<id>`
/// does not exist, and `start` is a miss again.
#[test]
fn an_unfinished_run_is_not_visible() {
    let root = root("unfinished");
    let run = Run::start(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    std::fs::write(run.dir.join("out.txt"), b"half").unwrap();
    assert!(!root.join(run.id.as_str()).exists());
    assert!(Run::open(&root, &run.id).is_err());
    let again = Run::start(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    assert!(!again.hit);
    assert_ne!(
        again.dir, run.dir,
        "each miss has its own temporary directory"
    );
}

/// Given two misses of one id started before either finishes; when both finish; then the first
/// publishes, the second returns the first's run, its temporary directory is gone, and neither errors.
#[test]
fn the_first_of_two_concurrent_finishes_wins() {
    let root = root("race");
    let a = Run::start(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    let b = Run::start(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    std::fs::write(a.dir.join("out.txt"), b"first").unwrap();
    std::fs::write(b.dir.join("out.txt"), b"second").unwrap();
    let b_tmp = b.dir.clone();
    let a = a.finish().unwrap();
    let b = b.finish().unwrap();
    assert_eq!(b.dir, a.dir);
    assert_eq!(b.manifest, a.manifest);
    assert!(!b_tmp.exists());
    assert_eq!(std::fs::read(a.dir.join("out.txt")).unwrap(), b"first");
}

/// Given leftover `<id>.tmp-<pid>-<n>` directories holding a stray file (a killed process whose pid came
/// round again); when the same id starts; then its temporary directory is fresh and empty.
#[test]
fn a_leftover_temporary_directory_is_not_reused() {
    let root = root("leftover");
    let probe = Run::start(&root, "t", "leftover", &[("a", b"1")], &[]).unwrap();
    let tmp = probe.dir.file_name().unwrap().to_string_lossy().to_string();
    let (prefix, _) = tmp.rsplit_once('-').unwrap();
    let prefix = format!("{prefix}-");
    assert!(tmp.starts_with(probe.id.as_str()));
    // The counter is shared by this process's tests, so cover every `n` it can reach here.
    for n in 0..256 {
        let dir = root.join(format!("{prefix}{n}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("stray.txt"), b"old").unwrap();
    }
    let run = Run::start(&root, "t", "leftover", &[("a", b"1")], &[]).unwrap();
    assert_eq!(std::fs::read_dir(&run.dir).unwrap().count(), 0);
    std::fs::write(run.dir.join("out.txt"), b"new").unwrap();
    let run = run.finish().unwrap();
    assert!(!run.manifest.outputs.contains_key("stray.txt"));
}

/// Given a miss holding a file that cannot be read; when `finish` fails hashing it; then no
/// `.tmp-` directory is left under the root.
#[cfg(unix)]
#[test]
fn a_failed_finish_leaves_no_temporary_directory() {
    use std::os::unix::fs::PermissionsExt;
    let root = root("failed");
    let run = Run::start(&root, "t", "failed", &[("a", b"1")], &[]).unwrap();
    let secret = run.dir.join("secret.bin");
    std::fs::write(&secret, b"x").unwrap();
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&secret).is_ok() {
        return; // running as root: permissions do not stop the read
    }
    assert!(run.finish().is_err());
    let left: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .filter(|n| n.contains(".tmp-"))
        .collect();
    assert!(left.is_empty(), "left behind: {left:?}");
}

/// Given two misses of one id, neither finished; when each `start` returns; then they hold two distinct
/// directories, both existing and empty.
/// oracle: spec E2-04 (concurrent jobs: each miss computes in its own temporary directory)
#[test]
fn two_misses_of_one_id_get_their_own_temporary_directories() {
    let root = root("two_misses");
    let a = Run::start(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    let b = Run::start(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    assert!(!a.hit && !b.hit);
    assert_eq!(a.id, b.id);
    assert_ne!(a.dir, b.dir);
    for dir in [&a.dir, &b.dir] {
        assert!(dir.is_dir());
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
    }
}

/// A finished run of tool `t2` over the upstream `up`, with one output.
fn downstream(root: &Path, up: &Run) -> Run {
    let run = Run::start(
        root,
        "t2",
        "1",
        &[("b", b"2")],
        std::slice::from_ref(&up.id),
    )
    .unwrap();
    std::fs::write(run.dir.join("d.txt"), b"down").unwrap();
    run.finish().unwrap()
}

/// Given a finished downstream run; when its upstream's file changes, or goes missing; then
/// `check_upstream` names that upstream and file; and an untouched upstream passes.
#[test]
fn a_changed_upstream_output_is_stale() {
    let root = root("stale_check");
    let up = built(&root);
    let down = downstream(&root, &up);
    assert_eq!(
        down.manifest.upstream_outputs[up.id.as_str()],
        up.manifest.outputs
    );
    rumi_jobs::check_upstream(&root, &down).unwrap();

    std::fs::write(up.dir.join("out.txt"), b"tampered").unwrap();
    let e = rumi_jobs::check_upstream(&root, &down).unwrap_err();
    assert_eq!(e.upstream, up.id);
    assert_eq!(e.file, "out.txt");

    std::fs::write(up.dir.join("out.txt"), b"data").unwrap();
    std::fs::remove_file(up.dir.join("sub/b.bin")).unwrap();
    let e = rumi_jobs::check_upstream(&root, &down).unwrap_err();
    assert_eq!(e.file, "sub/b.bin");
}

/// Given a finished downstream run whose upstream was rebuilt consistently with other bytes; when
/// `start` is called again; then it is a miss, not a hit and not stale.
#[test]
fn a_hit_whose_upstream_changed_is_rebuilt() {
    let root = root("upstream_rebuilt");
    let up = built(&root);
    let down = downstream(&root, &up);
    assert!(
        Run::start(
            &root,
            "t2",
            "1",
            &[("b", b"2")],
            std::slice::from_ref(&up.id)
        )
        .unwrap()
        .hit
    );

    set_build(&up, "someone-elses-build");
    let again = Run::start(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    assert!(!again.hit);
    std::fs::write(again.dir.join("out.txt"), b"other").unwrap();
    again.finish().unwrap();

    let next = Run::start(
        &root,
        "t2",
        "1",
        &[("b", b"2")],
        std::slice::from_ref(&up.id),
    )
    .unwrap();
    assert!(!next.hit);
    assert_eq!(next.id, down.id);
}

/// Given a finished downstream run whose upstream another build made again, with the same files and one more; when it is
/// checked; then it is stale, naming that file; and when `start` is called again; then it is a miss. A file that the
/// upstream's manifest does not list changes nothing.
#[test]
fn an_output_added_to_the_upstream_is_a_change() {
    let root = root("upstream_added");
    let up = built(&root);
    let down = downstream(&root, &up);
    let again = || {
        let upstream = std::slice::from_ref(&up.id);
        Run::start(&root, "t2", "1", &[("b", b"2")], upstream).unwrap()
    };
    std::fs::write(up.dir.join("stray.txt"), b"not listed").unwrap();
    rumi_jobs::check_upstream(&root, &down).unwrap();
    assert!(again().hit);

    set_build(&up, "someone-elses-build");
    let more = Run::start(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    for (file, bytes) in [
        ("out.txt", b"data"),
        ("sub/b.bin", b"more"),
        ("sub/c.txt", b"note"),
    ] {
        let path = more.dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    more.finish().unwrap();

    let e = rumi_jobs::check_upstream(&root, &down).unwrap_err();
    assert_eq!((e.upstream, e.file.as_str()), (up.id.clone(), "sub/c.txt"));
    assert!(!again().hit);
}

/// Given a finished run whose upstream listed no outputs when it was read; when that upstream is made again and lists some;
/// then the run still passes the check, and is still a hit: it recorded nothing there to compare with.
#[test]
fn an_upstream_that_listed_no_outputs_is_not_checked() {
    let root = root("upstream_unlisted");
    let bare = Run::create(&root, "t", "1", &[("a", b"1")], &[]).unwrap();
    let down = downstream(&root, &bare);
    let up = built(&root);
    assert_eq!(up.id, bare.id);
    assert!(!up.manifest.outputs.is_empty());

    rumi_jobs::check_upstream(&root, &down).unwrap();
    let upstream = std::slice::from_ref(&up.id);
    let again = Run::start(&root, "t2", "1", &[("b", b"2")], upstream).unwrap();
    assert!(again.hit);
}

/// Given an upstream whose file no longer hashes as its own manifest lists; when `start` is called
/// with it; then it is `Stale` naming that upstream and file.
#[test]
fn start_on_a_changed_upstream_is_stale() {
    let root = root("start_stale");
    let up = built(&root);
    std::fs::write(up.dir.join("sub/b.bin"), b"tampered").unwrap();
    let e = Run::start(
        &root,
        "t2",
        "1",
        &[("b", b"2")],
        std::slice::from_ref(&up.id),
    )
    .unwrap_err();
    match e {
        rumi_jobs::StartError::Stale(s) => {
            assert_eq!(s.upstream, up.id);
            assert_eq!(s.file, "sub/b.bin");
        }
        other => panic!("{other:?}"),
    }
}
