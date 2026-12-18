#!/usr/bin/env python3
"""Exercise QA accounting and Git freshness against disposable repositories."""
import copy
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("qa-record.py").resolve()
spec = importlib.util.spec_from_file_location("qa_record", SCRIPT)
qa = importlib.util.module_from_spec(spec)
spec.loader.exec_module(qa)


class RecordTests(unittest.TestCase):
    def setUp(self):
        self.original = Path.cwd()
        self.temp = tempfile.TemporaryDirectory(prefix="sketchotter-qa-test-")
        os.chdir(self.temp.name)
        self.git("init", "-q")
        self.git("config", "user.email", "qa@example.invalid")
        self.git("config", "user.name", "QA fixture")
        self.git("config", "core.filemode", "true")
        Path("source.txt").write_text("before\n")
        self.commit("base")
        self.base = self.git("rev-parse", "HEAD").strip()
        Path("source.txt").write_text("after\n")
        self.record = {
            "version": 1, "summary": "Fix a fixture", "acceptance": ["Expected output"],
            **qa.snapshot(self.base),
            "reviews": {name: {"status": "not_applicable", "reason": "Outside scope",
                                "reviewer": "", "evidence": []} for name in qa.REVIEWS},
            "independence": {"status": "not_required", "reason": "Tiny tooling fixture"},
            "findings": [],
        }
        self.record["reviews"]["pr"] = {
            "status": "passed", "reason": "Reviewed complete diff", "reviewer": "fixture-reviewer",
            "evidence": ["Observed expected output in focused fixture check"],
        }

    def tearDown(self):
        os.chdir(self.original)
        self.temp.cleanup()

    def git(self, *args):
        return subprocess.check_output(["git", *args], stderr=subprocess.PIPE).decode()

    def commit(self, message):
        self.git("add", "--all")
        self.git("commit", "-qm", message)

    def cli(self, *args):
        return subprocess.run(["python3", str(SCRIPT), *args], capture_output=True, text=True)

    def save(self, record=None, name="change"):
        path = Path(qa.RECORDS) / f"{name}.json"
        qa.write(path, record or self.record)
        return path

    def test_complete_record_and_unresolved_work(self):
        current = qa.snapshot(self.base)
        self.assertEqual([], qa.validate(self.record, current))
        for state in ("pending", "blocked"):
            record = copy.deepcopy(self.record)
            record["reviews"]["ux"]["status"] = state
            self.assertTrue(qa.validate(record, current))
            self.assertEqual([], qa.validate(record, current, allow_incomplete=True))
        self.record["reviews"]["pr"]["status"] = "not_applicable"
        self.assertTrue(qa.validate(self.record, current))

    def test_malformed_reviews_and_missing_evidence(self):
        for replacement in (None, [], "passed", {"status": "passed"}):
            record = copy.deepcopy(self.record)
            record["reviews"]["pr"] = replacement
            self.assertTrue(qa.validate(record, qa.snapshot(self.base)))
        self.record["reviews"]["pr"]["evidence"] = []
        self.assertTrue(qa.validate(self.record, qa.snapshot(self.base)))

    def test_independence_and_finding_resolution(self):
        self.record["independence"]["status"] = "blocked"
        self.assertTrue(qa.validate(self.record, qa.snapshot(self.base)))
        self.record["independence"] = {
            "status": "passed", "reason": "Separate review", "reviewer": "other-agent",
            "evidence": ["Reviewed the changed fixture independently"],
        }
        finding = {"id": "F1", "impact": "Incorrect output", "evidence": "Fixture mismatch",
                   "action": "Correct output", "blocking": True, "status": "deferred",
                   "resolution": "Later"}
        self.record["findings"] = [finding]
        self.assertTrue(qa.validate(self.record, qa.snapshot(self.base)))
        finding.update(status="resolved", resolution="Corrected", verification="Fixture passes")
        self.assertEqual([], qa.validate(self.record, qa.snapshot(self.base)))
        self.record["findings"].append(copy.deepcopy(finding))
        self.assertTrue(qa.validate(self.record, qa.snapshot(self.base)))

    def test_fingerprint_scope_new_files_and_record_exclusion(self):
        initial = qa.snapshot(self.base)
        Path("unrelated-private-project.txt").write_text("private")
        self.save()
        self.assertEqual(initial, qa.snapshot(self.base))
        Path("new.txt").write_text("new")
        expanded = qa.snapshot(self.base, includes=["new.txt"])
        self.assertEqual(["new.txt", "source.txt"], expanded["files"])
        self.assertNotEqual(initial["fingerprint"], expanded["fingerprint"])
        Path("source.txt").write_text("changed again")
        self.assertTrue(qa.validate(self.record, qa.snapshot(self.base)))

    def test_committed_and_working_snapshots_modes_renames_deletes(self):
        self.git("mv", "source.txt", "renamed.txt")
        Path("new.txt").write_text("new")
        Path("renamed.txt").chmod(0o755)
        Path("alias").symlink_to("renamed.txt")
        working = qa.snapshot(self.base, includes=["new.txt", "alias"])
        self.assertIn("source.txt", working["files"])
        self.commit("change")
        self.assertEqual(working, qa.snapshot(self.base, "HEAD"))

    def test_ci_discovery_no_record_duplicate_record_and_staleness(self):
        self.commit("change without record")
        self.assertNotEqual(0, self.cli("check", "--base", self.base, "--head", "HEAD").returncode)
        self.save()
        self.commit("record")
        result = self.cli("check", "--base", self.base, "--head", "HEAD")
        self.assertEqual(0, result.returncode, result.stderr)
        Path("source.txt").write_text("later change")
        self.commit("stale change")
        self.assertNotEqual(0, self.cli("check", "--base", self.base, "--head", "HEAD").returncode)
        self.record.update(qa.snapshot(self.base))
        self.save()
        self.save(name="second")
        self.commit("ambiguous records")
        self.assertNotEqual(0, self.cli("check", "--base", self.base, "--head", "HEAD").returncode)

    def test_init_refresh_preserves_pending_and_rejects_overwrite(self):
        result = self.cli("init", "new-change", "--base", self.base)
        self.assertEqual(0, result.returncode, result.stderr)
        path = Path(qa.RECORDS) / "new-change.json"
        self.assertNotEqual(0, self.cli("init", "new-change", "--base", self.base).returncode)
        record = json.loads(path.read_text())
        record.update(summary="New feature", acceptance=["Feature works"])
        qa.write(path, record)
        Path("new.txt").write_text("new")
        result = self.cli("refresh", str(path), "--include", "new.txt")
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertEqual("pending", json.loads(path.read_text())["reviews"]["pr"]["status"])
        result = self.cli("check", "--base", self.base, "--record", str(path),
                          "--include", "new.txt", "--allow-incomplete")
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertNotEqual(0, self.cli("check", "--base", self.base, "--record", str(path),
                                       "--include", "new.txt").returncode)


if __name__ == "__main__":
    unittest.main()
