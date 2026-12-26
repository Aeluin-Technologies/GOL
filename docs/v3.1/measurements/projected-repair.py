"""Collect or validate paired projected repair measurements."""

import statistics
import subprocess
import sys
from pathlib import Path

HEADER = "run,profile,n,edit,trial,warm_ns,cold_ns,warm_work,cold_work,warm_bytes,cold_bytes"
TEST = "rules::sparse::dynamic::tests::projected_cut_repair_pairs"
CASES = [(n, edit) for n in ("7", "24") for edit in ("same", "insert", "remove")]
RUNS = range(11)
TRIALS = range(11)


def collect(binary: Path) -> list[str]:
    """Run one release test in each fresh process, keeping every trial."""
    rows = [HEADER]
    for run in RUNS:
        result = subprocess.run(
            [str(binary.resolve()), TEST, "--exact", "--nocapture"],
            check=True,
            text=True,
            stdout=subprocess.PIPE,
        )
        if "1 passed; 0 failed" not in result.stdout:
            raise ValueError(f"release test missing in run {run}")
        rows.extend(
            f"{run},{line}"
            for line in result.stdout.splitlines()
            if line.startswith("dynamic,")
        )
    return rows


def report(rows: list[str]) -> None:
    """Check completeness, ordering and repeatability of logical counters."""
    if not rows or rows[0] != HEADER:
        raise ValueError("unexpected CSV schema")
    expected = (
        (str(run), "dynamic", n, edit, str(trial))
        for run in RUNS
        for n, edit in CASES
        for trial in TRIALS
    )
    times: dict[tuple[str, str], list[tuple[int, int]]] = {case: [] for case in CASES}
    counters: dict[tuple[str, str], list[int]] = {}
    for key, row in zip(expected, rows[1:], strict=True):
        fields = row.split(",")
        if tuple(fields[:5]) != key or len(fields) != 11:
            raise ValueError(f"expected exactly one row in order for {key}")
        warm, cold, *counts = map(int, fields[5:])
        case = (key[2], key[3])
        if min(warm, cold, *counts) <= 0 or counters.setdefault(case, counts) != counts:
            raise ValueError(f"invalid timing or inconsistent counters for {key}")
        times[case].append((warm, cold))

    print("n edit warm_us cold_us delta_pct warm_work cold_work warm_bytes cold_bytes")
    for case, pairs in times.items():
        warm, cold = (statistics.median(column) for column in zip(*pairs, strict=True))
        delta = (warm / cold - 1) * 100
        print(*case, f"{warm / 1000:.2f} {cold / 1000:.2f} {delta:+.1f}", *counters[case])


def main(args: list[str]) -> None:
    """Validate archived data or write a new complete sample without overwriting."""
    match args:
        case ["report", source]:
            report(Path(source).read_text(encoding="ascii").splitlines())
        case ["collect", executable, output]:
            rows = collect(Path(executable))
            report(rows)
            with Path(output).open("x", encoding="ascii", newline="") as stream:
                stream.write("\n".join(rows) + "\n")
        case _:
            raise SystemExit("use report CSV or collect RELEASE_TEST_BINARY NEW_CSV")


if __name__ == "__main__":
    main(sys.argv[1:])
