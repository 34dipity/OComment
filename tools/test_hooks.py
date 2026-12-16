from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / ".pre-commit-hooks.yaml"


class PublishedHooks(unittest.TestCase):
    def test_manifest_contract(self) -> None:
        text = MANIFEST.read_text(encoding="utf-8")
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "tools").mkdir()
            script = root / "tools/check_hooks.py"
            shutil.copyfile(ROOT / "tools/check_hooks.py", script)

            def check(source: str, expected: int) -> None:
                (root / MANIFEST.name).write_text(source, encoding="utf-8")
                result = subprocess.run(
                    [sys.executable, str(script)],
                    cwd=root,
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(
                    result.returncode, expected, result.stdout + result.stderr
                )

            check(text, 0)
            check(text.replace("[text]", "\n    - text"), 0)
            for before, after in [
                ("ocomment-tidy", "ocomment-check"),
                ("fix --tidy", "fix"),
                ("require_serial: true", "require_serial: false"),
                ("types: [text]", "types: [text]\n  files: '[.]rs$'"),
                ("types: [text]", "types: [text]\n  exclude: 'Main.hs'"),
                ("types: [text]", "types: [text]\n  unknown_option: true"),
                ("types: [text]", "types: [python]"),
                ("types: [text]", "types: text"),
                ("language: system", "language: unsupported"),
            ]:
                with self.subTest(after=after):
                    changed = text.replace(before, after)
                    self.assertNotEqual(changed, text)
                    check(changed, 1)

    def test_pre_commit_runs_every_entry_on_an_extensionless_script(self) -> None:
        hooks = yaml.safe_load(MANIFEST.read_text(encoding="utf-8"))
        binary = (
            ROOT
            / "rust/target/debug"
            / ("ocomment.exe" if os.name == "nt" else "ocomment")
        )
        self.assertTrue(
            binary.is_file(), f"Build {binary} before running the hook tests."
        )
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            env = {
                k: v
                for k, v in os.environ.items()
                if not k.startswith("GIT_") and k != "SKIP"
            }
            env["GIT_CONFIG_GLOBAL"] = os.devnull
            env["GIT_CONFIG_NOSYSTEM"] = "1"
            env["PRE_COMMIT_HOME"] = str(root / "cache")
            env["PATH"] = str(binary.parent) + os.pathsep + env["PATH"]
            subprocess.run(["git", "init", "-q"], cwd=root, env=env, check=True)
            (root / ".pre-commit-config.yaml").write_text(
                yaml.safe_dump({"repos": [{"repo": "local", "hooks": hooks}]}),
                encoding="utf-8",
            )
            (root / ".ocomment.toml").write_text(
                "version = 1\n[policy]\nmode = 'conservative'\n[policy.allow]\ntags = ['NOTE']\n"
                "[style]\nspace_after_marker = true\n",
                encoding="utf-8",
            )
            path = root / "run"
            header = b"#!/usr/bin/env runghc\n{-# LANGUAGE LambdaCase #-}\n"
            body = b"main = pure ()\n"
            original = b"--NOTE: keep\n-- remove\n"
            tidy = b"-- NOTE: keep\n-- remove\n"
            fixed = b"-- NOTE: keep\n\n"
            for hook, comment, status in [
                ("ocomment-check", original, 1),
                ("ocomment-tidy", tidy, 1),
                ("ocomment-fix", fixed, 1),
                ("ocomment-check", fixed, 0),
            ]:
                path.write_bytes(header + (original if status else fixed) + body)
                subprocess.run(["git", "add", "run"], cwd=root, env=env, check=True)
                result = subprocess.run(
                    ["pre-commit", "run", hook, "--all-files", "--verbose"],
                    cwd=root,
                    env=env,
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(
                    result.returncode, status, result.stdout + result.stderr
                )
                self.assertIn(f"hook id: {hook}", result.stdout)
                self.assertNotIn("Skipped", result.stdout)
                self.assertEqual(
                    path.read_bytes(), header + comment + body, result.stdout
                )


@unittest.skipUnless(hasattr(os, "openpty"), "needs a pseudo-terminal")
class InteractiveFix(unittest.TestCase):
    def run_summary_session(
        self, script: bytes, files: dict[str, bytes], *args: str
    ) -> tuple[int, bytes, bytes, dict[str, bytes]]:
        binary = ROOT / "rust/target/debug/ocomment"
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / ".ocomment.toml").write_text(
                'version = 1\n[style]\nwrap = "sentence"\n', encoding="utf-8"
            )
            for name, source in files.items():
                (root / name).write_bytes(source)
            master, slave = os.openpty()
            try:
                os.write(master, script)
                result = subprocess.run(
                    [
                        binary, "fix", "-i", "--color", "never", "--hyperlinks", "never",
                        "--layout", "compact", *args, *files,
                    ],
                    cwd=root,
                    env={**os.environ, "XDG_CONFIG_HOME": directory},
                    stdin=slave,
                    stdout=slave,
                    stderr=subprocess.PIPE,
                    timeout=15,
                    check=False,
                )
                os.set_blocking(master, False)
                output = os.read(master, 8192)
            finally:
                os.close(master)
                os.close(slave)
            written = {name: (root / name).read_bytes() for name in files}
            return result.returncode, output, result.stderr, written

    def test_pending_summary_stops_interactive_fix(self) -> None:
        summary = b"/// Short summary. " + b"x" * 186 + b"\npub fn example() {}\n"
        files = {"sample.rs": summary}
        for args in ((), ("--format", "human")):
            with self.subTest(args=args):
                code, output, notes, written = self.run_summary_session(b"y\n", files, *args)
                self.assertEqual(code, 1, (output, notes))
                self.assertIn(b"sample.rs:1:1: warning[rust-summary]", output)
                self.assertNotIn(b"Remove?", output)
                self.assertNotIn(b"Nothing to fix", notes)
                self.assertEqual(written, files)

    def test_summary_positions_follow_only_accepted_edits(self) -> None:
        summary = b"/// Short summary. " + b"x" * 186 + b"\npub fn example() {}\n"
        original = b"// remove\n" + summary
        files = {"a.rs": original, "b.rs": summary}
        for answer in (b"y", b"n", b"a", b"d", b"q", b"x"):
            with self.subTest(answer=answer):
                code, output, _, written = self.run_summary_session(answer + b"\n", files)
                if answer == b"x":
                    self.assertEqual(code, 0)
                    self.assertNotIn(b"warning[rust-summary]", output)
                    self.assertEqual(written, files)
                    continue
                accepted = answer in (b"y", b"a")
                line = 1 if accepted else 2
                self.assertEqual(code, 1, output)
                self.assertIn(f"a.rs:{line}:1: warning[rust-summary]".encode(), output)
                self.assertIn(b"b.rs:1:1: warning[rust-summary]", output)
                self.assertEqual(output.count(b"warning[rust-summary]"), 2)
                self.assertEqual(written["a.rs"], summary if accepted else original)
                self.assertEqual(written["b.rs"], summary)

    def test_accepted_edits_keep_the_denied_skip_status(self) -> None:
        binary = ROOT / "rust/target/debug/ocomment"
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            generated = root / "generated.rs"
            header = b"// Code generated by a tool. DO NOT EDIT.\n"
            generated.write_bytes(header)
            ordinary = root / "ordinary.rs"
            ordinary.write_bytes(b"fn main() {} // remove\n")
            master, slave = os.openpty()
            try:
                os.write(master, b"y\n")
                result = subprocess.run(
                    [
                        binary,
                        "fix",
                        "-i",
                        "--deny-skipped=generated-file",
                        generated.name,
                        ordinary.name,
                    ],
                    cwd=root,
                    env={**os.environ, "XDG_CONFIG_HOME": directory},
                    stdin=slave,
                    stdout=slave,
                    stderr=subprocess.PIPE,
                    timeout=15,
                    check=False,
                )
            finally:
                os.close(master)
                os.close(slave)
            self.assertEqual(generated.read_bytes(), header)
            self.assertEqual(ordinary.read_bytes().strip(), b"fn main() {}")
            self.assertEqual(result.returncode, 1, result.stderr)
            self.assertIn(b"--include-generated", result.stderr)


class PublishedAction(unittest.TestCase):
    def check_counts(
        self,
        source: bytes,
        args: str,
        binary: str | None = None,
        *,
        command: str = "check",
        config: str | None = None,
    ) -> tuple[dict[str, str], str]:
        action = yaml.safe_load((ROOT / "action.yml").read_text(encoding="utf-8"))
        steps = action["runs"]["steps"]
        script = next(step["run"] for step in steps if step.get("id") == "run")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "sample.rs").write_bytes(source)
            if config is not None:
                (root / ".ocomment.toml").write_text(config, encoding="utf-8")
            result = subprocess.run(
                ["bash", "-c", script],
                cwd=root,
                env={
                    "PATH": os.environ["PATH"],
                    "XDG_CONFIG_HOME": directory,
                    "GITHUB_OUTPUT": "outputs",
                    "GITHUB_STEP_SUMMARY": "summary",
                    "RUNNER_TEMP": directory,
                    "OCOMMENT_BIN": binary or str(ROOT / "rust/target/debug/ocomment"),
                    "INPUT_COMMAND": command,
                    "INPUT_FORMAT": "github",
                    "INPUT_POLICY": "",
                    "INPUT_PATHS": "sample.rs",
                    "INPUT_ARGS": args,
                    "INPUT_SARIF_FILE": "results.sarif",
                    "INPUT_UPLOAD_SARIF": "false",
                    "INPUT_WORKING_DIRECTORY": ".",
                    "INPUT_STEP_SUMMARY": "true",
                },
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            lines = iter((root / "outputs").read_text(encoding="utf-8").splitlines())
            outputs = {}
            for header in lines:
                name, separator = header.split("<<", 1)
                outputs[name] = next(lines)
                self.assertEqual(next(lines), separator)
            summary = root / "summary"
            return outputs, summary.read_text(encoding="utf-8") if summary.exists() else ""

    def verdict(
        self, outputs: dict[str, str], fail: str
    ) -> subprocess.CompletedProcess[str]:
        action = yaml.safe_load((ROOT / "action.yml").read_text(encoding="utf-8"))
        step = action["runs"]["steps"][-1]
        environment = {"PATH": os.environ["PATH"], "FAIL_ON_FINDINGS": fail}
        for name, expression in step["env"].items():
            if expression.startswith("${{ steps.run.outputs."):
                key = expression.removeprefix("${{ steps.run.outputs.").removesuffix(" }}")
                environment[name] = outputs[key]
        return subprocess.run(
            ["bash", "-c", step["run"]],
            env=environment,
            capture_output=True,
            text=True,
            check=False,
        )

    def test_diff_counts_a_summary_decision_even_without_a_patch(self) -> None:
        config = 'version = 1\n[style]\nwrap = "sentence"\n'
        source = b"/// Short summary. " + b"x" * 186 + b"\npub fn example() {}\n"
        outputs, _ = self.check_counts(source, "", command="diff", config=config)
        self.assertEqual(outputs["exit-code"], "0")
        self.assertEqual(outputs["files-with-findings"], "1")
        self.assertEqual(outputs["findings-count"], "0")
        blocked = self.verdict(outputs, "true")
        self.assertEqual(blocked.returncode, 1, blocked.stdout)
        self.assertIn("::error::", blocked.stdout)
        allowed = self.verdict(outputs, "false")
        self.assertEqual(allowed.returncode, 0, allowed.stdout)
        self.assertIn("::notice::", allowed.stdout)
        clean, _ = self.check_counts(b"fn main() {}\n", "", command="diff", config=config)
        self.assertEqual(self.verdict(clean, "true").returncode, 0)

    def test_findings_waiver_preserves_the_coverage_gate(self) -> None:
        generated = b"// Code generated by a tool. DO NOT EDIT.\n"
        argument = "--deny-skipped=generated-file"
        denied, _ = self.check_counts(generated, argument)
        findings, _ = self.check_counts(b"fn main() {} // remove\n", argument)
        self.assertEqual(findings["findings-count"], "1")
        self.assertEqual(self.verdict(findings, "false").returncode, 0)
        self.assertEqual(self.verdict(findings, "true").returncode, 1)
        for fail in ("false", "true"):
            with self.subTest(fail=fail):
                result = self.verdict(denied, fail)
                self.assertEqual(result.returncode, 1, result.stdout)
                self.assertIn("--deny-skipped", result.stdout)

    def test_coverage_requires_an_explicit_result_from_the_binary(self) -> None:
        for binary in ("true", "false"):
            with self.subTest(binary=binary):
                outputs, _ = self.check_counts(b"", "--deny-skipped", binary)
                result = self.verdict(outputs, "false")
                self.assertEqual(result.returncode, 2, result.stdout)
                self.assertIn("--deny-skipped", result.stdout)

    def test_the_end_of_options_does_not_hide_the_coverage_summary(self) -> None:
        source = b"// Code generated by a tool. DO NOT EDIT.\n"
        outputs, _ = self.check_counts(source, "--deny-skipped=generated-file --")
        self.assertEqual(outputs["denied-skips"], "1")
        self.assertEqual(self.verdict(outputs, "false").returncode, 1)

    def test_denied_coverage_cannot_publish_zero_findings(self) -> None:
        source = b"// Code generated by a tool. DO NOT EDIT.\n"
        denied, summary = self.check_counts(source, "--deny-skipped=generated-file")
        self.assertEqual(denied["exit-code"], "1")
        self.assertEqual(denied["files-scanned"], "0")
        self.assertEqual(denied["findings-count"], "")
        self.assertEqual(denied["files-with-findings"], "")
        self.assertEqual(denied["denied-skips"], "1")
        self.assertIn("Denied skips", summary)
        allowed, _ = self.check_counts(source, "--deny-skipped")
        self.assertEqual(allowed["exit-code"], "0")
        self.assertEqual(allowed["denied-skips"], "0")
        self.assertEqual(allowed["findings-count"], "0")

    def test_verdict_does_not_assume_every_finding_is_a_removal(self) -> None:
        for code, fail, expected, message in [
            ("0", "true", 0, "exit"),
            ("1", "true", 1, "::error::"),
            ("1", "false", 0, "::notice::"),
            ("2", "false", 2, "::error::"),
            ("0", "invalid", 2, "fail-on-findings"),
        ]:
            with self.subTest(code=code, fail=fail):
                outputs = {
                    "exit-code": code,
                    "files-with-findings": "0",
                    "coverage-requested": "false",
                    "denied-skips": "",
                }
                result = self.verdict(outputs, fail)
                self.assertEqual(
                    result.returncode, expected, result.stdout + result.stderr
                )
                self.assertIn(message, result.stdout)
                self.assertNotIn("removable", result.stdout)
                if code == "1":
                    self.assertIn("findings", result.stdout)

    def test_tidy_cannot_supply_a_removal_verdict_or_sarif_upload(self) -> None:
        action = yaml.safe_load((ROOT / "action.yml").read_text(encoding="utf-8"))
        steps = action["runs"]["steps"]
        script = next(step["run"] for step in steps if step.get("id") == "run")
        for paths, args, upload, expected in (
            ("src", "--tidy", False, 2),
            ("src", "-q\t--tidy --staged", True, 2),
            ("src --tidy", "", True, 2),
            ("./--tidy", "-q", False, 0),
            ("src", "-- --tidy", False, 0),
        ):
            with (
                self.subTest(paths=paths, args=args),
                tempfile.TemporaryDirectory() as directory,
            ):
                root = Path(directory)
                report = root / "result.sarif"
                report.write_bytes(b"previous report")
                result = subprocess.run(
                    ["bash", "-c", script],
                    cwd=root,
                    env={
                        "PATH": os.environ["PATH"],
                        "GITHUB_OUTPUT": "outputs",
                        "RUNNER_TEMP": ".",
                        "OCOMMENT_BIN": "true",
                        "INPUT_COMMAND": "diff",
                        "INPUT_FORMAT": "sarif" if upload else "github",
                        "INPUT_POLICY": "",
                        "INPUT_PATHS": paths,
                        "INPUT_ARGS": args,
                        "INPUT_SARIF_FILE": report.name,
                        "INPUT_UPLOAD_SARIF": "true" if upload else "false",
                        "INPUT_WORKING_DIRECTORY": ".",
                        "INPUT_STEP_SUMMARY": "false",
                    },
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(
                    result.returncode, expected, result.stdout + result.stderr
                )
                if expected:
                    self.assertIn("::error::", result.stdout)
                    self.assertIn("--tidy", result.stdout)
                self.assertEqual((root / "outputs").exists(), expected == 0)
                self.assertEqual(report.read_bytes(), b"previous report")
