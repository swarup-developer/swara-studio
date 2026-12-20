#!/usr/bin/env python3
"""Mirror three real Salamander piano layers from pinned npm package archives."""

from concurrent.futures import ThreadPoolExecutor
from io import BytesIO
from pathlib import Path, PurePosixPath
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen
import json
import os
import re
import sys
import tarfile
import tempfile
import time

VERSION = "1.0.5"
LAYERS = [(4, 36), (8, 72), (12, 112)]
ROOT = Path(__file__).resolve().parent.parent / "frontend/static/samples/splendid-grand"
NOTES = [(21, "A0"), (108, "C8")] + [
    (12 * (octave + 1) + offset, f"{name}{octave}")
    for octave in range(1, 8)
    for offset, name in [(0, "C"), (3, "D#"), (6, "F#"), (9, "A")]
]
AUDIO_LIMIT = 8_000_000
ARCHIVE_LIMIT = 20_000_000


def sample_name(note, velocity):
    return f"note-{note}-{velocity}.ogg"


def valid_audio(data):
    return 27 <= len(data) <= AUDIO_LIMIT and data.startswith(b"OggS")


def validate_bank(root):
    try:
        manifest = json.loads((root / "manifest.json").read_text())
        entries = manifest["samples"]
        expected = {(n, v, sample_name(n, v)) for n, _ in NOTES for _, v in LAYERS}
        actual = {(e["note"], e["velocity"], e["file"]) for e in entries}
        if actual != expected or len(entries) != len(expected):
            return False
        return all(valid_audio((root / name).read_bytes()) for _, _, name in expected)
    except (OSError, ValueError, TypeError, KeyError):
        return False


def package_url(layer):
    name = f"piano-velocity{layer}"
    return f"https://registry.npmjs.org/@audio-samples/{name}/-/{name}-{VERSION}.tgz"


def download_layer(layer):
    url = package_url(layer)
    for attempt in range(3):
        try:
            req = Request(url, headers={"User-Agent": "SwaraStudio-recording-installer/2"})
            with urlopen(req, timeout=60) as response:
                data = response.read(ARCHIVE_LIMIT + 1)
            if len(data) > ARCHIVE_LIMIT or not data.startswith(b"\x1f\x8b"):
                raise ValueError("Invalid or oversized npm archive")
            return data
        except (HTTPError, URLError, OSError, ValueError) as error:
            print(f"Layer {layer}: {error} ({url})", file=sys.stderr, flush=True)
            if attempt == 2 or (isinstance(error, HTTPError) and error.code == 404):
                raise RuntimeError(f"Failed to download piano layer {layer} from {url}") from error
            time.sleep(2 ** attempt)


def extract_layer(archive, layer, velocity, stage):
    # Read only the expected audio members. Never extract arbitrary archive paths.
    expected = {f"{name}v{layer}.ogg".lower(): note for note, name in NOTES}
    entries = {}
    with tarfile.open(fileobj=BytesIO(archive), mode="r:gz") as package:
        for member in package:
            if not member.isfile():
                continue
            path = PurePosixPath(member.name)
            # Support the npm package's audio/ directory without relying on URL encoding.
            key = path.name.lower()
            if key not in expected or "audio" not in path.parts:
                continue
            if member.size > AUDIO_LIMIT:
                raise ValueError(f"Oversized recording: {member.name}")
            stream = package.extractfile(member)
            if stream is None:
                raise ValueError(f"Unreadable recording: {member.name}")
            data = stream.read(AUDIO_LIMIT + 1)
            if not valid_audio(data):
                raise ValueError(f"Invalid OGG recording: {member.name}")
            note = expected.pop(key)
            file = sample_name(note, velocity)
            (stage / file).write_bytes(data)
            entries[note] = {"note": note, "velocity": velocity, "file": file}
    if expected:
        raise ValueError(f"Layer {layer} is missing {len(expected)} recording(s): {', '.join(sorted(expected))}")
    return list(entries.values())


def install(root=ROOT):
    root.mkdir(parents=True, exist_ok=True)
    if validate_bank(root):
        print("Local piano recordings already installed and validated.", flush=True)
        return
    with tempfile.TemporaryDirectory(dir=root) as temp:
        stage = Path(temp)
        entries = []
        def fetch_layer(pair):
            layer, velocity = pair
            print(f"Downloading piano velocity layer {layer} from npm registry...", flush=True)
            results = extract_layer(download_layer(layer), layer, velocity, stage)
            print(f"Validated {len(results)} recordings in layer {layer}.", flush=True)
            return results
        with ThreadPoolExecutor(max_workers=3) as pool:
            for layer_entries in pool.map(fetch_layer, LAYERS):
                entries.extend(layer_entries)
        entries.sort(key=lambda entry: (entry["note"], entry["velocity"]))
        manifest = {
            "instrument": "Salamander Yamaha C5",
            "credit": "Alexander Holm (CC BY 3.0), Salamander Grand Piano V3; OGG conversion by @audio-samples",
            "source": "https://archive.org/details/SalamanderGrandPianoV3",
            "license": "https://creativecommons.org/licenses/by/3.0/",
            "samples": entries,
        }
        (stage / "manifest.json").write_text(json.dumps(manifest, indent=2))
        if not validate_bank(stage):
            raise RuntimeError("Downloaded piano sample bank failed validation.")
        # Publish the manifest last, after every expected recording is on disk.
        for entry in entries:
            os.replace(stage / entry["file"], root / entry["file"])
        os.replace(stage / "manifest.json", root / "manifest.json")
        print(f"Installed {len(entries)} real grand piano recordings.", flush=True)


if __name__ == "__main__":
    try:
        install()
    except Exception as error:
        print(f"Piano installation failed: {error}", file=sys.stderr)
        raise SystemExit(1)
