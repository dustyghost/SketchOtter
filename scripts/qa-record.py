#!/usr/bin/env python3
"""Maintain a change-scoped QA record; validate evidence accounting, not its truth."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

RECORDS = "docs/qa/records/"
REVIEWS = ("reproduction", "ux", "visual", "pr", "mesh", "solver")


def git(*args):
    return subprocess.check_output(["git", *args], stderr=subprocess.PIPE)


def paths(data):
    return [p.decode("utf-8") for p in data.split(b"\0") if p]


def relative(path):
    p = Path(path)
    if p.is_absolute() or ".." in p.parts or not p.parts or str(p) == ".":
        raise ValueError(f"Expected a repository-relative path: {path}")
    return p.as_posix()


def snapshot(base, head=None, includes=()):
    tip = head or "HEAD"
    merge_base = git("merge-base", base, tip).decode().strip()
    diff_args = ["diff", "--no-renames", "--name-only", "-z", merge_base]
    if head:
        diff_args.append(head)
    changed = set(paths(git(*diff_args, "--")))
    for path in includes:
        path = relative(path)
        if head:
            raise ValueError("--include is only for untracked working-tree files")
        if not os.path.lexists(path):
            raise ValueError(f"Included path does not exist: {path}")
        if Path(path).is_dir():
            raise ValueError("Include individual files, not directories")
        changed.add(path)
    changed = sorted(p for p in changed if not p.startswith(RECORDS))
    entries = []
    for path in changed:
        if head:
            tree = git("ls-tree", "-z", head, "--", path)
            if tree:
                meta, _ = tree.split(b"\t", 1)
                mode, kind, oid = meta.decode().split()
                if kind != "blob":
                    raise ValueError(f"Unsupported non-file entry: {path}")
                content = git("cat-file", "blob", oid)
            else:
                mode, content = "deleted", b""
        elif Path(path).is_symlink():
            mode, content = "120000", os.fsencode(os.readlink(path))
        elif Path(path).is_file():
            mode = "100755" if Path(path).stat().st_mode & 0o111 else "100644"
            content = Path(path).read_bytes()
        elif not os.path.lexists(path):
            mode, content = "deleted", b""
        else:
            raise ValueError(f"Unsupported non-file entry: {path}")
        entries.append([path, mode, hashlib.sha256(content).hexdigest()])
    digest = hashlib.sha256(json.dumps(entries, ensure_ascii=True,
                                       separators=(",", ":")).encode()).hexdigest()
    return {"base_commit": merge_base, "fingerprint": digest, "files": changed}


def nonempty(value):
    return isinstance(value, str) and bool(value.strip())


def evidence(value):
    return isinstance(value, list) and bool(value) and all(nonempty(v) for v in value)


def validate(record, current, allow_incomplete=False):
    errors = []

    def require(condition, message):
        if not condition:
            errors.append(message)

    require(isinstance(record, dict), "Record must be an object")
    if not isinstance(record, dict):
        return errors
    require(record.get("version") == 1, "Expected record version 1")
    require(nonempty(record.get("summary")), "Describe the change in summary")
    require(evidence(record.get("acceptance")), "Provide acceptance criteria")
    for key, value in current.items():
        require(record.get(key) == value, f"Stale {key}: reassess evidence, then refresh")
    reviews = record.get("reviews")
    require(isinstance(reviews, dict) and set(reviews) == set(REVIEWS),
            "Account for exactly the six review IDs")
    if isinstance(reviews, dict):
        for name in REVIEWS:
            review = reviews.get(name)
            if not isinstance(review, dict):
                require(False, f"{name}: expected review object")
                continue
            state = review.get("status")
            require(state in ("pending", "passed", "blocked", "not_applicable"),
                    f"{name}: invalid status")
            require(nonempty(review.get("reason")), f"{name}: provide reason")
            require(isinstance(review.get("evidence"), list), f"{name}: evidence must be a list")
            if state == "passed":
                require(nonempty(review.get("reviewer")), f"{name}: identify actual reviewer")
                require(evidence(review.get("evidence")), f"{name}: provide actual evidence")
            if not allow_incomplete:
                require(state in ("passed", "not_applicable"), f"{name}: review incomplete")
        require(reviews.get("pr", {}).get("status") != "not_applicable"
                if isinstance(reviews.get("pr"), dict) else False,
                "PR review applies to every implementation change")
    independence = record.get("independence")
    if not isinstance(independence, dict):
        require(False, "Provide independence disposition")
    else:
        state = independence.get("status")
        require(state in ("required", "not_required", "blocked", "passed"),
                "Invalid independence status")
        require(nonempty(independence.get("reason")), "Explain independence disposition")
        if state == "passed":
            require(nonempty(independence.get("reviewer")), "Identify independent reviewer")
            require(evidence(independence.get("evidence")), "Provide independent review evidence")
        if not allow_incomplete:
            require(state in ("not_required", "passed"), "Independent review incomplete")
    findings = record.get("findings")
    require(isinstance(findings, list), "Findings must be a list")
    ids = set()
    for finding in findings if isinstance(findings, list) else []:
        if not isinstance(finding, dict):
            require(False, "Finding must be an object")
            continue
        for key in ("id", "impact", "evidence", "action"):
            require(nonempty(finding.get(key)), f"Finding needs {key}")
        finding_id = finding.get("id")
        if isinstance(finding_id, str):
            require(finding_id not in ids, "Finding IDs must be unique")
            ids.add(finding_id)
        require(type(finding.get("blocking")) is bool, "Finding blocking must be boolean")
        state = finding.get("status")
        require(state in ("open", "resolved", "deferred"), "Invalid finding status")
        if state in ("resolved", "deferred"):
            require(nonempty(finding.get("resolution")), "Explain finding resolution/deferral")
        if state == "resolved":
            require(nonempty(finding.get("verification")), "Resolved finding needs verification")
        if not allow_incomplete:
            require(state != "open", "Open finding remains")
            require(not finding.get("blocking") or state == "resolved",
                    "Blocking finding must be resolved")
    return errors


def write(path, record):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(record, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    init = sub.add_parser("init")
    init.add_argument("name")
    init.add_argument("--base", required=True)
    refresh = sub.add_parser("refresh")
    refresh.add_argument("record", type=Path)
    refresh.add_argument("--base")
    refresh.add_argument("--include", action="append", default=[])
    check = sub.add_parser("check")
    check.add_argument("--base", required=True)
    check.add_argument("--head", help="Committed snapshot; omit for working tree")
    check.add_argument("--record", type=Path)
    check.add_argument("--include", action="append", default=[])
    check.add_argument("--allow-incomplete", action="store_true")
    args = parser.parse_args()
    root = git("rev-parse", "--show-toplevel").decode().strip()
    os.chdir(root)
    if args.command == "init":
        if not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", args.name):
            raise ValueError("Use a lowercase hyphenated record name")
        path = Path(RECORDS) / f"{args.name}.json"
        if path.exists():
            raise ValueError(f"Record already exists: {path}")
        record = {"version": 1, "summary": "", "acceptance": [],
                  **snapshot(args.base),
                  "reviews": {name: {"status": "pending", "reason": "Select applicability",
                                     "reviewer": "", "evidence": []} for name in REVIEWS},
                  "independence": {"status": "required", "reason": "Assess change scope",
                                   "reviewer": "", "evidence": []}, "findings": []}
        write(path, record)
        print(f"Created {path}; select reviews and acceptance criteria")
    elif args.command == "refresh":
        record = json.loads(args.record.read_text())
        record.update(snapshot(args.base or record["base_commit"], includes=args.include))
        write(args.record, record)
        print(f"Refreshed {args.record}; review states were preserved")
    else:
        if args.head and (args.record or args.include or args.allow_incomplete):
            raise ValueError("Committed CI checks discover the record and require completion")
        current = snapshot(args.base, args.head, args.include)
        if args.head:
            candidates = paths(git("diff", "--no-renames", "--diff-filter=AM", "--name-only", "-z",
                                   current["base_commit"], args.head, "--", RECORDS))
            candidates = [p for p in candidates if p.endswith(".json")]
            if len(candidates) != 1:
                raise ValueError("Change must add/update exactly one QA record JSON")
            path = Path(candidates[0])
            tree = git("ls-tree", args.head, "--", str(path))
            if not tree.startswith(b"100644 blob "):
                raise ValueError("QA record must be a regular non-executable file")
            record = json.loads(git("show", f"{args.head}:{path}"))
        else:
            if not args.record:
                raise ValueError("Working-tree check requires --record")
            path = args.record
            record = json.loads(path.read_text())
        errors = validate(record, current, args.allow_incomplete)
        if errors:
            raise ValueError("\n".join(errors))
        print(f"QA record valid{' (progress only)' if args.allow_incomplete else ''}: {path}")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, KeyError, TypeError, subprocess.CalledProcessError) as error:
        print(f"QA record: {error}", file=sys.stderr)
        sys.exit(1)
