"""Regression checks for the pinned Rust coverage pipeline."""

import subprocess
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory


class CoverageTests(unittest.TestCase):
    def test_collection_keeps_test_modules_and_both_feature_profiles(self) -> None:
        script = Path(__file__).with_name("quality.sh").read_text()
        self.assertIn("--no-default-ignore-filename-regex", script)
        self.assertIn("--no-default-features --features parser", script)
        self.assertIn("--all-features", script)
        self.assertIn("cargo llvm-cov clean --workspace", script)

    def setUp(self) -> None:
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()
        self.path = "rust/src/rules/sparse/tests.rs"
        source = self.root / self.path
        source.parent.mkdir(parents=True)
        source.write_text("fn measured() {}\n\nfn next() {}\n")
        self.record = f"SF:{source}\nDA:1,0\nDA:3,2\nend_of_record\n"

    def test_zero_and_positive_hits_use_only_the_named_record(self) -> None:
        from quality import score, workspace_records

        foreign = self.record.replace(str(self.root), "/other").replace("1,0", "1,3")
        data = workspace_records(self.root, {self.path}, self.record + foreign)
        self.assertEqual(
            data, workspace_records(self.root, {self.path}, self.record.rstrip())
        )
        self.assertEqual(data, self.record.replace(f"{self.root}/", ""))
        rows = score(self.root, {self.path}, data)
        self.assertEqual(
            [(r.name, r.coverage) for r in rows], [("measured", 0.0), ("next", 100.0)]
        )

    def test_missing_source_and_empty_span_are_not_zero_hits(self) -> None:
        from quality import score, workspace_records

        for data, reason in [
            (self.record.replace(str(self.root), "/other"), "missing source"),
            (self.record.replace("DA:1,0\n", ""), "empty span"),
        ]:
            with (
                self.subTest(reason=reason),
                self.assertRaisesRegex(ValueError, reason),
            ):
                score(
                    self.root,
                    {self.path},
                    workspace_records(self.root, {self.path}, data),
                )

    def test_collection_witness_requires_actual_hits(self) -> None:
        from quality import score, workspace_records

        data = workspace_records(self.root, {self.path}, self.record)
        score(self.root, {self.path}, data, {(self.path, "next")})
        for name in ["measured", "absent"]:
            with (
                self.subTest(name=name),
                self.assertRaisesRegex(ValueError, "unobserved"),
            ):
                score(self.root, {self.path}, data, {(self.path, name)})

    def test_internal_rust_path_attributes_are_normalized(self) -> None:
        from quality import workspace_records

        name = "rust/tests/support/instance_archives.rs"
        fixture = self.root / name
        fixture.parent.mkdir(parents=True)
        fixture.write_text("fn example() {}\n")
        (self.root / "rust/src/archive").mkdir()
        alias = "rust/src/archive/../../tests/support/instance_archives.rs"
        raw = f"SF:{self.root}/{alias}\nDA:1,0\nend_of_record\n"
        self.assertEqual(
            workspace_records(self.root, {name}, raw),
            f"SF:{name}\nDA:1,0\nend_of_record\n",
        )
        (self.root / "rust/src/link").symlink_to("archive")
        for invalid in (
            raw + raw.replace(alias, name),
            raw.replace("archive/", "link/"),
            raw.replace("archive/", "missing/"),
            raw.replace("rust/src", "rust/../rust/src"),
            raw.replace("DA:1", "DA:2"),
        ):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                workspace_records(self.root, {name}, invalid)

    def test_branch_mode_does_not_replace_line_coverage(self) -> None:
        from quality import workspace_records

        for field in ("BRDA:1,0,1,1", "BRF:2", "BRH:2"):
            raw = self.record.replace("DA:1,0", f"DA:1,0\n{field}")
            with (
                self.subTest(field=field),
                self.assertRaisesRegex(ValueError, "branch"),
            ):
                workspace_records(self.root, {self.path}, raw)

    def test_early_failure_never_republishes_prior_evidence(self) -> None:
        out = self.root / "target/coverage"
        out.mkdir(parents=True)
        (out / "crap.edn").write_text("stale")
        (out / "lcov.sha256").write_text("stale")
        script = Path(__file__).with_name("quality.sh").resolve()
        # Stop on the first Git check, before any network or Cargo invocation.
        bad_git = self.root / "git"
        bad_git.write_text("#!/bin/sh\nexit 41\n")
        bad_git.chmod(0o700)
        attempt = subprocess.run(
            ["bash", str(script)],
            cwd=self.root,
            env={"PATH": f"{self.root}:/bin:/usr/bin"},
            check=False,
        )
        self.assertEqual(attempt.returncode, 41)
        self.assertFalse((out / "crap.edn").exists())
        self.assertFalse((out / "lcov.sha256").exists())
        self.assertEqual(len(list(out.parent.rglob("crap.edn"))), 1)

    def test_ambiguous_or_incomplete_line_evidence_fails(self) -> None:
        from quality import workspace_records

        for data in [
            self.record * 2,
            self.record.replace("DA:3,2", "DA:1,1"),
            self.record.replace("DA:3,2", "DA:3,-1"),
            self.record.replace("DA:3,2", "DA:4,1"),
            self.record.replace("DA:3,2", "DA:0,1"),
            self.record.replace("end_of_record\n", ""),
            self.record.replace("tests.rs", "other.rs"),
        ]:
            with self.subTest(data=data), self.assertRaises(ValueError):
                workspace_records(self.root, {self.path}, data)


if __name__ == "__main__":
    unittest.main()
