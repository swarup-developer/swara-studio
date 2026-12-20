#!/usr/bin/env python3
"""Import the attack zones of a licensed SFZ bank into a browser recording manifest."""
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

def midi(value):
    if value.isdigit():
        return int(value)
    m = re.fullmatch(r"([A-Ga-g])([#b]?)(-?\d+)", value)
    if not m:
        raise ValueError(value)
    semitone = dict(C=0,D=2,E=4,F=5,G=7,A=9,B=11)[m[1].upper()]
    return (int(m[3])+1)*12+semitone+{"":0,"#":1,"b":-1}[m[2]]

def zones(file, allowed_root=None):
    allowed_root = (allowed_root or file.parent).resolve()
    raw = re.sub(r"//[^\n]*", "", file.read_text(encoding="utf-8-sig", errors="replace"))
    opcode = re.compile(r"(\w+)\s*=\s*(.*?)(?=\s+\w+\s*=|$)", re.S)
    global_, group, master, control = {}, {}, {}, {}
    for tag, body in re.findall(r"<(\w+)>([^<]*)", raw):
        d = {k: v.strip().strip('"') for k,v in opcode.findall(body)}
        if tag == "control": control.update(d)
        if tag == "global": global_, master, group = d, {}, {}
        if tag == "master": master, group = d, {}
        if tag == "group": group = d
        if tag != "region": continue
        merged = {**global_, **master, **group, **d}
        if merged.get("trigger", "attack") not in ("attack", "first") or "sample" not in merged:
            continue
        key = merged.get("pitch_keycenter", merged.get("key"))
        if not key or key == "sample": continue
        try: note = midi(key)
        except ValueError: continue
        if not 0 <= note <= 127: continue
        path = file.parent / control.get("default_path", "").replace("\\", "/") / merged["sample"].replace("\\", "/")
        path = path.resolve()
        if not path.is_relative_to(allowed_root):
            continue
        if not path.is_file():
            path = next((p.resolve() for p in file.parent.rglob("*") if p.is_file() and p.resolve().is_relative_to(allowed_root) and p.name.lower() == path.name.lower()), path)
        if not path.is_file() or path.suffix.lower() not in {".wav", ".ogg", ".mp3", ".flac", ".aif", ".aiff"}:
            continue
        try: velocity = (int(merged.get("lovel", "1")) + int(merged.get("hivel", "127"))) // 2
        except ValueError: velocity = 90
        yield note, max(1, min(127, velocity)), path

def main():
    instrument, source, target, *root = sys.argv[1:]
    source, target = Path(source), Path(target)
    selected = {}
    for note, velocity, path in zones(source, Path(root[0]) if root else None):
        selected.setdefault((note,velocity),path)
    if len(selected) < 8:
        raise SystemExit("Not enough mapped recorded notes; refusing incomplete bank.")
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        stage = Path(temp)
        entries = []
        for (note, velocity), path in sorted(selected.items()):
            name = f"note-{note}-{velocity}.mp3"
            subprocess.run(["ffmpeg","-nostdin","-hide_banner","-loglevel","error","-y","-protocol_whitelist","file","-i",str(path),"-t","12","-ar","44100","-codec:a","libmp3lame","-q:a","2",str(stage/name)],check=True,timeout=60)
            entries.append(dict(note=note, velocity=velocity, file=name))
        credit = "Dr. Narayan Bhagawan Raikar (CC0 1.0), Discord SFZ GM Bank"
        (stage/"manifest.json").write_text(json.dumps(dict(instrument=instrument,credit=credit,source="https://github.com/sfzinstruments/Discord-SFZ-GM-Bank",samples=entries),indent=2))
        target.mkdir(exist_ok=True)
        for entry in stage.iterdir():
            if entry.name != "manifest.json": entry.replace(target/entry.name)
        (stage/"manifest.json").replace(target/"manifest.json")
        print(f"Imported {len(entries)} recorded samples into {target}")
if __name__ == "__main__": main()
