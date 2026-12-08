#!/usr/bin/env python3
"""Live scenario save-frame (stage B; F-EXP-011): the frame the preview shows, saved as a picture by the export's own
pass at the size picked — from the preview's menu, from File › Export and by Ctrl+Shift+E — and an existing file is
asked about before it is replaced.

The project is OUR fixture: a 1920×1080 ramp, so all three sizes are offered.

PATH (export "Name and overwrite", ui-reach "the preview menu item, File › Export and the key reach one command"):
1. right click the preview → Save frame as image ▸ Full size (1920×1080) · Half size (960×540) · 1280×720 → Full size →
   the status line "saved … 1920×1080"; the file is a 1920×1080 PNG;
2. again → "already exists … Replace it?" → Choose another name → asked again → Replace → saved;
3. File › Export ▸ Frame as image ▸ Half size → Replace → a 960×540 PNG;
4. Ctrl+Shift+E → the last size (half) → Replace → saved;
5. Save frame as image ▸ Into the bin → a still card → its menu › Sync › By hand → the event reversed → the card's
   mark turns amber → Update the frame → the mark is plain again.
"""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, geometry as app_window, project_with_clips, require_tools  # noqa: E402

SEC = 90000
# the save dialog's file seam is read by the program it starts
OWN_PROCESS = True


