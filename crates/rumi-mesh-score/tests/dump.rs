//! Row AZ (E4-12): the surface dump format of `fixtures/repro/` (`n`/`t`/`s` lines, `fixtures/README.md`), which a
//! repro is written in, read and written by `from_dump` and `to_dump`.
//!
//! oracle: fixture fixtures/repro/cooke4-0.01.txt, cooke4-0.0105.txt, cooke4-0.011.txt (spike #2635's dumps, sha1 in
//! fixtures/README.md): read and written back, each is the same bytes.

use std::path::PathBuf;

use rumi_mesh_score::{from_dump, to_dump};

/// Given each committed surface dump; when it is read and written back; then the text is the same, byte for byte.
#[test]
fn the_committed_dumps_round_trip_byte_for_byte() {
    let repro = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/repro");
    for name in ["cooke4-0.01", "cooke4-0.0105", "cooke4-0.011"] {
        let path = repro.join(format!("{name}.txt"));
        let text = std::fs::read_to_string(&path).expect("a committed dump");
        let surface = from_dump(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(
            !surface.nodes.is_empty() && !surface.boundary.is_empty(),
            "{name}"
        );
        assert!(
            to_dump(&surface) == text,
            "{name} does not write back as read"
        );
    }
}

/// Given a line of an unknown kind, a coordinate that is not 16 hex digits, or a corner past the nodes; when read;
/// then each is refused, naming its line.
#[test]
fn a_malformed_dump_is_refused() {
    let node = "n 0000000000000000 0000000000000000 0000000000000000\n";
    for (bad, line) in [
        ("q 1 2 3\n", 1),
        ("n 0 0 0\n", 1),
        (&format!("{node}t brep:0 0 0 1\n") as &str, 2),
        (&format!("{node}t brep:0 0 0\n"), 2),
        (&format!("{node}s x brep:0\n"), 2),
    ] {
        let e = from_dump(bad).expect_err(bad);
        assert!(
            e.to_string().contains(&format!("line {line}")),
            "{bad:?}: {e}"
        );
    }
}
