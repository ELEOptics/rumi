# ADR-0028: STEP parser: depend on a crate, fork it, or write an own Part 21 reader

Status: accepted (option 5; the user on [#868], 2026-10-16)
Date: 2026-10-16

Plan: [#834] (row P, "STEP reader"), milestone M2; roadmap item E1-03. Builds on ADR-0002 (clean room), ADR-0003 (its
clause "`rumi-step` on `ruststep`" is what this decides), ADR-0009 (typed units) and ADR-0013 (a ported file keeps its
notice). Decided by the user on the E3-06 spec escalation (issue [#839]), together with the spec. The kill criterion P / R5
(`agent_docs/roadmap.md`) is checked below.

## Context

`rumi-step` must turn a STEP file into `rumi-brep` entities that pass the checkers, for the seven fixtures in
`fixtures/step/` (six `AUTOMOTIVE_DESIGN` AP214 files written by OCCT, one AP242 file, the Cooke triplet). ADR-0003
assumed `ruststep` would carry the parsing. `10-solver-options.md` already doubted that: `ruststep` ships generated
AP201 and AP203 modules only, calls itself experimental, and last pushed in 2025-03. Four new Part 21 crates appeared
in 2026. This ADR measures what each path does on the seven files and recommends one. Measured 2026-10-16 on
macOS arm64, release builds, in `/tmp` (nothing in the tree, nothing added to `Cargo.toml`).

### The fixtures' entity taxonomy

Counted by a 15-line script over each DATA section (instances, of which complex = `#n=( ... )`). Every complex
instance is a representation context (`GEOMETRIC_REPRESENTATION_CONTEXT` with `GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT` and
`GLOBAL_UNIT_ASSIGNED_CONTEXT`, or with `PARAMETRIC_REPRESENTATION_CONTEXT` for each `PCURVE`'s 2D space) or a unit
(`LENGTH_UNIT`, `PLANE_ANGLE_UNIT`, `SOLID_ANGLE_UNIT` with `NAMED_UNIT` and `SI_UNIT`): the Cooke's 180 are 45 of
each of four shapes. No complex instance carries geometry.

| File | Schema | Instances | Complex | Geometry beyond `LINE`, `CARTESIAN_POINT`, `DIRECTION`, `VECTOR`, `AXIS2_PLACEMENT_3D` | Topology | Assembly |
| -- | -- | -- | -- | -- | -- | -- |
| bar | AP214 | 350 | 28 | `PLANE` 6 | 1 solid, 6 `ADVANCED_FACE`, 12 `EDGE_CURVE`, 12 `SURFACE_CURVE`, 24 `PCURVE` | none |
| two_slab | AP214 | 726 | 62 | `PLANE` 12 | 2 solids, 12 faces, 24 edges, 48 `PCURVE` | `NEXT_ASSEMBLY_USAGE_OCCURRENCE` 2, `ITEM_DEFINED_TRANSFORMATION` 2 |
| cutters, overlap3 | AP214 | 1079 each | 91 | `PLANE` 18 | 3 solids, 18 faces, 36 edges, 72 `PCURVE` | NAUO 3, IDT 3 |
| sphere | AP214 | 32 | 4 | `SPHERICAL_SURFACE` 1 | 1 face on a `VERTEX_LOOP`, no edge | none |
| triplet | AP214 | 1293 | 102 | `PLANE` 10, `CYLINDRICAL_SURFACE` 10, `SPHERICAL_SURFACE` 6, `CIRCLE` 49, `AXIS2_PLACEMENT_2D` 20 | 4 solids, 26 faces, 39 edges, 78 `PCURVE`, 16 `SEAM_CURVE`, 23 `SURFACE_CURVE` | NAUO 4, IDT 4 |
| Cooke | AP242 | 7312 | 180 | `PLANE` 9, `CYLINDRICAL_SURFACE` 8, `CONICAL_SURFACE` 1, `B_SPLINE_SURFACE_WITH_KNOTS` 8, `CIRCLE` 16, `B_SPLINE_CURVE_WITH_KNOTS` 6, `TRIMMED_CURVE` 279 | 5 solids, 26 faces, 22 edges, no `PCURVE` none: 45 `SHAPE_REPRESENTATION_RELATIONSHIP`, and no NAUO, no `CONTEXT_DEPENDENT_SHAPE_REPRESENTATION`, no `ITEM_DEFINED_TRANSFORMATION`, no `REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION` |

Union of what the reader must decode for the geometry and topology of these files: about 40 entity names (the table's
rows plus `VERTEX_POINT`, `VERTEX_LOOP`, `EDGE_LOOP`, `FACE_BOUND`, `ORIENTED_EDGE`, `CLOSED_SHELL`,
`MANIFOLD_SOLID_BREP`, `ADVANCED_BREP_SHAPE_REPRESENTATION`, the product chain, the unit complexes). The product and
presentation entities of the Cooke (563 `STYLED_ITEM`, 558 `CURVE_STYLE`, 282 `COLOUR_RGB`, 279 `LINE` as
wireframe) need no decoding beyond being skipped.

### What each path does on the seven files

"Reads" below means the call returned `Ok` on all seven; the typed row says what came out.

| Path | Version, licence, size | Part 21 syntax on all 7 | Typed access on all 7 | Cost |
| -- | -- | -- | -- | -- |
| `ruststep` as shipped | 0.4.0, Apache-2.0, last release 2024-09, last push 2025-03 | Yes: 32 to 7312 instances, 0.1 ms to 42 ms | **No.** The shipped `ap203::config_control_design` tables fail on every file: `invalid type: string "international standard", expected LABEL` on the six AP214 files (the `APPLICATION_PROTOCOL_DEFINITION` shape differs from AP203's) and `invalid length 4, expected CONICAL_SURFACE` on the Cooke. No AP214 or AP242 module ships | `nom` 7, `serde`, derive macros |
| `espr` 0.4.0 over ruststep's AP214 EXPRESS (`schemas/APs/10303-214-aim-long.exp`) | Apache-2.0 | n/a | **Does not parse.** `esprc --check` stops at the first `WHERE` rule that uses the group qualifier `i\compound_representation_item.item_element` (ISO 10303-11); 231 entities incl. `advanced_face` use it, so no entity can be skipped. The same error on `214`, `214-short`, `214e2` and `214e3`. With every `WHERE` clause stripped (ruststep ignores rules anyway) it parses; `esprc` then ran for more than five CPU minutes and 410 MB without finishing (killed at 5.5 CPU minutes) the AP214 generation (AP203, 204 KB of EXPRESS, takes 0.05 s and yields 334 KB of Rust) | Patch `espr`'s parser or strip rules; a generated module of unknown size to compile; the Cooke (AP242) has no EXPRESS in the repo at all |
| `step-p21` | 0.1.1, Apache-2.0, a 2026 fork of ruststep that fixes `''` escapes and empty aggregates | Yes, same counts, same times | **No typed layer in the crate**: `src/ap203.rs` is in the package but `lib.rs` does not declare it | Same as ruststep; one maintainer |
| `stepperoni` | 0.1.0, MIT OR Apache-2.0, 1207 lines, one dependency (`thiserror`) | Yes: all 7, 0.05 ms to 11 ms; `CARTESIAN_POINT` counts equal the taxonomy's (51, 154, 154, 3, 177, 103, 2209) | n/a: a pure Part 21 entity graph; complex instances arrive as the first part's name plus `Typed` values | Entity decoding is ours |
| `step-io` | 0.2.5, MIT OR Apache-2.0, `logos` only, 210 kLoC of which about 8 MB generated | Yes | **Yes**: 0 dropped, 0 normalised on all 7; per-arena counts equal the taxonomy (`PCURVE` 24/48/72/72/78, `SEAM_CURVE` 16, `VERTEX_LOOP` 1, `CONICAL_SURFACE` 1, `B_SPLINE_SURFACE_WITH_KNOTS` 8, `ITEM_DEFINED_TRANSFORMATION` 2/3/3/4); `scene()` finds 1/2/3/3/1/4/5 solids and 6/12/18/18/1/26/26 faces, the same as the oracle's per-volume counts | Cold build 12 s debug, 58 s release; README: "Experimental, expect breaking API changes at any time"; "heals non-standard input", dropping what it cannot fix with a reason |
| `cadmpeg-codec-step` | 0.6.1, Apache-2.0, rustc 1.88, `cadmpeg-ir` and `-core`, `zip`, `serde_json` | Yes | Bodies 1/2/3/3/1/4/5, with 45 warnings on the Cooke (`PRODUCT_DEFINITION ... no committed topology body`) | Decodes into the `cadmpeg-ir` model, so rumi would map from a second IR it does not own; coordinates already normalised to mm |
| An own Part 21 reader plus typed mapping | rumi code | by construction | by construction: only the coverage table's entities, everything else `Error::Unsupported { entity, id }` | below |

### Size of the own reader

`stepperoni`, which is the same job (lexer, entity graph with ids, strings, enums, `$`, `*`, lists, complex
instances), is 554 + 547 + 106 = 1207 lines with its tests. `step-io`'s own `parser/` is 2825 lines including header and
schema detection. Part 21 grammar (ISO 10303-21 clause 5 to 7) is small and closed. The typed mapping for the 40
entities is the part E3-06 has to write against any option: with `step-io` it reads arenas instead of parameter
lists, so it saves the parameter decoding (about 15 lines per entity, so about 600) and costs a model whose types
rumi does not control. Estimate for the own path: `part21.rs` 600 to 900 lines and the 40 decoders 600 to 800, inside
the one item [#842] plus the three geometry items already planned.

## Options

1. **Depend on `ruststep`** (ADR-0003's premise). Rejected by measurement: typed access fails on 7 of 7 files, the
   EXPRESS compiler does not parse AP214, and the crate has no maintainer activity. Using only its generic parser
   works, but then it is a Part 21 reader we do not control, on `nom` 7 and `serde`.
2. **Generate an AP214 and AP242 module with `espr`** (fork `espr`). Needs parser changes for `\` qualifiers (or
   stripped rules), an AP242 EXPRESS the repo does not hold, a generation step that did not finish in five CPU
   minutes, and a generated module to compile. Largest cost, smallest control.
3. **Depend on `step-io`** (read its arenas, or its `scene()`). The only crate that reads all seven with matching
   counts and zero drops today. Against: it is a 0.2.x by one author, released in 2026, "expect breaking API changes", its
   healing normalises input before rumi sees it (rumi wants to name an unsupported entity and never return a partial
   model), 8 MB of generated source, and every rumi-brep mapping would be written against its types. A pin is the
   user's decision.
4. **Depend on `stepperoni`** for Part 21 only, decode entities ourselves. Smallest dependency (one crate, 1207 lines,
   dual licensed), reads all seven. Against: 0.1.0, 2026, no track record; complex instances come back as nested
   `Typed` values we would re-shape; a fork of 1200 lines is the same size as writing it.
5. **Own Part 21 reader, no dependency (recommended).** `rumi-step/src/part21.rs`, written from ISO 10303-21's grammar,
   tested on the seven files (instance counts equal the taxonomy) and on the grammar's corner cases (`''` in strings,
   `\X2\` escapes, empty aggregates, complex instances, `*`, `$`, typed parameters, comments). Typed mapping by a
   `match` on the entity name, as the plan's [#843] already assumes.

## Decision

Option 5, accepted by the user on [#868]. Write the Part 21 reader in `rumi-step` (`part21.rs`, one module, so a later switch to option 4
or 3 changes one file), and map the coverage table's entities to `rumi-brep` by hand. No dependency is added;
`ruststep = "*"` leaves `[workspace.dependencies]` in [#842]. ADR-0003's clause "`rumi-step` on `ruststep`" is
superseded by this ADR in part when it is accepted (the ADR text is the user's to edit; this ADR does not touch it).

Why: the Part 21 syntax is small and closed, the typed mapping is the same work under every option, and the
measurements show that the crates which would remove the typed work either do not exist for AP214 and AP242 (options
1 and 2) or are weeks old with the healing and breaking-change properties above (options 3 and 4). Four Part 21 crates
appeared in 2026 and the one rumi assumed stopped in 2025: a parser that can disappear belongs behind a module we
own. The clean-room invariant is met trivially (grammar from the standard, no source read for the decision beyond the
permissive crates measured here, all Apache-2.0 or MIT).

If the user prefers a dependency, option 4 is the one to pin (`stepperoni = "=0.1.0"`, behind `part21.rs`); option 3 is
the one to pick only if E3-06's coverage table grows beyond the subset (PMI, presentation, tessellation).

Kill criterion P / R5: **does not fire.** Three paths read the seven fixtures (own, `stepperoni`, `step-io`), and the
own path fits the plan's cap: [#842] (reader), [#843], [#844] to [#847] (geometry, topology, the analytic fixtures) are already
the plan's items. The escalation therefore needs no `stop` option.

## Consequences

- No new dependency and no pin; `Cargo.lock` is unchanged by the parser.
- E3-06's spec ([#839]) has to give the Part 21 subset it accepts (encodings: `\X\`, `\X2\`, `\S\`, apostrophe
  doubling; no external references, no `ANCHOR`, no `REFERENCE` section) and the coverage table; both are bounded by
  the seven files' taxonomy above.
- `06-licenses.md`: ruststep is Apache-2.0 only and "do not depend" (this ADR); foxtrot is MIT OR Apache-2.0, read and
  port; truck stays Apache-2.0 but `truck-stepio` is a reading reference only, not a dependency. The believed "Last
  verified" line stays: the other rows are still from memory.
- `README.md`'s layer diagram reads "(own Part 21 reader, ADR-0028)" instead of "(on `ruststep`)".
- Harder: we own the grammar's corner cases. The CAD exports outside the seven files (Onshape, SolidWorks, CATIA) will
  find them. Mitigation: a reader that fails with the byte offset and the instance id, never a partial model, and
  `step-io` and `cadmpeg-codec-step` as throwaway cross-checks on new files (outside the tree, as measured here).
- Revisit when a Part 21 or STEP crate has a year of releases and covers AP214 and AP242 geometry and topology with
  typed access, or when a corpus file is read by `step-io` and not by us in a way that costs more than a day.

## Method and what was not done

- Probes: a throwaway cargo project in `/tmp` with each crate at the version above and one binary per crate; the
  `ruststep` repository cloned to `/tmp` to build `esprc`. Nothing was added to the tree. Timings are from one run on
  an M-series Mac and are indicative.
- `espr` over AP214 was timeboxed at five CPU minutes and not finished; whether it would finish, and whether the
  generated module would parse the six AP214 files, is therefore unmeasured. The parse failure on the `\` qualifier
  and the typed failure of the shipped AP203 module are measured.
- Neither `step-io` nor `cadmpeg-codec-step` was checked beyond solid, face and arena counts. Their geometry was not
  compared with the oracle summaries.

[#834]: https://github.com/ELEOptics/rumi/issues/834
[#839]: https://github.com/ELEOptics/rumi/issues/839
[#842]: https://github.com/ELEOptics/rumi/issues/842
[#843]: https://github.com/ELEOptics/rumi/issues/843
[#844]: https://github.com/ELEOptics/rumi/issues/844
[#847]: https://github.com/ELEOptics/rumi/issues/847
[#868]: https://github.com/ELEOptics/rumi/issues/868
