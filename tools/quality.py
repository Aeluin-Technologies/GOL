"""Require at least one measured line per scored Rust span, without branch data."""

import re
import sys
from pathlib import Path

from crapper.coverage import parse_lcov, percent_for_range
from crapper.crap import make_entry, sort_entries
from crapper.languages import functions_in_file
from crapper.metrics import write_metrics
from crapper.model import Entry
from crapper.report import format_report

ROOTS = ("rust/src/", "rust/wire/src/")
THRESHOLD = 30
WITNESSES = {
    (
        "rust/src/rules/sparse/tests.rs",
        "maintained_prefix_every_three_node_graph_in_gray_order",
    ),
    ("rust/src/authorization/kernel_tests.rs", "release_needs_all_three_authorities"),
    (
        "rust/src/authorization/decision/write_tests.rs",
        "write_failures_preserve_denial_and_disclose_only_codes",
    ),
}


def check_lines(source: Path, lines: list[str]) -> None:
    """Reject ambiguous counters before the pinned parser can overwrite them."""
    count = len(source.read_bytes().splitlines())
    seen: set[int] = set()
    for line in lines:
        if line.startswith(("BRDA:", "BRF:", "BRH:")) and line not in {
            "BRF:0",
            "BRH:0",
        }:
            raise ValueError(f"unexpected branch coverage for {source}")
        if not line.startswith("DA:"):
            continue
        counter = re.fullmatch(r"DA:([1-9][0-9]*),[0-9]+", line)
        if counter is None:
            raise ValueError(f"invalid line counter for {source}")
        number = int(counter[1])
        if number in seen or number > count:
            raise ValueError(f"duplicate or out-of-range line in {source}:{number}")
        seen.add(number)


def tracked_path(root: Path, path: Path, sources: set[str]) -> Path:
    """Resolve Rust path attributes through real directories inside the Rust tree."""
    boundary = root / "rust"
    local = path.relative_to(root)
    candidate = boundary
    for part in path.relative_to(boundary).parts:
        if candidate.is_symlink() or not candidate.is_dir():
            raise ValueError(f"unverified source directory in {local}")
        if part == "..":
            if candidate == boundary:
                raise ValueError(f"source escapes the Rust tree in {local}")
            candidate = candidate.parent
        else:
            candidate /= part
    canonical = candidate.relative_to(root).as_posix()
    if canonical not in sources or candidate.is_symlink() or not candidate.is_file():
        raise ValueError(f"untracked source {local} resolved to {canonical}")
    return candidate


def workspace_records(root: Path, sources: set[str], raw: str) -> str:
    """Keep exact tracked Rust records, without collecting dependency paths."""
    seen: dict[str, Path] = {}
    output: list[str] = []
    raw = raw.removesuffix("\n") + "\n"
    for record in raw.split("\nend_of_record\n"):
        if not record:
            continue
        lines = record.splitlines()
        if not lines[0].startswith("SF:") or any(
            s.startswith("SF:") for s in lines[1:]
        ):
            raise ValueError("invalid LCOV source record")
        path = root / lines[0][3:]
        if not path.is_relative_to(root / "rust"):
            continue
        tracked = tracked_path(root, path, sources)
        name = tracked.relative_to(root).as_posix()
        if name in seen:
            raise ValueError(
                f"duplicate source {name} via {seen[name]} and {path.relative_to(root)}"
            )
        seen[name] = path.relative_to(root)
        check_lines(tracked, lines[1:])
        output.extend((f"SF:{name}", *lines[1:], "end_of_record"))
    if not raw.endswith("\nend_of_record\n"):
        raise ValueError("truncated LCOV source record")
    return "".join(f"{line}\n" for line in output)


def score(
    root: Path,
    sources: set[str],
    data: str,
    witnesses: set[tuple[str, str]] | None = None,
) -> list[Entry]:
    """Use the pinned analyzer's spans and scoring, with exact path lookup."""
    coverage = parse_lcov(data)
    remaining = set(witnesses or ())
    gaps: list[str] = []
    entries: list[Entry] = []
    for name in sorted(sources):
        if not name.startswith(ROOTS) or not name.endswith(".rs"):
            continue
        source = (root / name).read_text(encoding="utf-8")
        functions = functions_in_file("rust", source, name, str(root))
        lines = coverage.get(name)
        for function in functions:
            start, end = function.start_line, function.end_line
            if lines is None or not any(i in lines for i in range(start, end + 1)):
                reason = "missing source" if lines is None else "empty span"
                gaps.append(f"{reason} {name}:{start}-{end} {function.name}")
                continue
            percentage = percent_for_range(lines, start, end)
            if percentage:
                remaining.discard((name, function.name))
            entries.append(make_entry(function, percentage))
    for path, name in sorted(remaining):
        gaps.append(f"unobserved test {path} {name}")
    if gaps:
        raise ValueError("incomplete coverage\n" + "\n".join(gaps))
    if not entries:
        raise ValueError("no Rust functions measured")
    return sort_entries(entries)


def main(raw: Path, out: Path) -> int:
    """Keep incomplete evidence distinct from the existing CRAP threshold."""
    root = Path.cwd()
    sources = {
        row.split("  ", 1)[1]
        for row in (out / "sources.sha256").read_text().splitlines()
    }
    data = workspace_records(root, sources, raw.read_text())
    (out / "lcov.info").write_text(data)
    entries = score(root, sources, data, WITNESSES)
    write_metrics(entries, raw.parent)
    print(format_report(entries), end="")
    if any(entry.crap is not None and entry.crap > THRESHOLD for entry in entries):
        print(f"CRAP threshold exceeded ({THRESHOLD})", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]), Path(sys.argv[2])))
