from __future__ import annotations

import pathlib
import subprocess
import tempfile
import unittest

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[1]
DOCKERFILE = (ROOT / "Dockerfile").read_text(encoding="utf-8")
FRONTEND = DOCKERFILE.splitlines()[0].removeprefix("# syntax=")
BUILDER = next(
    line.split()[1] for line in DOCKERFILE.splitlines() if line.startswith("FROM ")
)
WORKFLOW = yaml.safe_load((ROOT / ".github/workflows/ci.yml").read_bytes())
COMMANDS: dict[str, str] = {
    step["name"]: step["run"]
    for step in WORKFLOW["jobs"]["docker"]["steps"]
    if "run" in step
}
SELECT = "Select pinned Docker images"


def run_step(
    name: str, dockerfile: str = DOCKERFILE, **settings: str
) -> tuple[subprocess.CompletedProcess[str], str]:
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        (root / "Dockerfile").write_text(dockerfile, encoding="utf-8")
        output = root / "env"
        output.touch()
        stub = """
docker() {
    printf '%s\\n' "$*" >&2
    [[ $1 == buildx && $2 == imagetools && $3 == inspect ]]
}
"""
        result = subprocess.run(
            ["bash", "-e", "-o", "pipefail", "-c", stub + COMMANDS[name]],
            cwd=root,
            env={"GITHUB_ENV": str(output), **settings},
            capture_output=True,
            text=True,
            check=False,
        )
        return result, output.read_text(encoding="utf-8")


class DockerBuild(unittest.TestCase):
    def test_dockerfile_pins_the_frontend(self) -> None:
        self.assertRegex(
            DOCKERFILE.splitlines()[0],
            r"^# syntax=docker/dockerfile:1@sha256:[0-9a-f]{64}$",
        )

    def test_docker_hub_serves_both_images(self) -> None:
        self.assertIn(SELECT, COMMANDS)
        result, output = run_step(SELECT)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(f"imagetools inspect docker.io/{FRONTEND}", result.stderr)
        self.assertIn(f"imagetools inspect docker.io/library/{BUILDER}", result.stderr)
        self.assertNotIn("mirror.gcr.io", result.stderr)
        self.assertIn(f"CI_DOCKERFILE=docker.io/{FRONTEND}\n", output)
        self.assertIn(
            f"CI_RUST_CONTEXT={BUILDER}=docker-image://docker.io/library/{BUILDER}\n",
            output,
        )