def png_size(path):
    """The width and height in a PNG's header, or None while there is none."""
    try:
        with open(path, "rb") as f:
            head = f.read(24)
    except OSError:
        return None
    if len(head) < 24 or head[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    return struct.unpack(">II", head[16:24])


def rss_mb(app):
    """The editor's resident memory in MB (the supervisor's child, or the process itself)."""
    pid = app.proc.pid
    try:
        with open(f"/proc/{pid}/task/{pid}/children") as f:
            kids = f.read().split()
        pid = int(kids[0]) if kids else pid
        with open(f"/proc/{pid}/status") as f:
            for line in f:
                if line.startswith("VmRSS:"):
                    return int(line.split()[1]) // 1024
    except (OSError, ValueError):
        return None
    return None


def main(out):
    require_tools()
    os.makedirs(out, exist_ok=True)
    proj = project_with_clips(os.path.join(out, "save_frame.otio"), [(0.0, 8.0, "synth:Ramp")], width=1920, height=1080)
    cover = os.path.join(out, "cover.png")
    if os.path.exists(cover):
        os.remove(cover)
    os.environ["KT_FILE_PICK"] = cover
    with Live("save_frame", out, project=proj, own_process=True) as app:
        app.click(app.x_at(3 * SEC), app.ruler_y())
        app.wait_playhead(lambda t: abs(t - 3 * SEC) < 3000, "the cursor stands at 3 s")
        cx, cy = app.preview_center()
        app.right_click(cx, cy)
        app.hover_probe("preview.save_frame", "Save frame as image in the preview's menu")
        app.expect(app.has_probe("frame.full") and app.has_probe("frame.half") and app.has_probe("frame.hd"), "three sizes are offered")
        app.step("sizes", "the preview's menu: Save frame as image ▸ Full size (1920×1080), Half size (960×540), 1280×720")
        app.click_probe("frame.full", "Full size")
        app.expect(app.until(lambda: png_size(cover) == (1920, 1080), timeout=120), f"a 1920×1080 PNG was saved: {png_size(cover)}")
        app.step("saved", "the status line: saved kt-…png — 1920×1080")
        # again: the question before anything is written
        first = os.path.getmtime(cover)
        app.right_click(cx, cy)
        app.hover_probe("preview.save_frame")
        app.click_probe("frame.full", "Full size again")
        app.expect(app.until(lambda: app.has_probe("ask.replace", tries=1)), "the existing file is asked about")
        app.step("asked", "the render's question: the file already exists — Replace or Choose another name")
        app.click_probe("ask.other_name", "Choose another name")
        app.expect(app.until(lambda: app.has_probe("ask.replace", tries=1)), "the save step came back (the same name: asked again)")
        app.expect(os.path.getmtime(cover) == first, "nothing was written before Replace")
        app.click_probe("ask.replace", "Replace")
        app.expect(app.until(lambda: os.path.getmtime(cover) != first, timeout=120), "Replace wrote the file")
        # File › Export ▸ Frame as image ▸ Half size
        app.click_probe("menu.file", "File")
        app.hover_probe("file.export", "File › Export")
        app.hover_probe("file.export_frame", "File › Export ▸ Frame as image")
        app.step("file_menu", "File › Export ▸ Frame as image ▸ the same sizes")
        app.click_probe("frame.half", "Half size")
        app.expect(app.until(lambda: app.has_probe("ask.replace", tries=1)), "asked again")
        app.click_probe("ask.replace", "Replace")
        app.expect(app.until(lambda: png_size(cover) == (960, 540), timeout=120), f"a 960×540 PNG: {png_size(cover)}")
        # the key: the last size
        before = os.path.getmtime(cover)
        app.key("ctrl+shift+e")
        app.expect(app.until(lambda: app.has_probe("ask.replace", tries=1)), "Ctrl+Shift+E saves: asked about the file")
        app.click_probe("ask.replace", "Replace")
        app.expect(app.until(lambda: os.path.getmtime(cover) != before and png_size(cover) == (960, 540), timeout=120), "the key saved at the last size")
        app.step("key", "Ctrl+Shift+E: the frame saved again at half size")
        # a running save is said over the preview with its cancel (spec-features' B3); a full-size frame takes long
        # enough on the software device to be stopped — when it is quicker, the step says so and moves on
        app.right_click(cx, cy)
        app.hover_probe("preview.save_frame")
        app.click_probe("frame.full", "Full size")
        app.expect(app.until(lambda: app.has_probe("ask.replace", tries=1)), "asked")
        before = os.path.getmtime(cover)
        app.click_probe("ask.replace", "Replace")
        if app.has_probe("frame.saving", tries=1):
            app.step("saving", "the running save over the preview: saving the frame 00:00:03:00… ✕")
            # the save races the click: the cancel's outcome is t4359b's (a held job); here the strip is seen and goes
            cancel = app._probe_rect("frame.cancel")
            if cancel and app.has_probe("frame.saving", tries=1):
                win = app_window()
                app.click(win["x"] + int(cancel["x"] + cancel["w"] / 2), win["y"] + int(cancel["y"] + cancel["h"] / 2))
            app.expect(app.wait_gone("frame.saving"), "the strip goes when the save ends or is stopped")
        else:
            print("   the full-size save ended before the strip was read: t4359b holds the strip and its cancel")
            app.until(lambda: os.path.getmtime(cover) != before, timeout=120)
        app.has_probe("frame.cancel", tries=1)
        # eight more saves: each one's device is freed when it ends (spec-features' A1)
        start = rss_mb(app)
        for _ in range(8):
            before = os.path.getmtime(cover)
            app.key("ctrl+shift+e")
            app.expect(app.until(lambda: app.has_probe("ask.replace", tries=1)), "asked")
            app.click_probe("ask.replace", "Replace")
            app.expect(app.until(lambda: os.path.getmtime(cover) != before, timeout=120), "saved")
        end = rss_mb(app)
        if start is not None and end is not None:
            print(f"   memory over eight saves: {start} MB → {end} MB")
            app.expect(end - start < 250, f"eight saves keep their memory: {start} MB → {end} MB")
        # into the bin: a still card that remembers its moment (D13)
        frames = os.path.join(os.path.dirname(app.project), os.path.splitext(os.path.basename(app.project))[0] + " frames")
        app.right_click(cx, cy)
        app.hover_probe("preview.save_frame")
        app.click_probe("frame.bin", "Into the bin")
        app.expect(app.until(lambda: app.has_probe("bin.still.card", tries=1), timeout=120), "a still card appears in the bin")
        app.expect(os.path.isdir(frames) and any(n.endswith(".png") for n in os.listdir(frames)), f"the picture lies in {frames}")
        app.step("card", "the still card in the bin; its picture in the project's frames folder")
        card = app._probe_rect("bin.still.card")
        win = app_window()
        def card_menu():
            app.right_click(win["x"] + int(card["x"] + card["w"] / 2), win["y"] + int(card["y"] + card["h"] / 2))
            app.hover_probe("bin.still.sync", "Sync in the card's menu")
        card_menu()
        app.expect(app.has_probe("bin.still.off") and app.has_probe("bin.still.auto"), "Off, By hand, Automatic")
        app.step("sync", "the card's menu: Sync › Off — the frame never changes · By hand · Automatic, at rest")
        app.click_probe("bin.still.hand", "By hand")
        app.expect(app.until(lambda: app.has_probe("bin.still", tries=1)), "the card wears the sync sign")
        # an edit at that moment: the event reversed
        app.right_click(app.x_at(2 * SEC), app.lane_y("video", 0, frac=0.6))
        app.click_probe("tl.reverse", "Reverse")
        app.expect(app.until(lambda: app.has_probe("bin.still.changed", tries=1), timeout=60), "the card is marked changed")
        app.step("changed", "the moment changed: the card's mark turns amber")
        centre = (win["x"] + int(card["x"] + card["w"] / 2), win["y"] + int(card["y"] + card["h"] * 0.6))
        old_px = app.pixel(*centre)
        app.right_click(win["x"] + int(card["x"] + card["w"] / 2), win["y"] + int(card["y"] + card["h"] / 2))
        app.click_probe("bin.still.update", "Update the frame")
        app.expect(app.wait_gone("bin.still.changed", timeout=120), "Update the frame took the mark away")
        # the card shows the NEW picture (spec-features' C3): its thumbnail follows the new file, so its centre is the
        # preview's colour at the same moment — merely "another pixel" also passed an empty, dark card
        want = app.pixel(cx, cy)
        near = lambda a, b: all(abs(int(x) - int(y)) <= 40 for x, y in zip(a[:3], b[:3]))
        matched = app.until(lambda: near(app.pixel(*centre), want), timeout=60)
        got = app.pixel(*centre)
        app.expect(matched, f"the card's centre {got} matches the preview's {want} (it was {old_px})" if matched
                   else f"the card's centre is {got}, not the preview's {want} (it was {old_px})")
        app.step("updated", "Update the frame: the card shows the new frame, the mark is plain again")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "."))
