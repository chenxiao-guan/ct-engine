"""10-line M4 smoke test: deal a Standard meta game, play, snapshot, replay."""
import json

import numpy as np
import ct_engine

decks = ct_engine.builtin_decks()
game = ct_engine.Game(decks["Dragapult"], decks["N's Zoroark"], seed=42)
rng = np.random.default_rng(42)
while not game.is_over() and game.turn() < 4:
    game.step(int(rng.choice(game.legal_actions())))
print("turn", game.turn(), "digest", game.state_digest())
snapshot = game.to_snapshot_json("quickstart", "10-line example")
restored = ct_engine.Game.from_snapshot_json(snapshot)
print("scenario roundtrip:", restored.state_digest() == game.state_digest())
print("rule_hash:", ct_engine.rule_hash())
print(json.loads(ct_engine.meta_report())["coverage"])
