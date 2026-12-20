#!/usr/bin/env python3
import importlib.util
from io import BytesIO
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("fetch_piano", Path(__file__).with_name("fetch-piano.py"))
piano = importlib.util.module_from_spec(spec)
spec.loader.exec_module(piano)


def fixture(layer, missing=None, invalid=None):
    buf = BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as archive:
        for _, name in piano.NOTES:
            if name == missing:
                continue
            data = b"wrong" if name == invalid else b"OggS" + bytes(32)
            info = tarfile.TarInfo(f"package/audio/{name}v{layer}.ogg")
            info.size = len(data)
            archive.addfile(info, BytesIO(data))
    return buf.getvalue()


class PianoImporterTests(unittest.TestCase):
    def test_all_recordings_and_existing_bank_validation(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            with patch.object(piano, "download_layer", side_effect=fixture):
                piano.install(root)
            self.assertTrue(piano.validate_bank(root))
            self.assertEqual(len(list(root.glob("*.ogg"))), 90)
            self.assertTrue((root / "note-63-72.ogg").is_file())  # D#4
            with patch.object(piano, "download_layer", side_effect=AssertionError("unnecessary download")):
                piano.install(root)
            (root / "note-63-72.ogg").unlink()
            self.assertFalse(piano.validate_bank(root))

    def test_incomplete_archive_is_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            with self.assertRaisesRegex(ValueError, "missing"):
                piano.extract_layer(fixture(8, missing="D#4"), 8, 72, Path(temp))

    def test_invalid_recording_is_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            with self.assertRaisesRegex(ValueError, "Invalid OGG"):
                piano.extract_layer(fixture(4, invalid="A0"), 4, 36, Path(temp))


if __name__ == "__main__":
    unittest.main()
