## ADDED Requirements

### Requirement: A title's frame is named by the font file it is drawn with
A title's identity SHALL be its values and what its family came to on this machine: nothing for the vendored face, a value of
its own for a substitution, the bytes of the file and the face's place in it for a system family. A frame drawn with the
substitute SHALL NOT be shown as the family's once the font is installed. The interface SHALL read no font file or folder
on its own thread.
Why: found-defects 837; kt-text rule 1.

#### Scenario: The key of a face
- **WHEN** the vendored family, an absent one and a system one are asked for
- **THEN** the three keys differ as said, and a family asked once is answered from memory
- **TEST** t3733 (`src/libs/kt-text/src/lib.rs`)

#### Scenario: The identity of a title
- **WHEN** a title's identity is taken with the vendored family and with an absent one
- **THEN** the first is its values alone, as before; the second is not; the source and the renderer agree
- **TEST** t3734 (`src/libs/kt-media/tests/identity.rs`)
