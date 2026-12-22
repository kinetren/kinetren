# Spec Delta

## ADDED Requirements

### Requirement: A plugin may bring 1D tables, and a pass reads one as a slot
A plugin SHALL declare in `Decl.tables` how many 1D tables it brings (0 — none, as every plugin today).
A `BarrierKernel` of such a plugin SHALL build the table `i` for the passport values as rows of four `f32`,
computed in f64 over the frozen math, and SHALL return one count of rows (1..=`MAX_TABLE`) for one plan; the
same values SHALL give the same rows on every machine. A pass of its GPU graph SHALL read the table `i` as
`Slot::Table(i)`. The registry SHALL refuse a graph that reads a table the declaration does not count and a
plugin that declares a table no pass reads. The host SHALL ask the tables when the plan is built, upload each
as `Rgba32Float`, `L×1`, read by `textureLoad` only, and MUST NOT rebuild a table between two frames of one
plan. A point-wise tap MUST NOT read a table: it reads only its arguments. A plugin with `tables: 0` SHALL
bind as it did before this requirement.
Why: a pass has three textures and eight floats; a grade is a function of each of the 256 codes — and the
same door serves the curves (F-CLR-002) and the LUTs (F-CLR-004).

#### Scenario: The registry refuses a table the declaration does not count
- **WHEN** a plugin declares one table and its graph reads `Slot::Table(1)`; or declares none and reads `Table(0)`; or declares one that no pass reads; or its `table` returns no rows
- **THEN** `register` refuses, naming the slot or the table; the same plugin with `Table(0)` and a row registers
- **TEST** t4907 (`src/libs/kt-plugin-api/tests/barrier_registry.rs`)

#### Scenario: The table is asked when the plan is built and not between its frames
- **WHEN** a chain holds a plugin with one table and its plan renders two frames
- **THEN** the kernel's `table` was asked at the plan's build and not between the two frames; what the pass reads for a row is the `f32` that was uploaded, bit for bit; a table whose bytes did not change is not uploaded again for the next plan
- **TEST** t4908 (`src/libs/kt-gpu/tests/barrier_graph.rs`)
