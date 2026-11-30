## ADDED Requirements

### Requirement: A composition has its own markers
A composition SHALL hold its own markers; markers of the project SHALL NOT show inside it, and markers set inside it SHALL NOT show in
the project; a deliverable composition SHALL never be counted unused.
Why: the owner, kkt-26.11.29 line 18 (markers of the project shown inside compositions and back); deliverables (G14).

#### Scenario: Markers stay where they were set
- **WHEN** a marker is set in the project at 5 s and one inside a composition at 2 s, and the person enters and leaves the composition
- **THEN** inside, only the composition's marker shows at its 2 s; outside, only the project's at 5 s
- **TEST** t4385 (`src/apps/kt-app/src/layout_tests.rs`)
