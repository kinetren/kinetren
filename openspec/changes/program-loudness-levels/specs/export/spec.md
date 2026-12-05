## ADDED Requirements

### Requirement: A render may normalize its own loudness
A render preset SHALL hold a normalization: off, the project's target, or a target and a ceiling of its own. When on, the
render SHALL measure the mix of the range it renders after the program stage, apply a gain and the true-peak limiter after
the program stage, and report the gain and what the limiter took; the project SHALL NOT be changed. Off SHALL render byte
for byte as before; on SHALL be deterministic.
Why: Premiere and Media Encoder's export step, Resolve's Deliver step (F-AUD-015): one project delivered at two norms
without an edit between the renders. program-loudness-levels D8.

#### Scenario: Two norms from one project
- **WHEN** the golden project renders with normalization off, then twice with the project target −14 / −1 dBTP, then a region with a custom −23 / −2 dBTP
- **THEN** off equals the golden bytes; the −14 renders measure −14.0 ±0.2 LUFS with the true peak at or under −1 dBTP and are byte-equal; the region measures −23.0 ±0.2 over its region; the report names the gain and the limiter; the project is unchanged
- **TEST** t4425 (`src/libs/kt-engine/tests/program_loudness.rs`)
