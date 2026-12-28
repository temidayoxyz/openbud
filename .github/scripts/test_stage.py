"""Check the release gate using temporary files, without publishing anything."""
import hashlib
import tempfile
import unittest
import json
from pathlib import Path

from stage import PACKAGES, stage


class ReleaseGate(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.version = json.loads(Path("web/package.json").read_text())["version"]
        self.source = Path(folder.name) / "artifacts"
        self.out = Path(folder.name) / "dist"
        for target, suffixes in PACKAGES.items():
            directory = self.source / f"OpenBud-{target}"
            directory.mkdir(parents=True)
            for suffix in suffixes:
                (directory / f"OpenBud_{self.version}_{suffix}").write_text(suffix)

    def test_complete(self):
        stage("v"+self.version, self.source, self.out)
        sums = (self.out / "SHA256SUMS.txt").read_text().splitlines()
        self.assertEqual(len(sums), 7)
        for line in sums:
            digest, name = line.split()
            self.assertEqual(digest, hashlib.sha256((self.out / name).read_bytes()).hexdigest())

    def test_missing_intel(self):
        next(self.source.rglob("*x64.dmg")).unlink()
        with self.assertRaises(ValueError):
            stage("v"+self.version, self.source, self.out)

    def test_unexpected(self):
        (self.source / "unexpected").touch()
        with self.assertRaises(ValueError):
            stage("v"+self.version, self.source, self.out)

    def test_mismatch(self):
        with self.assertRaises(ValueError):
            stage("v0.0.0", self.source, self.out)


if __name__ == "__main__":
    unittest.main()
