## MODIFIED Requirements

### Requirement: Downloading the pinned FFmpeg build from inside the program (Windows)
On Windows the program SHALL offer the download of FFmpeg with one button. Exactly one
PINNED build is downloaded: `ffmpeg-9.0.2-full_build-shared.7z` from
`https://www.gyan.dev/ffmpeg/builds/packages/`. The archive MUST be checked against the SHA-256 recorded in
the program's sources; the "latest release" link (`ffmpeg-release-full-shared.7z`) MUST NOT
be used. From the archive SHALL be extracted only `bin/*.dll` and the license file, into
`%LOCALAPPDATA%\kinetren\ffmpeg\9.0.2\`. The directory MUST appear only whole: the unpacking
goes into a temporary directory, which is renamed to the final one. The final name's folder MUST NOT be removed or replaced by the program: one that is there when the unpacking ends — it appeared after the window looked, from another copy's download or put there — stays whole, the temporary directory goes, nothing is installed, and the window names the folder and what to do (capability `ui-reach`). A download's temporary files MUST be held by an owner lock from its first byte until the download ends: the program of another copy leaves the files of a download that is alive, however long it stands still, and takes the leftovers of a download that was killed only when that lock is free. The download SHALL start
only by the user's press, after the source and the license (GPLv3, gyan.dev build) are shown,
and runs as a background task with progress and cancellation. Cancellation, a break or a hash mismatch MUST
leave the download directory without traces. After a successful installation the loader rescans the
directories, and the media shown as placeholders are restored by the same path as when a
missing file returns. Nothing is downloaded automatically. A folder left by an EARLIER pin
(`…\ffmpeg\8.1.2\`) MUST keep being searched after the current pin's folder, and MUST NOT be
deleted or replaced by the program: an update of Kinetren does not take away the FFmpeg the person
already downloaded.
Why: the owner's decision (2026-10-22): "item 1 + make it possible to download the gyan.dev
shared build". The version is pinned because a button that could download an unsuitable library
is worse than none: on 2026-10-22 gyan.dev's "latest release" was already FFmpeg 9.0.2, which the
loader did not support then. With FFmpeg 9 supported the owner moved the pin to 9.0.2 (2026-10-26);
the next major again needs a new pin, never the "latest" link. The hash is in our own sources, not in an adjacent `.sha256` from the same
server: a check against the same source proves nothing. We do not distribute
FFmpeg ourselves (neither our own build, nor DLLs in the zip): the user gets the build from its author
under its license.

#### Scenario: Check, unpacking and atomic installation
- **WHEN** the loader receives from a local test server a small 7z archive of the same structure (`<root>/bin/*.dll`, `<root>/LICENSE`, `<root>/bin/ffmpeg.exe`, `<root>/include/…`), first with a wrong hash, then with the right one; then the download is cancelled midway; then the server cuts the connection
- **THEN** with a wrong hash the download directory is empty and the error names the expected and the received hash; with the right one `9.0.2\` appears with only the DLLs and the license (without exe and include), and there are no temporary directories; cancellation and a break leave the download directory empty
- **TEST** t848 (`src/apps/kt-app/src/ffmpeg_setup.rs`)

#### Scenario: An earlier download keeps working after the pin moves
- **WHEN** the Windows plan is built with a download root holding `8.1.2\` (a complete set 8) and no `9.0.2\`; then with both folders complete; then with `9.0.2\` and a non-version entry (`.partial-123`)
- **THEN** in the first case `8.1.2\` is the download candidate and is accepted as FFmpeg 8; in the second `9.0.2\` comes before `8.1.2\` and wins; the partial entry is never a candidate; nothing in the root is removed
- **TEST** t864 (`src/libs/kt-ffmpeg/tests/loader_plan.rs`)

#### Scenario: A folder of the pin's name that appeared meanwhile stays whole
- **WHEN** the folder `<root>/9.0.2/` with a file of its own appears in the download root while the download of the same version runs, and the download ends
- **THEN** that folder is still there with its file; the download root holds no temporary folder and no trace of the attempt; the download answers "kept", not "installed"; and it is so on every system, whether or not a process holds a file of that folder (Windows refuses such a removal, Linux would not)
- **TEST** t4802 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: A download that stands still keeps its files
- **WHEN** two copies of the program download FFmpeg at once and one copy's download stands still for more than ten minutes; then that copy is killed, and a download begins afterwards; then a download of another copy begins a moment before a sweep
- **THEN** while the first copy lives, its archive, its partial folder and its lock file stay, whatever their age; after it is gone the three go together at the next download's sweep; an attempt that began a moment ago loses nothing; this process's own files are never taken; what an earlier Kinetren left, without a lock file, goes by its own age
- **TEST** t4803 (`src/apps/kt-app/src/ffmpeg_setup.rs`)
