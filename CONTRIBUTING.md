# Contributing to rumi

Thank you for looking. rumi is young, there is a lot left to do, and a second pair of eyes is worth as much to us as new
code. You don't need to know optics. Knowing some Rust, some mechanics or some geometry is plenty.

- [Places to start](#places-to-start)
- [Report a problem](#report-a-problem)
- [Set up](#set-up)
- [Rules](#rules)
- [Send a change](#send-a-change)
- [Using AI](#using-ai)
- [Reading the code](#reading-the-code)

## Places to start

**Compare rumi with an answer you trust.** Pick a problem with a known solution, run it, and turn it into a test. As of
December 2026 nobody has compared rumi with a plate with a hole (Kirsch), a cylinder or sphere under internal pressure
(Lamé) or a cooling fin, for example. A case that rumi gets wrong is worth more to us than one that it gets right.

**Check a formula.** Each test file says where its expected answers come from, on a line that starts with `oracle:`.
Take one from [the verification page](docs/verification.md) and compare it with the book. AI wrote most of them, so this
is real work and not a formality.

**Finish Linux.** rumi builds and works there, but four tests compare with meshes that were recorded on a Mac, and the
meshes come out differently on Linux ([why](agent_docs/knowledge/11-quirks.md), 26 December 2026). They need a
comparison that holds on both. Then GitHub can check every pull request on Linux as well.

**Make the mesher sturdier.** It reaches its quality target on 11 of 33 public NIST parts.
[The census](agent_docs/knowledge/16-under-bar-census.md) gives a cause for each of the others,
[`fixtures/repro/`](fixtures/repro) holds small cases that fail, and
[`rumi-mesh-score`](crates/rumi-mesh-score/README.md) tells you whether a change made things better or worse.

**Add physics.** Radiation, conductivity that changes with temperature, and loads that change with time are all missing.
[What works and what doesn't](docs/status.md) has the full list.

**Add an example** from a problem of your own, next to
[`lens_barrel`](crates/rumi-structural/examples/lens_barrel/main.rs).

For anything bigger than a fix, please open an issue first, so that we can agree on the approach before you put time
into it.

## Report a problem

Open an issue. A wrong result is the most important kind of bug, even if you aren't sure of it. Tell us:

- what you ran: the request file or the code;
- what you got, and what you expected and why (a formula, a book, another program, a measurement);
- the `manifest.json` of the run, which identifies the version of rumi and the exact inputs.

If rumi gave an error where it should have worked, the error text and the STEP file or request are usually enough.
Issues are public, so don't attach a part that you aren't free to share.

## Set up

With [Rust](https://rustup.rs) installed, you can build everything, run both examples and run
[the tests of 13 crates](docs/verification.md#run-it-yourself). The toolchain in `rust-toolchain.toml` installs itself
the first time you run `cargo`.

The other tests compare rumi with Gmsh and CalculiX, and fail if those are missing. On a Mac with
[Homebrew](https://brew.sh), this installs them inside your clone, along with the other tools that the checks use, and
turns on the git hooks:

```bash
scripts/setup.sh
```

On Linux, install [uv](https://docs.astral.sh/uv/), [micromamba](https://mamba.readthedocs.io) and what Gmsh and its
tests need first, and the same script does the rest. It takes an x86-64 processor, because Gmsh has no package for Linux
on ARM. On Ubuntu 24.04:

```bash
sudo apt-get install -y locales libglu1-mesa libgl1 libxrender1 libxcursor1 libxfixes3 libxext6 libxft2 libfontconfig1 libxinerama1 libx11-6 libgomp1
```

```bash
sudo locale-gen en_US
```

Either way, put Gmsh on your `PATH` in each shell that runs tests:

```bash
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
```

## Rules

There are few, and each protects something that is hard to win back.

1. **Don't read or copy GPL, LGPL or AGPL source for rumi.** That covers Gmsh, TetGen, CalculiX, Code_Aster,
   OpenCASCADE, Netgen and FEniCS, and deal.II until its move to Apache-2.0 is complete. rumi can be Apache-2.0 only
   because nothing in it comes from them. Papers, textbooks and permissively licensed code (MIT, BSD, Apache) are fine:
   name the source, and keep the notice of any code you port. Running those programs is fine too, as separate processes.
2. **Every change comes with a test**, and its expected answer comes from somewhere other than rumi: a formula, a
   textbook, another program. Say where on a line that starts with `oracle:`.
3. **Tests only get stricter.** Add as many as you like. Removing a test or an assertion, or changing an expected value
   or a tolerance, takes a written decision and a maintainer's approval, even if the test is plainly wrong. Open an
   issue that says why, and we'll sort it out together.
4. **No made-up numbers.** A path that isn't finished returns `Error::NotImplemented`, never a plausible result. Don't
   report a measurement that you didn't make.
5. **Units are types.** Public functions take and return the types in `rumi-core`, such as `Length` or `Temperature`,
   not a bare `f64`.
6. **Tolerances have a name and a reason.** They live in `rumi-core::tolerance`, or in the `tests/tolerances.rs` of a
   crate, each with its unit and a comment that justifies it.
7. **Geometric decisions are exact.** Which side of a plane a point is on, or whether it is inside a sphere, goes
   through `rumi-predicates`. A comparison of rounded numbers will sooner or later tangle a mesh.

Axes, node order, naming and the rest are in [CONVENTIONS.md](CONVENTIONS.md). A few things hold up everything else, so
changing them starts with an issue: that file, the public types of `rumi-core` and `rumi-predicates`, the
[rules in the README](README.md#rules), the workspace's dependencies, `scripts/` and `.github/workflows/`.

## Send a change

1. Fork the repository, make a branch, and keep each pull request to one thing.
2. While you work, check the crates you touched:

   ```bash
   scripts/check.sh --fast
   ```

3. Before you send it, run every check. Some tests solve large meshes, so this takes a while, and one of them needs
   about 6.5 GB of memory:

   ```bash
   scripts/check.sh
   ```

   `the_committed_tier_has_not_regressed` gives the mesher 120 seconds of processor time for each part. For one of them
   an idle Apple M2 Max needs 118, and a busy one needs more. So this test can fail through no fault of yours. If it is
   the only one, say so in the pull request.

4. Open a pull request that says what changed, why, and how you know that it is right. The template you'll see is the
   one that our AI agents fill in, so replace it with your own words.

GitHub runs the same checks on a Mac for every pull request. If it is your first one here, a maintainer has to start
them.

The git hooks refuse two things: a commit that changes code without touching a test, and a commit message that closes an
issue, like "fixes #12". Put that line in the pull request instead.

Under section 5 of the [Apache License](LICENSE), what you contribute is licensed like the rest of rumi. There is
nothing to sign.

## Using AI

AI wrote most of rumi, and we won't ask you to work without it. We ask the same of any contribution, whoever or whatever
typed it:

- **You understand it** and can answer questions about it. You are its author.
- **You say so.** Name the tool in the pull request, or in a `Co-Authored-By` line as our commits do.
- **The rules above bind your tool as well.** Most of all, don't let it fetch or read GPL source, and don't let it
  loosen a test to make it pass.
- **What you say you ran, you ran.** Paste the real output.

[CLAUDE.md](CLAUDE.md) gives an agent the rules and commands of this repository. The workflow it points to, with its
plans, directors and work items, is how our own agents are organized. You don't have to follow it.

## Reading the code

The comments use some shorthand:

| You see | It means |
| -- | -- |
| `ADR-0007` | a decision and its reasons, in [`agent_docs/adr/`](agent_docs/adr) |
| `oracle:` | where a test's expected answer comes from |
| `#123`, `plan #123`, `CR #123` | the issue, plan or change request behind the code |
| `O1`, `R6`, `E4-06`, `row AX` | a goal of a plan, a goal of [the roadmap](agent_docs/roadmap.md), and an item or a row in it |

Each crate has a `README.md` that says what it is for, what its main types are and how to test it. The [layer
diagram](README.md#layer-diagram) shows how the crates fit together. If something is hard to follow, open an issue and
ask: that is a problem with our documentation, and others will have it too.
