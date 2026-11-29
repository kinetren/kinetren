## ADDED Requirements

### Requirement: A composition's placements are counted in every version
The count of a composition's placements, its ×N badge, the verb "to the next place" and "Remove unused
reels" SHALL count the placements in the root, in every edit version and in every reel; "to the next
place" reaching a placement in another version SHALL switch to that version; the player, the export and
every offline count SHALL receive a document with the version at the root and no other versions in it.
Why: change `edit-versions` — a composition shared by the extended version and the Short is the link
between them; counted by the root only, it would read ×1 and be removed as unused from the Short.

#### Scenario: A shared composition in two versions
- **WHEN** a composition is placed once in the main version and once in Short; "to the next place" is pressed twice on the main version's instance; the player's project is inspected in Short
- **THEN** the badge reads ×2; the first press switched to Short and selected its instance, the second returned; the player's project holds Short at the root, the composition among the reels and no versions
- **PATH** right click the composition's instance in Main (badge ×2) → "To the next place" → the crumb reads "Short", the instance there is selected → again → back in Main
- **TEST** t4381 (`src/apps/kt-app/src/layout_tests.rs`)
