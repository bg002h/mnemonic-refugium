"""Compare the public packing fixtures with an engraving checkout's sysw_vectors.json."""

import argparse
import json
from pathlib import Path


def vectors(path):
    entries = json.loads(path.read_text(encoding="utf-8"))
    by_name = {entry["name"]: entry for entry in entries}
    if len(entries) != len(by_name):
        raise SystemExit(f"duplicate vector name in {path}")
    return by_name


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="upstream sysw_vectors.json")
    upstream = vectors(parser.parse_args().source)
    local = vectors(Path(__file__).resolve().parents[1] / "crates/mr-codec/tests/fixtures/sysw_vectors.json")
    required = {"S-A", "S-G", "S-I", "S-J"}
    stale = sorted(name for name in required | local.keys()
                   if name not in local or local[name] != upstream.get(name))
    if stale:
        raise SystemExit("missing or stale public packing vectors: " + ", ".join(stale))
    print(f"{len(local)} public packing vectors match")


if __name__ == "__main__":
    main()
