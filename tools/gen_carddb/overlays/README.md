# Card database overlays

Drop `*.json` files here to patch or extend the generated Standard card table
without forking `tcgdex/cards-database`. Overlays are applied in filename order
after the tcgdex checkout is parsed and before Functional Card IDs are assigned.

```json
{
  "version": 1,
  "prints": [
    {
      "set": "SVI",
      "num": "196",
      "card": {
        "name": { "en": "Ultra Ball" },
        "category": "Trainer",
        "trainerType": "Item",
        "effect": { "en": "You may discard 2 cards from your hand. If you do, search your deck for a Pokémon, reveal it, and put it into your hand. Then, shuffle your deck." },
        "regulationMark": "G"
      }
    },
    {
      "set": "FIX",
      "num": "1",
      "card": {
        "name": { "en": "Fixture Card" },
        "category": "Trainer",
        "trainerType": "Item",
        "effect": { "en": "Draw a card." },
        "regulationMark": "J"
      }
    }
  ]
}
```

Rules:

- Matching `(set, num)` replaces that print (errata / missing fields).
- A new `(set, num)` appends a print. If its functional signature is new, a
  new `CardDefId` is appended; existing IDs never move.
- Never change an existing print's functional signature (name, HP, type, stage,
  attacks, abilities) in a production overlay; that would renumber IDs.
- `tools/gen_carddb/rotation_drill.mjs` uses `fixtures/overlays/` to prove the
  append-only contract.
