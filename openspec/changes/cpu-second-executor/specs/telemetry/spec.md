## ADDED Requirements

### Requirement: A measurement names the adapter it asks for
`kt-cli pass-cost` and `kt-cli export` SHALL take `--adapter software|card`: the machine's software adapter, or its first adapter that is not one, for the passes and for the compute host alike. The output SHALL name the
adapter that ran. A machine without the kind asked SHALL refuse with its name and write no file. Without the flag the devices are chosen as before.
Why: whether the processor can be a second executor (kkt-26.11.17 S6) is a ratio of two devices of one machine, and a ratio whose sides are chosen by an environment variable is not said anywhere.

#### Scenario: The kind asked is the kind that runs, or a refusal
- **WHEN** an export of the demo project and a pass-cost are asked of the software adapter and of a card, on a machine that has one or both
- **THEN** each that runs names an adapter of the kind asked and the export's frames are as many as announced; each kind the machine lacks is refused by name with a failing status and no output file
- **TEST** t4173 (`src/apps/kt-cli/tests/cli.rs`)
