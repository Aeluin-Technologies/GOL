"""Reproduce the two projected batch cohorts without mixing their records."""

import os
import statistics
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path

TEST = "rules::sparse::dynamic::batches::projected_batch_matrix"
SIZES = {
    "smoke": {"chain": [8], "blocks": [10]},
    "dev": {
        "complete": [8, 15, 22, 25],
        "chain": [20, 45],
        "ring": [16, 35],
        "star": [22, 54],
    },
    "validation": {
        "complete": [11, 17, 21, 24],
        "chain": [28, 55],
        "ring": [26, 41],
        "star": [27, 60],
        "blocks": [19, 30],
    },
}
LEVELS = {
    "same": [0],
    "insert": [0, 10, 25, 50, 100],
    "remove": [0, 10, 25, 50, 100],
    "swap": [0, 10, 25, 50],
}
ARM = [
    "status",
    "generation_ns",
    "total_ns",
    "generation_work",
    "total_work",
    "generation_bytes",
    "total_bytes",
]
HEADER = (
    "run,rss_bytes,cohort,shape,n,kind,level,trial,union,old,next,deleted,added,"
    "merge_ns,merge_work,prior_rows,prior_origins,work_left,bytes_left,reach,origins,"
    + ",".join(f"{side}_{field}" for side in ("warm", "cold") for field in ARM)
)
Row = dict[str, str]


def collect(binary: Path, cohort: str) -> list[str]:
    """Collect five independent child high-water marks and complete test output."""
    if sys.platform not in {"darwin", "linux"}:
        raise RuntimeError("RSS units require Linux or macOS")
    rows = [HEADER]
    executable = str(binary.resolve(strict=True))
    for run in range(5):
        with tempfile.TemporaryFile(mode="w+t", encoding="utf-8") as log:
            pid = os.posix_spawn(
                executable,
                [executable, TEST, "--exact", "--nocapture"],
                dict(os.environ, GOL_REPAIR_MATRIX=cohort),
                file_actions=[(os.POSIX_SPAWN_DUP2, log.fileno(), 1)],
            )
            _, status, usage = os.wait4(pid, 0)
            log.seek(0)
            text = log.read()
        if status != 0 or "1 passed; 0 failed" not in text:
            raise RuntimeError(f"run {run} failed: {text[-512:]}")
        peak = usage.ru_maxrss * (1024 if sys.platform == "linux" else 1)
        rows.extend(
            f"{run},{peak},{line.removeprefix('batch,')}"
            for line in text.splitlines()
            if line.startswith("batch,")
        )
        print(f"completed {cohort} process {run}, peak RSS {peak}", flush=True)
    return rows


def cases(cohort: str) -> Iterator[tuple[str, ...]]:
    """Enumerate the complete predeclared key space in generator order."""
    for run in range(5):
        for shape, sizes in SIZES[cohort].items():
            for n in sizes:
                for kind, levels in LEVELS.items():
                    for level in levels:
                        for trial in range(2):
                            yield (
                                str(run),
                                cohort,
                                shape,
                                str(n),
                                kind,
                                str(level),
                                str(trial),
                            )


