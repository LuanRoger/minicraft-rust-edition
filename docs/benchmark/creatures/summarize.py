"""Summarize MINICRAFT_PLAY=layers logs, skipping the first circuit's captures."""
import math
import re
import statistics
import sys
from pathlib import Path


def distribution(values):
    ordered = sorted(x for x in values if math.isfinite(x))
    return statistics.median(ordered), ordered[math.ceil(.95 * len(ordered)) - 1]


for path in sys.argv[1:]:
    text = Path(path).read_text()
    rows = [list(map(float, line.split(",")[1:])) for line in text.splitlines()
            if line.startswith("sample,")]
    warm = [row for row in rows if row[0] >= 100000]
    assert len(warm) == 11000, f"{path}: incomplete warm sample set"
    print(path)
    for i, name in enumerate(("frame", "camera CPU", "camera GPU", "shadow GPU"), 1):
        median, p95 = distribution(r[i] for r in warm)
        print(f"{name} ms: {median:.6f} / {p95:.6f}")
    for name in ("arrival", "resident"):
        values = re.findall(rf"^{name},\w+,(\d+)", text, re.M)
        assert len(values) == 60
        print(name, "us:", distribution(map(int, values)))
    times = [statistics.median(r[1] for r in warm if int(r[0]) // 100000 == lap)
             for lap in range(1, 6)]
    print("frame medians ms:", min(times), max(times))
    print("max sampled RSS KiB:", max(map(int, re.findall(r"VmRSS:\s+(\d+)", text))))
