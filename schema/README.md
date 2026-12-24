The family-record JSON Schema, `family-record.schema.json`, generated from
the engine's types:

```
cargo run -p conlang-engine -- schema --out schema/family-record.schema.json
```

A test (`engine/tests/families/invariants.rs`) fails if the checked-in schema is out
of date. Segments, words, morphs and rules appear as strings: IPA and rule
notation, which parse back losslessly. `schema_version` in the record is
bumped whenever its shape changes incompatibly.
