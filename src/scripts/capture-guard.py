#!/usr/bin/env python3
"""The process-trace guard (found-defects 1022, spec-engine's N1).

`kt_time::trace::testing::capture` takes the WHOLE process's records for its window, and `cargo test` runs a binary's
tests as threads of one process. A test that calls it either begins with `own_process!` (kt-app's `alone.rs`) or is in
ALLOWED below with the reason it cannot catch a neighbour's records (it finds its records by its own id, cause or name,
or it only asks that a record of its own is present).

    python3 src/scripts/capture-guard.py --check [--root DIR]

Red names each test that calls `capture(` with neither, with its file.
"""
import argparse
import pathlib
import re
import sys

# test name -> why it is safe in a shared process
ALLOWED = {
    # its records are found by its own id, cause or name
    "t2144_a_frame_is_joined_to_the_decode_it_waited_for": "the frame's own cause",
    "t2145_a_kept_moment_needs_no_history": "the frame's own cause",
    "t2978_a_kept_moment_is_read_back_without_its_history": "the frame's own cause",
    "t2432_a_loop_is_computed_to_its_end": "its walk's own id",
    "t3357_a_kept_moment_on_the_bytes_path_needs_no_history": "the frame's own cause",
    "t2792_an_export_writes_its_stages_into_the_trace": "its export's own id",
    "t2951_a_stuck_exit_is_forced_and_named": "its waits by name",
    "t3609_a_disk_call_of_the_close_is_bounded_and_named": "its calls by name",
    "t3610_the_hook_waits_after_the_close_began_and_under_the_watcher": "its hook by name",
    "t2255_the_compute_host_admits_the_frame_on_screen_first": "its jobs' own ids",
    "t2295_a_refused_growth_is_learned": "its device's own id",
    "t2277_a_compile_is_a_record": "its kernel's own id",
    "t3811_the_trace_names_the_path": "its file by name",
    "t2234_every_job_and_pause_is_traced": "its lanes by name",
    "t2950_a_close_wait_is_bounded_and_recorded": "its waits by name",
    "t4805_a_refused_removal_is_said_in_the_trace": "its folder by name, under an aux only its own staged refusal records",
    # it only asks that a record of its own is present
    "t4100_the_checkbox_turns_card_decoding_off_and_on": "presence only",
    "t3841_trace_cache_names_each_cache_of_the_folder": "presence only",
    "t2952_a_closing_decoder_stops_between_chunks": "presence only",
    "t4144_a_source_that_answers_late_is_prepared": "presence only",
    "t3635_a_mosh_moment_with_a_slow_history_is_prepared": "presence only",
    "t3251_a_wait_past_the_threshold_is_a_record_that_names_it": "presence only",
    "t2510_the_calibration_is_admitted_on_the_ring": "presence only",
    "t2435_a_cold_walk_is_cut_by_what_its_first_pieces_measured": "presence only",
    "t3641_the_closing_vote_holds_visible_and_frees_background": "presence only",
    # kt-time's memory tests: their records come only from each other, serialized by `SERIAL`
    "t2291_a_higher_want_takes_back_the_lowest_first_and_only_a_change_acts": "kt-time SERIAL",
    "t2395_a_memory_sample_writes_only_what_moved": "kt-time SERIAL",
}

TEST = re.compile(r"#\[test\]\s*\n(?:\s*#\[[^\]]*\]\s*\n)*\s*(?:pub\s+)?fn\s+(\w+)\s*\(")


def offenders(root: pathlib.Path):
    out = []
    for f in sorted(root.rglob("*.rs")):
        if "target" in f.parts or "capture-guard" in f.name:
            continue
        text = f.read_text(errors="replace")
        if "capture(" not in text:
            continue
        starts = [(m.start(), m.end(), m.group(1)) for m in TEST.finditer(text)]
        for i, (_, end, name) in enumerate(starts):
            body = text[end : starts[i + 1][0] if i + 1 < len(starts) else len(text)]
            if "testing::capture(" not in body and not re.search(r"\bcapture\(\|\|", body):
                continue
            if "own_process!" in body or name in ALLOWED:
                continue
            out.append((f.relative_to(root), name))
    return out


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--root", default=str(pathlib.Path(__file__).resolve().parents[1]))
    a = ap.parse_args(argv)
    bad = offenders(pathlib.Path(a.root))
    if bad:
        print("tests that read the process's trace in a shared process (found-defects 1022): begin them with")
        print("`own_process!` or, when they filter to their own records, add them to ALLOWED with the reason:")
        for f, n in bad:
            print(f"  {f}: {n}")
        return 1
    print(f"capture guard: every test that reads the process's trace runs alone or names why it may not ({len(ALLOWED)} allowed)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