def check_counts(row: Row) -> None:
    """Check edits against the union, budget bounds and both result statuses."""
    size = int(row["union"])
    n = int(row["n"])
    full_blocks, tail = divmod(n, 5)
    counts_by_shape = {
        "complete": n * n,
        "chain": n - 1,
        "ring": n,
        "star": n - 1,
        "blocks": full_blocks * 25 + tail * tail + (n - 1) // 5,
    }
    if counts_by_shape[row["shape"]] != size or int(row["merge_ns"]) < 0:
        raise ValueError("unexpected union size or merge time")
    kind = row["kind"]
    k = max(1, size * int(row["level"]) // 100)
    added = k if kind in {"insert", "swap"} else 0
    deleted = k if kind in {"remove", "swap"} else 0
    counts = tuple(
        int(row[x]) for x in ["old", "next", "added", "deleted", "merge_work"]
    )
    if counts != (size - added, size - deleted, added, deleted, size):
        raise ValueError(f"invalid edit counts {counts}")
    for side in ("warm", "cold"):
        status = row[side + "_status"]
        if status not in {
            "ok",
            "generation_limit",
            "replay_limit",
            "predecessor_limit",
        }:
            raise ValueError(f"unexpected status {status}")
        for unit, ceiling in [
            ("work", 4_000_000),
            ("bytes", 128 * 1024 * 1024),
        ]:
            if not (
                0
                <= int(row[f"{side}_generation_{unit}"])
                <= int(row[f"{side}_total_{unit}"])
                <= int(row[f"{unit}_left"])
                <= ceiling
            ):
                raise ValueError(f"invalid {unit} counter")
        if (
            not 0
            <= int(row[f"{side}_generation_ns"])
            <= int(row[f"{side}_total_ns"])
        ):
            raise ValueError("invalid phase timing")


def parse(lines: list[str], cohort: str) -> list[Row]:
    """Reject partial, reordered or logically inconsistent cohorts."""
    if not lines or lines[0] != HEADER:
        raise ValueError("unexpected CSV schema")
    stable: dict[tuple[str, ...], tuple[str, ...]] = {}
    peaks: dict[str, str] = {}
    rows = []
    for expected, line in zip(cases(cohort), lines[1:], strict=True):
        row = dict(zip(HEADER.split(","), line.split(","), strict=True))
        actual = tuple(
            row[x]
            for x in ("run", "cohort", "shape", "n", "kind", "level", "trial")
        )
        if actual != expected:
            raise ValueError(f"expected {expected}, found {actual}")
        if peaks.setdefault(row["run"], row["rss_bytes"]) != row["rss_bytes"]:
            raise ValueError("inconsistent process RSS")
        check_counts(row)
        values = tuple(
            value
            for key, value in row.items()
            if key not in {"run", "trial", "rss_bytes"}
            and not key.endswith("_ns")
        )
        if stable.setdefault(expected[1:-1], values) != values:
            raise ValueError(f"unstable logical result at {actual}")
        rows.append(row)
    return rows


def describe(rows: list[Row]) -> None:
    """Print per-case diagnostics. A missing comparison remains a status pair."""
    groups: dict[tuple[str, ...], list[Row]] = {}
    for row in rows:
        key = tuple(row[field] for field in ("shape", "n", "kind", "level"))
        groups.setdefault(key, []).append(row)
    print(
        "shape n kind level edits union warm cold warm_us cold_us merge_us delta_pct"
    )
    for case, observations in groups.items():
        first = observations[0]
        edits = int(first["deleted"]) + int(first["added"])
        warm, cold, merge = (
            statistics.median(int(row[key]) for row in observations) / 1000
            for key in ("warm_total_ns", "cold_total_ns", "merge_ns")
        )
        equal = first["warm_status"] == first["cold_status"] == "ok"
        change = f"{(warm / cold - 1) * 100:+.1f}" if equal else "NA"
        print(
            *case,
            edits,
            first["union"],
            first["warm_status"],
            first["cold_status"],
            f"{warm:.2f} {cold:.2f} {merge:.2f}",
            change,
        )


def main(args: list[str]) -> None:
    """Verify every collected row before creating an exclusive output file."""
    match args:
        case ["collect", cohort, binary, target] if cohort in SIZES:
            lines = collect(Path(binary), cohort)
            parse(lines, cohort)
            with Path(target).open("x", encoding="ascii", newline="") as stream:
                stream.write("\n".join(lines) + "\n")
        case ["check", cohort, source] if cohort in SIZES:
            rows = parse(
                Path(source).read_text(encoding="ascii").splitlines(), cohort
            )
            describe(rows)
        case _:
            raise SystemExit(
                "use collect COHORT EXE NEW_CSV or check COHORT CSV"
            )


if __name__ == "__main__":
    main(sys.argv[1:])
