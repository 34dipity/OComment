from __future__ import annotations

import pathlib
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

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
RELEASE = yaml.safe_load((ROOT / ".github/workflows/release.yml").read_bytes())
PUBLISH = RELEASE["jobs"]["publish-container"]["steps"]
TAGGED = "Select the pinned Dockerfile frontend"
COMMANDS.update(
    {step["name"]: step["run"] for step in PUBLISH if step.get("id") == "frontend"}
)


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
    case "$1" in
        create) echo container; return 0 ;;
        cp) : > "$3"; return 0 ;;
        rm) return 0 ;;
        buildx) if [[ $2 == build ]]; then return 53; fi ;;
    esac
    [[ $1 == buildx && $2 == imagetools && $3 == inspect ]] || return 1
    [[ $4 != "${DENIED:-}" && $4 != "${MISSING:-}" ]]
}
"""
        shell = "bash"
        if sys.platform == "win32":
            git_exec = subprocess.check_output(["git", "--exec-path"], text=True)
            shell = str(pathlib.Path(git_exec.strip()).parents[2] / "bin/bash.exe")
        result = subprocess.run(
            [shell, "-e", "-o", "pipefail", "-c", stub + COMMANDS[name]],
            cwd=root,
            env={
                "GITHUB_ENV": output.as_posix(),
                "GITHUB_OUTPUT": output.as_posix(),
                **settings,
            },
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

    def test_tagged_build_selects_only_the_frontend(self) -> None:
        self.assertIn(TAGGED, COMMANDS)
        result, output = run_step(TAGGED)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(f"imagetools inspect docker.io/{FRONTEND}", result.stderr)
        self.assertEqual(output, f"image=docker.io/{FRONTEND}\n")
        self.assertNotIn("mirror.gcr.io", result.stderr)
        self.assertNotIn("library/rust", result.stderr)
        steps = [step.get("id") for step in PUBLISH]
        self.assertLess(steps.index("frontend"), steps.index("build"))
        inputs = PUBLISH[steps.index("build")]["with"]
        self.assertEqual(
            inputs.get("build-args"),
            "BUILDKIT_SYNTAX=${{ steps.frontend.outputs.image }}",
        )
        self.assertEqual(inputs["build-contexts"], "builder=release/binaries")

    def test_tagged_build_rejects_an_unpinned_frontend(self) -> None:
        result, output = run_step(
            TAGGED, DOCKERFILE.replace(FRONTEND, "docker/dockerfile:1")
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn("imagetools inspect", result.stderr)
        self.assertEqual(output, "")

    def test_tagged_build_stops_without_the_pinned_frontend(self) -> None:
        result, output = run_step(
            TAGGED,
            DENIED=f"docker.io/{FRONTEND}",
            MISSING=f"mirror.gcr.io/{FRONTEND}",
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(f"imagetools inspect mirror.gcr.io/{FRONTEND}", result.stderr)
        self.assertEqual(output, "")

    def test_tagged_build_can_use_the_same_digest_from_the_cache(self) -> None:
        result, output = run_step(TAGGED, DENIED=f"docker.io/{FRONTEND}")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, f"image=mirror.gcr.io/{FRONTEND}\n")
        self.assertNotIn("library/rust", result.stderr)

    def test_windows_uses_the_bash_bundled_with_git(self) -> None:
        git = pathlib.Path("Program Files/Git")
        exec_path = git / "mingw64/libexec/git-core"
        with (
            patch.object(sys, "platform", "win32"),
            patch.object(subprocess, "check_output", return_value=f"{exec_path}\n"),
            patch.object(subprocess, "run") as run,
        ):
            run_step(SELECT)
        self.assertEqual(run.call_args.args[0][0], str(git / "bin/bash.exe"))

    def test_both_jobs_require_a_syntax_directive(self) -> None:
        for job in (SELECT, TAGGED):
            with self.subTest(job=job):
                result, output = run_step(job, DOCKERFILE.removeprefix("# syntax="))
                self.assertNotEqual(result.returncode, 0)
                self.assertNotIn("imagetools inspect", result.stderr)
                self.assertEqual(output, "")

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

    def test_builds_use_pinned_inputs_and_propagate_failures(self) -> None:
        result, outputs = run_step(
            SELECT,
            DENIED=f"docker.io/{FRONTEND}",
            MISSING=f"docker.io/library/{BUILDER}",
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        settings = dict(line.split("=", 1) for line in outputs.splitlines())
        for step, context in (
            (
                "Build the image from source",
                f"{BUILDER}=docker-image://mirror.gcr.io/library/{BUILDER}",
            ),
            (
                "Build the image again through the release path",
                "builder=release/binaries",
            ),
        ):
            with self.subTest(step=step):
                result, _ = run_step(step, **settings)
                self.assertEqual(result.returncode, 53, result.stderr)
                self.assertIn(
                    f"BUILDKIT_SYNTAX=mirror.gcr.io/{FRONTEND}", result.stderr
                )
                self.assertIn(f"--build-context {context}", result.stderr)
                self.assertIn("--load", result.stderr)

    def test_builds_require_the_selected_inputs(self) -> None:
        steps = (
            ("Build the image from source", "CI_DOCKERFILE"),
            ("Build the image from source", "CI_RUST_CONTEXT"),
            ("Build the image again through the release path", "CI_DOCKERFILE"),
        )
        for step, variable in steps:
            for value in (None, ""):
                with self.subTest(step=step, variable=variable, value=value):
                    settings = {
                        "CI_DOCKERFILE": FRONTEND,
                        "CI_RUST_CONTEXT": f"{BUILDER}=docker-image://{BUILDER}",
                    }
                    if value is None:
                        del settings[variable]
                    else:
                        settings[variable] = value
                    result, _ = run_step(step, **settings)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertNotIn("buildx build", result.stderr)
                    self.assertIn(variable, result.stderr)
