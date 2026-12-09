#!/usr/bin/env python3
"""Live scenario fx-graph-outputs 4.1 (the owner's kkt-26.11.29 line 20: "a filter whose components can be chained
on"): a node's parts as outputs, wired by the mouse in the real program. The scene is OURS (R.67): one audio event.

PATH (plugins spec, "A band wired on by mouse"):
1. double click the audio event → its node editor: In → Out on the sound lane;
2. "+ effect…" → type "band" → Band split → a Band split node with two hollow dots under its main one, the bands
   joined back by ONE Sum node before Out (its Foreground the Mid band, its "Input 3" the High one);
3. hover the first hollow dot → the status line names it "Mid";
4. drag from it to the empty space under the graph → the picker opens there → Compressor → a compressor node on the
   Mid wire, the Sum after it reading the compressor; the file has the wire from output 1 of the split;
5. drag the wire off the Sum's "Input 3" to the empty space under the graph → the High band leaves the Sum;
6. drag from the High band's dot onto the Sum's free "Input 3" socket → the Sum reads it again ("more" in the file);
7. hover the wire into Input 3 → its middle is published as the other wires' are;
8. click the Band split node → its Phase row → "Linear (85 ms delay)" → the file holds the linear phase.
9. drag the band view's first crossover line to the right → the low band widens, the file holds the higher crossover.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, geometry, require_tools  # noqa: E402

SEC = 90000


def scene(dest):
    project = {
        "format_version": 1,
        "settings": {"fps": 25, "width": 640, "height": 360, "sample_rate": 48000},
        "media": [{"id": 1, "path": "synth:sine"}],
        "clips": [{
            "id": 1, "link_group": None, "kind": "audio", "lane": 0, "start": 0, "duration": 6 * SEC,
            "source_in": 0, "media": 1, "gain_db": 0.0, "fx": [],
        }],
        "tracks": [{"id": 1, "kind": "video"}, {"id": 2, "kind": "audio"}],
    }
    with open(dest, "w") as f:
        json.dump({"kinetren": 1, "project": project}, f, indent=2)
    return dest


def field(app, name):
    return next((f for f in app.geom().get("fields", []) if f["param"] == name), None)


def chain(text):
    """The audio event's slots in the file: their kinds and their inputs."""
    found = []

    def walk(node):
        if isinstance(node, dict):
            if isinstance(node.get("fx"), list) and node.get("kind") == "audio" and "media" in node:
                found.append((node["fx"], node.get("fx_in") or []))
            for v in node.values():
                walk(v)
        elif isinstance(node, list):
            for v in node:
                walk(v)

    walk(json.loads(text))
    slots, wires = found[0] if found else ([], [])
    return [(s.get("kind"), wires[i] if i < len(wires) else None) for i, s in enumerate(slots)]


def kinds(app):
    return [k for k, _ in chain(app.saved_text())]


def center(app, name):
    f, win = field(app, name), geometry()
    if not f:
        app.expect(False, f"the program published no {name}")
        return None
    return win["x"] + int(f["x"] + f["w"] / 2), win["y"] + int(f["y"] + f["h"] / 2)


def under(app):
    g, win = field(app, "fx.graph"), geometry()
    return (win["x"] + int(g["x"] + g["w"] / 2), win["y"] + int(g["y"] + g["h"] + 14)) if g else None


def pick(app, text, probe):
    app.expect(app.until(lambda: field(app, "fxreg.popup") is not None), "the picker opened")
    app.type_text(text)
    app.until(lambda: field(app, probe) is not None)
    app.click_probe(probe, f"the picker's row {probe}")
    app.wait_gone("fxreg.popup")


