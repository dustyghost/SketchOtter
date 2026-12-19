"""Check inline relative Markdown links, images, headings and documented test filters."""

from pathlib import Path
import posixpath
import re
import subprocess
import sys
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT).decode()


def read(name):
    path = ROOT / name
    if path.is_file():
        return path.read_text(encoding="utf-8")
    # Sparse checkouts can omit the historical evidence.
    return git("show", ":" + name)


def anchors(body):
    body = re.sub(r"(?ms)^ *(`{3,}|~{3,})[^\n]*\n.*?^ *\1 *$", "", body)
    ids = set(re.findall(r'<a\s+(?:id|name)="([^"]+)"', body))
    used = set()
    for title in re.findall(r"^#{1,6} +(.+)$", body, re.M):
        base = re.sub(r"[^\w -]", "", title.strip().lower()).replace(" ", "-")
        slug = base
        i = 0
        while slug in used:
            i += 1
            slug = f"{base}-{i}"
        used.add(slug)
    return ids | used


def main():
    files = set(git("ls-files", "-z").split("\0")) - {""}
    # Include new guide pages locally without walking unrelated untracked projects.
    files.update(git("ls-files", "--others", "--exclude-standard", "--", "docs").splitlines())
    files.difference_update(git("ls-files", "--deleted").splitlines())
    dirs = {str(parent) for file in files for parent in Path(file).parents}
    pages = {p: read(p) for p in files if p.endswith(".md")}
    ids = {p: anchors(body) for p, body in pages.items()}
    errors = []
    count = 0
    for page, body in sorted(pages.items()):
        fence = None
        for line_no, line in enumerate(body.splitlines(), 1):
            if fence:
                if line.strip() == fence:
                    fence = None
                continue
            opening = re.match(r"^\s*(`{3,}|~{3,})", line)
            if opening:
                fence = opening[1]
                continue
            line = re.sub(r"`[^`]*`", "code", line)
            for ref in re.findall(r"\]\(([^)\s]+)\)", line):
                url = urlsplit(ref)
                if url.scheme or url.netloc:
                    continue
                count += 1
                target = page
                if url.path:
                    target = posixpath.normpath(posixpath.join(
                        posixpath.dirname(page), unquote(url.path)
                    ))
                if target not in files and target not in dirs:
                    errors.append(f"{page}:{line_no}: missing {ref}")
                elif url.fragment and target in ids and unquote(url.fragment) not in ids[target]:
                    errors.append(f"{page}:{line_no}: unknown anchor {ref}")

    # Match the test index against source names. Cargo can succeed with zero tests.
    tests = set()
    for path in files:
        if path.startswith("src/") and path.endswith(".rs"):
            tests.update(re.findall(
                r"#\[test\]\s*(?:#\[[^\n]+\]\s*)*fn\s+(\w+)\s*\(", read(path)
            ))
    table = pages["docs/testing.md"].partition("## Choose a regression")[2].split("\n## ", 1)[0]
    filters = re.findall(r"^\| [^|]+ \| `(\w+)` \|", table, re.M)
    if not filters:
        errors.append("docs/testing.md: no regression filters found")
    for name in filters:
        if name not in tests:
            errors.append(f"docs/testing.md: missing test {name}")
    print(f"Checked {len(pages)} pages, {count} local references and {len(filters)} filters.")
    for error in errors:
        print(error, file=sys.stderr)
    return int(bool(errors))


if __name__ == "__main__":
    sys.exit(main())
