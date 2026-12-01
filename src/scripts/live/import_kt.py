#!/usr/bin/env python3
"""Live scenario project-extension-ktren: a `.kt` project of an earlier build comes in through the import door.

The owner, 2026-11-07: ".ktren breaking change"; kkt-26.11.30 G10: in the nearest release. `.kt` is Kotlin's glob,
so the project file is `.ktren`, and a `.kt` opens through File › Import older Kinetren project….

PATH (project-format "A `.kt` is refused by Open and named by the door"):
1. the program starts with `old.kt` → Open refuses it, the notice names the import item, no event on the timeline;
2. File → Import older Kinetren project… → `old.kt` (the dialog's answer is `KT_FILE_PICK` in the virtual screen)
   → the timeline has its event, the document is unnamed and edited (asterisk);
3. Ctrl+S → the save dialog answered with the old name → it is written as `old.ktren` beside it, `old.kt` is as it was.
"""
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import KT_CLI, Live, project_with_clips, require_tools  # noqa: E402

OWN_PROCESS = True


def main(out):
    require_tools()
    os.makedirs(out, exist_ok=True)
    otio = project_with_clips(os.path.join(out, "import_kt.otio"), [(0.0, 3.0, "synth:Ramp")])
    old = os.path.join(out, "old.kt")
    # a project file of the former name: kt-cli writes the format by content, whatever the name
    subprocess.run([KT_CLI, "import", otio, old, "--force"], check=True, capture_output=True)
    with open(old, "rb") as f:
        before = f.read()
    new = os.path.join(out, "old.ktren")
    if os.path.exists(new):
        os.remove(new)
    os.environ["KT_AUTOSAVE_SECS"] = "600"
    os.environ["KT_FILE_PICK"] = old
    try:
        with Live("import_kt", out, project=old, raw=True) as app:
            app.settle()
            g = app.geom()
            app.expect(len(g.get("clips", [])) == 0, "Open did not take the .kt")
            notes = g.get("notices", [])
            app.expect(any("Import older" in n for n in notes), f"the notice names the import item: {notes}")
            app.step("open-refused", "the .kt refused by Open, the notice names File → Import older Kinetren project…")

            app.click_probe("menu.file", "the File menu")
            app.click_probe("file.import_older", "Import older Kinetren project…")
            ok = app.until(lambda: len(app.geom().get("clips", [])) == 1, timeout=30.0)
            app.expect(ok, "the import put the event on the timeline")
            g = app.geom()
            app.expect(bool(g.get("dirty")), "the imported document is marked edited")
            app.step("imported", "the .kt imported: its event on the timeline, the title unnamed with an asterisk")

            # the seam answers `old.kt` again, as a person who picks the old name would: it is saved as old.ktren
            app.key("ctrl+s")
            app.expect(app.until(lambda: os.path.exists(new), timeout=30.0), "Ctrl+S wrote old.ktren beside it")
            app.step("saved", "Ctrl+S: the project saved as old.ktren beside the old file")
            with open(old, "rb") as f:
                app.expect(f.read() == before, "the .kt is as it was")
            return app.done()
    finally:
        os.environ.pop("KT_FILE_PICK", None)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/import_kt"))