def main(out):
    require_tools()
    proj = scene(os.path.join(out, "node_graph_outputs.ktren"))
    with Live("node_graph_outputs", out, project=proj) as app:
        app.resize(1900, 1000)
        # above the level line in the middle of the row (a double click on it resets the level)
        app.double_click(app.x_at(3 * SEC), app.lane_y("audio", 0, frac=0.3))
        app.expect(app.until(lambda: field(app, "fx.graph") is not None), "the audio event's node editor")
        app.step("empty", "double click on the audio event → its node editor, In → Out")

        app.click_probe("fxreg.add", "+ effect…")
        pick(app, "band", "fxreg.tpl.band_split")
        app.expect(app.until(lambda: kinds(app) == ["band_split", "merge"]), "the split came with its bands joined back by one Sum")
        app.expect(app.until(lambda: field(app, "fx.out.0.1") is not None and field(app, "fx.out.0.2") is not None), "the band dots are drawn")
        app.expect(field(app, "fx.out.0.3") is None, "no dot for a band two crossovers do not make")
        app.step("split", "Band split → two hollow dots under its main one, one Sum node before Out")

        app.hover_probe("fx.out.0.1", "the Mid band's dot")
        app.step("mid", "hover the first hollow dot → the status line names the Mid band")

        a, b = center(app, "fx.out.0.1"), under(app)
        if a and b:
            app.drag(a[0], a[1], b[0], b[1])
        pick(app, "compressor", "fxreg.tpl.compressor")
        app.expect(app.until(lambda: "compressor" in kinds(app)), "the compressor landed")
        c = chain(app.saved_text())
        comp = [k for k, _ in c].index("compressor")
        wires = c[comp][1] or {}
        app.expect(wires.get("main") == {"out": [0, 1]}, f"the compressor reads the Mid band: {wires}")
        def reads_comp(i, w):
            # a socket names the compressor by its slot, or by "prev" on the slot right after it
            w = w or {}
            ins = [w.get("main", "prev"), w.get("second")] + list(w.get("more") or [])
            return any(v == {"slot": comp} or (v == "prev" and i == comp + 1) for v in ins)
        app.expect(any(k == "merge" and reads_comp(i, w) for i, (k, w) in enumerate(c)), f"a Sum reads the compressor: {c}")
        app.step("on-band", "a wire from the Mid dot let go under the graph → Compressor on the Mid band, its Sum reads it")

        # the Sum's further input (fx-graph-outputs D9): off, then back on by the mouse
        c = chain(app.saved_text())
        m = [k for k, _ in c].index("merge")
        app.expect((c[m][1] or {}).get("more") == [{"out": [0, 2]}], f"the Sum's Input 3 reads the High band: {c[m]}")
        a, b = center(app, f"fx.more0.{m}"), under(app)
        if a and b:
            app.drag(a[0], a[1], b[0], b[1])
        app.expect(app.until(lambda: not (chain(app.saved_text())[m][1] or {}).get("more")), "the wire came off Input 3")
        app.step("more-off", "the wire dragged off the Sum's Input 3 → the High band leaves the Sum")
        a, b = center(app, "fx.out.0.2"), center(app, f"fx.more0.{m}")
        if a and b:
            app.drag(a[0], a[1], b[0], b[1])
        app.expect(app.until(lambda: (chain(app.saved_text())[m][1] or {}).get("more") == [{"out": [0, 2]}]), "the High band is wired onto Input 3 again")
        app.step("more-on", "a wire from the High dot let go on the Sum's free Input 3 → the Sum reads it again")
        app.hover_probe(f"fx.wire.{m}.more0", "the wire into the Sum's Input 3")
        app.step("more-wire", "hover the wire into Input 3 → it is a wire a node can be dropped on, as the others")

        # the crossover's phase (fx-graph-outputs D10)
        app.click_probe("fx.node.0", "the Band split node")
        app.expect(app.until(lambda: field(app, "fx.phase") is not None), "the Band split's Phase row")
        app.click_probe("fx.phase", "the Phase choice")
        app.expect(app.until(lambda: field(app, "fx.phase.1") is not None), "the Phase list opened")
        app.click_probe("fx.phase.1", "Linear (85 ms delay)")
        def phase():
            c = json.loads(app.saved_text())
            found = []
            def walk(n):
                if isinstance(n, dict):
                    if n.get("kind") == "band_split":
                        found.append(n.get("phase"))
                    for v in n.values():
                        walk(v)
                elif isinstance(n, list):
                    for v in n:
                        walk(v)
            walk(c)
            return found[0] if found else None
        app.expect(app.until(lambda: phase() == "linear"), f"the file holds the linear phase: {phase()}")
        app.step("phase", "the Band split's Phase → Linear (85 ms delay): its bands sum to the input exactly, 85 ms late")

        # the crossover's band view (fx-graph-outputs D5, 4.1): its first line dragged right moves the low crossover
        def crossover():
            c = json.loads(app.saved_text())
            found = []
            def walk(n):
                if isinstance(n, dict):
                    if n.get("kind") == "band_split":
                        found.append(n.get("low_hz", 200.0))
                    for v in n.values():
                        walk(v)
                elif isinstance(n, list):
                    for v in n:
                        walk(v)
            walk(c)
            return found[0] if found else None
        # aimed by the places the view publishes: the pointer comes over the view, then onto its first line
        app.hover_probe("band_graph", "the band view stands under the slot's form")
        app.hover_probe("band_graph.cross.0", "the band view shows its first crossover line")
        before = crossover()
        x, y = center(app, "band_graph.cross.0")
        app.drag(x, y, x + 60, y)
        app.expect(app.until(lambda: (crossover() or 0) > (before or 200.0) * 1.2), f"the dragged line raised the low crossover in the file: {before} → {crossover()}")
        app.step("crossover", "the band view's first line dragged right → the low band widens, the file holds the higher crossover")
    return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out"))
