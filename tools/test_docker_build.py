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
    [[ $1 == buildx && $2 == imagetools && $3 == inspect ]] || return 1
    [[ $4 != "${DENIED:-}" && $4 != "${MISSING:-}" ]]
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

    def test_cache_only_replaces_the_unavailable_lookup(self) -> None:
        for image, other in (
            (FRONTEND, f"library/{BUILDER}"),
            (f"library/{BUILDER}", FRONTEND),
        ):
            with self.subTest(image=image):
                result, output = run_step(SELECT, DENIED=f"docker.io/{image}")
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn(
                    f"imagetools inspect mirror.gcr.io/{image}", result.stderr
                )
                self.assertIn(f"mirror.gcr.io/{image}\n", output)
                self.assertIn(f"docker.io/{other}\n", output)
                self.assertNotIn(f"mirror.gcr.io/{other}", result.stderr)

    def test_cache_miss_stops_the_job(self) -> None:
        for image in (FRONTEND, f"library/{BUILDER}"):
            with self.subTest(image=image):
                result, output = run_step(
                    SELECT,
                    DENIED=f"docker.io/{image}",
                    MISSING=f"mirror.gcr.io/{image}",
                )
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(
                    f"imagetools inspect mirror.gcr.io/{image}", result.stderr
                )
                self.assertEqual(output, "")

    def test_invalid_pins_stop_before_the_first_lookup(self) -> None:
        for image in (FRONTEND, BUILDER):
            for invalid in (image.partition("@")[0], image[:-1], image + "0"):
                with self.subTest(invalid=invalid):
                    result, output = run_step(
                        SELECT, DOCKERFILE.replace(image, invalid)
                    )
                    self.assertNotEqual(result.returncode, 0)
                    self.assertNotIn("imagetools inspect", result.stderr)
                    self.assertEqual(output, "")
