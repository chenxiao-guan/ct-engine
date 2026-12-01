#!/usr/bin/env python3
"""Regenerate the committed `ct-ui/1` golden fixtures.

Requires an installed `ct_engine` wheel (or `maturin develop`). Run:

    make ui-fixture

The fixtures are intentionally produced from the public Python API so they
exercise exactly what `ct-arena` will consume.
"""

from __future__ import annotations

import json
import random
from pathlib import Path

import ct_engine

ROOT = Path(__file__).resolve().parents[2]
OUT_DIR = ROOT / "contracts" / "ct-ui" / "1"
SEED = 20240601
SNAPSHOT_POINTS = (0, 10, 25)


def write_json(name: str, payload: object) -> None:
    path = OUT_DIR / name
    path.write_text(
        json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {path.relative_to(ROOT)}")


def build_golden_game() -> dict:
    decks = ct_engine.builtin_decks()
    deck0 = decks["fire"]
    deck1 = decks["water_grass"]
    game = ct_engine.Game(deck0, deck1, seed=SEED)
    rng = random.Random(SEED)

    points = list(SNAPSHOT_POINTS)
    snapshots = []
    script = []
    last_point = max(points)
    for step in range(last_point + 1):
        if step in points:
            viewer = game.acting_player()
            if viewer is None:
                raise RuntimeError(f"game ended before snapshot point {step}")
            snapshots.append(
                {
                    "after_actions": len(script),
                    "snapshot": game.ui_snapshot(viewer),
                }
            )
        if step == last_point:
            break
        legal = game.legal_actions()
        if not legal:
            raise RuntimeError(f"no legal action at step {step}")
        action = int(rng.choice(legal))
        script.append(action)
        game.step(action)

    return {
        "protocol": ct_engine.UI_PROTOCOL,
        "action_space": ct_engine.N_ACTIONS,
        "seed": SEED,
        "deck0": deck0,
        "deck1": deck1,
        "script": script,
        "snapshots": snapshots,
    }


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    write_json("action-index.json", ct_engine.action_index_descriptors())
    write_json("golden-game.json", build_golden_game())


if __name__ == "__main__":
    main()
