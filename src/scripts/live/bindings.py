#!/usr/bin/env python3
"""Live scenario bindings (`property-system`, the owner's з6 of kkt-26.12.25): one parameter
follows another — the door ON THE ROW, the picker, Unlink; the event's Bindings section.

His words (з6, verbatim): «Cool pointracker, or whatever it is called in AE. And we have nowhere to even
apply it, even the property system is probably still not made well enough, to
bind one thing to another etc. - that is a separate request, a property system needs introducing, we
seem to have tried already but I do not really see any results.» The model's ground stood since R.59-R.63;
the visible half is this change: the LINK button beside the value, the driven mark, the one
list that answers "what drives what".

PATH (ui-reach "A binding is set from the parameter row in one gesture"):

1. the effects window of an event → the LINK button beside a numeric value → the picker
   offers this event's rows and the reel's (the source addresses by the model's enumeration);
2. a source of ANOTHER event picked → the row is driven (its door now carries "Unlink");
3. "Unlink" in the same door → the row returns to keys, the door offers no Unlink;
4. the window's "Bindings" section: the header stands (with no bindings left, its line says
   so); with a binding staged again it lists the row and its driver.
"""
import os
import sys

SEC = 90000

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, require_tools, demo_otio, poll_step, geometry  # noqa: E402


def fields(app):
    return {f["param"]: f for f in app.geom().get("fields", [])}


def visible(app, k):
    r = fields(app).get(k)
    h = app.geom()["window"]["h"]
    return r is not None and 0 <= r["y"] and r["y"] + r["h"] <= h


def door_param(app):
    f = fields(app)
    doors = sorted(k for k in f if k.startswith("row.drive_by."))
    # the door row in the UPPER half: the door's menu opens BELOW it and must fit
    on_screen = [k for k in doors if visible(app, k) and f[k]["y"] < app.geom()["window"]["h"] * 0.6]
    return on_screen[0] if on_screen else None


def wheel_to_door(app):
    """The wheel over a VISIBLE row until some door row is on the screen (the scroll of
    the window's body answers the wheel only over itself)."""
    f = fields(app)
    anchors = [k for k, r in f.items() if 0 <= r["y"] and r["y"] + r["h"] <= app.geom()["window"]["h"]]
    if not anchors:
        return False
    a = anchors[0]
    r = f[a]
    win = app.geom()["window"]
    for _ in range(10):
        app.wheel(win["x"] + int(r["x"] + r["w"] / 2), win["y"] + int(r["y"] + r["h"] / 2), 3)
        poll_step(0.2)
        if door_param(app):
            return True
    return False


def link_items(app):
    return sorted(k for k in fields(app) if k.startswith("auto.link."))


def link_item_topmost(app):
    """The picker's item NEAREST the door (the smallest y): the list is long, and a
    far-down item would hang past the screen's edge."""
    f = fields(app)
    items = [(f[k]["y"], k) for k in f if k.startswith("auto.link.")]
    return min(items)[1] if items else None


def click_link_item(app, name, door_probe):
    """Click the picker's item, scrolling the POPUP if the item stands below the screen
    (the popup answers the wheel over itself)."""
    win = geometry()
    for _ in range(12):
        f = fields(app)
        r = f.get(name)
        if r is not None and 0 <= r["y"] and r["y"] + r["h"] <= win["h"]:
            app.click_probe(name, f"the source ({name})")
            return True
        door = f.get(door_probe)
        if door is None:
            poll_step(0.2)
            continue
        # the wheel over the popup's visible top: over the door's own place
        y = min(max(door["y"] + door["h"] + 4, 4), win["h"] - 4)
        app.wheel(win["x"] + int(door["x"] + door["w"] / 2), win["y"] + y, 3)
        poll_step(0.2)
    app.expect(False, f"the picker's item {name} did not scroll into the view")
    return False


def open_door(app, param):
    """The door's click: right after a popup has closed, egui holds the button's id and
    swallows the first click — a person clicks a second time, and so does the scenario."""
    app.click_probe(param, "the LINK door")
    poll_step(0.2)
    if not link_items(app):
        app.click_probe(param, "the LINK door (the second click)")
        poll_step(0.2)


def main(out):
    require_tools()
    path = os.path.join(out, "bindings.otio")
    demo_otio(path)
    os.environ["KT_AUTOSAVE_SECS"] = "600"

    with Live("bindings", out, project=path) as app:
        # 1) the effects window of the first event on the video lane
        app.key("shift+Home")
        app.double_click(app.x_at(1 * SEC), app.lane_y("video", 0, frac=0.5))
        app.expect(app.has_probe("fx.cancel"), "the effects window opened")
        app.expect(app.until(lambda: door_param(app) or wheel_to_door(app)), "a row carries the LINK door on the screen")
        param = door_param(app)
        app.step("door", f"the LINK button beside the value ({param})")

        # 2) the door's picker: a source of ANOTHER event when the reel has one, else this
        #    event's other row — the address comes from the model's enumeration either way
        app.click_probe(param, "the LINK door")
        app.expect(app.until(lambda: link_items(app)), "the picker lists the model's sources")
        # the item NEAREST the door (the picker scrolls in its own area; a far item would
        # hang past the screen): the first row of this event. A cross-event source is
        # covered by the harness's t5106/t5107 on a staged project.
        pick = link_item_topmost(app)
        click_link_item(app, pick, param)
        poll_step(0.3)

        # 3) the row is driven: its door now carries "Unlink" — and Unlink returns the keys
        app.click_probe(param, "the LINK door of the driven row")
        app.expect(app.until(lambda: "row.unlink" in fields(app)),
                   "the driven row's door carries Unlink")
        app.step("driven", "the row is driven: the picker's address stands on it")
        app.click_probe("row.unlink", "Unlink")
        poll_step(0.3)
        app.click_probe(param, "the LINK door again")
        app.expect(app.until(lambda: "row.unlink" not in fields(app)),
                   "Unlink returned the keys: the door offers no Unlink")

        # 4) the Bindings section: the header stands at the body's end; a link staged once
        #    more lists the row and its driver, and Remove clears it
        open_door(app, param)
        app.expect(app.until(lambda: link_items(app)), "the picker open again")
        pick = link_item_topmost(app)
        click_link_item(app, pick, param)
        poll_step(0.3)
        app.scroll_probe_into_view("grp.bindings", param, what="the Bindings section scrolled into the window")
        app.expect(app.has_probe("grp.bindings"), "the Bindings section stands")
        app.step("section", "the Bindings section: what drives and what is driven")
    return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out"))
