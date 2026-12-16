import os
import subprocess
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory


class SchemaChecks(unittest.TestCase):
    def test_summary_examples_ignore_user_configuration(self) -> None:
        with TemporaryDirectory() as directory:
            config = Path(directory) / "ocomment" / "config.toml"
            config.parent.mkdir()
            config.write_text("invalid TOML", encoding="utf-8")
            result = subprocess.run(
                [sys.executable, "-m", "tools.validate_schemas"],
                check=False,
                capture_output=True,
                env={**os.environ, "XDG_CONFIG_HOME": directory},
            )
            self.assertEqual(result.returncode, 0, result.stderr.decode())
            self.assertIn(b"summary schemas validate", result.stdout)

    def test_schema_self_test_creates_no_persistent_home(self) -> None:
        with TemporaryDirectory() as directory:
            result = subprocess.run(
                [sys.executable, "-m", "tools.validate_schemas", "--self-test"],
                check=True,
                capture_output=True,
                env={**os.environ, "TMPDIR": directory, "TMP": directory, "TEMP": directory},
            )
            self.assertIn(b"artifact URI cases", result.stdout)
            self.assertEqual(list(Path(directory).iterdir()), [])
