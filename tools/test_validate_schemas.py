import os
import subprocess
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory


class SchemaChecks(unittest.TestCase):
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
