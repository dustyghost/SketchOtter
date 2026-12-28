"""Run the feature-enabled Rust adapter on saved input and export raw meshes."""

import json
import subprocess
import sys
from pathlib import Path

import numpy as np
from compare import save
from inspect_output import inspect
from trial import cases


def invoke(root, data, cancel=False):
    m, paths, v, q, target, mirror, *detail = data
    request = {
        "source": {k: m[k] for k in ("vertices", "triangles")},
        "paths": paths,
        "vertices": v,
        "quads": q,
        "target": target,
        "mirror": mirror,
        "detail": detail[0] if detail else [],
    }
    return subprocess.run(
        [root / "check_native"] + (["--cancel"] if cancel else []),
        input=json.dumps(request, default=lambda x: x.tolist()),
        text=True,
        capture_output=True,
        check=False,
        timeout=30,
    )


def run(root):
    for name, data in cases(root / "input"):
        p = invoke(root, data)
        assert p.returncode == 0, p.stderr
        a = json.loads(p.stdout)
        folder = root / "rust" / name
        folder.mkdir(exist_ok=True, parents=True)
        save(folder / "strip.obj", np.array(a["vertices"]), np.array(a["quads"]))
        save(folder / "open-unguided.obj", *data[2:4])
        (folder / "mesh.json").write_text(p.stdout)
        inspect(folder, name, data, root / "previous")
        if name == "arm":
            assert invoke(root, data, True).returncode == 1
            invalid = list(data)
            invalid[1] = [data[1][0]] * 2
            rejection = invoke(root, invalid)
            assert (
                rejection.returncode == 1
                and rejection.stdout == ""
                and "intersect" in rejection.stderr
            )


if __name__ == "__main__":
    run(Path(sys.argv[1]))
