#!/usr/bin/env python3
from __future__ import annotations

import pathlib
import tempfile
import unittest
from typing import TYPE_CHECKING

if TYPE_CHECKING or __package__:
    from . import sync_release_docs
else:
    import sync_release_docs


class SyncReleaseDocsTests(unittest.TestCase):
    def fixture(self, version: str = "0.2.0") -> pathlib.Path:
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = pathlib.Path(temporary.name)
        (root / "rust").mkdir()
        (root / "rust/Cargo.toml").write_text(
            f'[workspace]\n[workspace.package]\nversion = "{version}"\n',
            encoding="utf-8",
        )
        examples = {
            "README.md": "34dipity/OComment@v0.1.0\n",
            "docs/ci.md": "rev: v0.1.0\n",
            "docs/docker.md": "ghcr.io/34dipity/ocomment:0.1.0\n",
            "docs/installation.md": "gh release download v0.1.0\n",
            "docs/verify.md": "refs/tags/v0.1.0\n",
        }
        for relative, text in examples.items():
            path = root / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
        return root

    def test_reports_stale_pins(self) -> None:
        self.assertEqual(
            sync_release_docs.failures(self.fixture()),
            [
                f"{relative} pins 0.1.0, expected workspace version 0.2.0"
                for relative in sync_release_docs.PINNED_DOCS
            ],
        )

    def test_synchronizes_every_document(self) -> None:
        root = self.fixture()
        self.assertEqual(sync_release_docs.synchronize(root), len(sync_release_docs.PINNED_DOCS))
        self.assertEqual(sync_release_docs.failures(root), [])
        for relative in sync_release_docs.PINNED_DOCS:
            text = (root / relative).read_text(encoding="utf-8")
            self.assertIn("0.2.0", text)
            self.assertNotIn("0.1.0", text)

    def test_rejects_a_document_without_a_pin(self) -> None:
        root = self.fixture(version="0.1.0")
        (root / "docs/verify.md").write_text("no release example\n", encoding="utf-8")
        self.assertIn(
            f"{pathlib.Path('docs/verify.md')} has no stable OComment version pin",
            sync_release_docs.failures(root),
        )

    def test_a_versionless_readme_needs_no_release_update(self) -> None:
        root = self.fixture(version="0.1.0")
        readme = "# OComment\n\n```sh\ncargo install ocomment --locked\n```\n"
        (root / "README.md").write_text(readme, encoding="utf-8")
        self.assertEqual(sync_release_docs.failures(root), [])
        self.assertEqual(sync_release_docs.synchronize(root), 0)
        self.assertEqual((root / "README.md").read_text(encoding="utf-8"), readme)


if __name__ == "__main__":
    unittest.main()
