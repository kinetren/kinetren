#!/usr/bin/env python3
"""The idle scenario on the SYSTEM's sound device (spec-engine C1, found-defects 1176).

Every other live run gives the stand the wall-clock device (`KT_AUDIO_DEVICE=wall`): four parallel stands
opening the user's one sound server waited up to 49 s for an open. So the parallel set no longer touches the real
device, and its pause after a play (the device pauses, cpal's and PipeWire's threads stand) would go unmeasured.
This scenario is idle with `KT_LIVE_REAL_AUDIO=1`; live-check.sh runs it ALONE after the parallel set, never
inside it, so one stand meets the server at a time.
"""
import os
import sys

OWN_PROCESS = True

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
os.environ["KT_LIVE_REAL_AUDIO"] = "1"
import idle  # noqa: E402

if __name__ == "__main__":
    sys.exit(idle.main(sys.argv[1]))
