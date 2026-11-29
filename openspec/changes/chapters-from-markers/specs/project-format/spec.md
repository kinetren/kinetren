## ADDED Requirements

### Requirement: A chapter marker raises the file by content
A project with a chapter marker SHALL be written with the next free project file version; a project without one
SHALL be written byte for byte as before; an older build SHALL refuse the newer file naming its version. The OTIO
export SHALL write the flag only in the marker's `metadata["kt"]`, merged with the metadata the marker already
keeps, and the import SHALL read it back.
Why: the R.70 format rules — an older build would drop the flag on its next save; OTIO has no chapter notion.

#### Scenario: Version by content and the OTIO door
- **WHEN** projects without chapter markers and with one are saved, read back, and exported to OTIO and imported again; the newer file is opened by a reader of the former highest version
- **THEN** the first keeps its version and bytes; the second carries the new version and round-trips exactly; the older reader refuses naming the version; the OTIO marker holds `"chapter": true` in `metadata["kt"]` beside its foreign metadata, and the import restores the chapter
- **TEST** t4365 (`src/libs/kt-model/tests/project_file.rs`), t4366 (`src/libs/kt-otio/tests/chapters.rs`)
