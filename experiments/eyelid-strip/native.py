"""Use the same f32 coordinates and final validation as the app."""

import json
import subprocess
from pathlib import Path

import numpy as np


def check(binary, mesh, v, q, target, detail=None, cancel=False):
    request = {
        "source": {k: mesh[k] for k in ("vertices", "triangles")},
        "vertices": v,
        "quads": q,
        "target": target,
        "detail": [] if detail is None else detail,
    }
    result = subprocess.run(
        [str(Path(binary).resolve())] + (["--cancel"] if cancel else []),
        input=json.dumps(request, default=lambda x: x.tolist(), allow_nan=False),
        text=True,
        capture_output=True,
        check=False,
        timeout=25,
    )
    if result.returncode:
        raise ValueError(result.stderr.strip())
    data = json.loads(result.stdout)
    return data["error"], np.array(data["triangles"])
