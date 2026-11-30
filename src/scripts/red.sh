#!/usr/bin/env bash
# Keep a red test run's evidence (rest-is-said D5): nextest's junit of the last run is copied to
# target/reds/<date>-<commit>.xml, which no later run overwrites, and each failed test's last assertion is printed.
# Run it after a red run, BEFORE a rerun. KT_TARGET names another target directory (a test's), KT_NEXTEST_PROFILE
# another profile (`make test-stretch` runs `stretch`).
set -euo pipefail
cd "$(dirname "$0")/.."
target="${KT_TARGET:-target}"
junit="$target/nextest/${KT_NEXTEST_PROFILE:-default}/junit.xml"
[ -f "$junit" ] || { echo "red.sh: no $junit (was the run nextest's?)" >&2; exit 1; }
commit="$(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
mkdir -p "$target/reds"
copy="$target/reds/$(date +%Y%m%d-%H%M%S)-$commit.xml"
cp "$junit" "$copy"
echo "red.sh: kept $copy"
python3 - "$copy" <<'PY'
import sys
import xml.etree.ElementTree as ET
for case in ET.parse(sys.argv[1]).iter("testcase"):
    for bad in list(case.findall("failure")) + list(case.findall("error")):
        text = (bad.text or "") + "".join((o.text or "") for o in case.iter("system-err"))
        lines = [l for l in text.splitlines() if l.strip()]
        said = next((l for l in reversed(lines) if "panicked at" in l or "assertion" in l), lines[-1] if lines else bad.get("message", ""))
        i = next((k for k, l in enumerate(lines) if "panicked at" in l), None)
        if i is not None and i + 1 < len(lines):
            said = lines[i] + " " + lines[i + 1].strip()
        print(f"  {case.get('classname', '')} {case.get('name')}: {said.strip()}")
PY
