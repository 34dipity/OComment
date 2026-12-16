from __future__ import annotations

import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
DOCKERFILE = (ROOT / "Dockerfile").read_text(encoding="utf-8")


class DockerBuild(unittest.TestCase):
    def test_dockerfile_pins_the_frontend(self) -> None:
        self.assertRegex(
            DOCKERFILE.splitlines()[0],
            r"^# syntax=docker/dockerfile:1@sha256:[0-9a-f]{64}$",
        )
