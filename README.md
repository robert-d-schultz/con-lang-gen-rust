# con-lang-gen-rust

Generates a fictional language family from one seed: a proto-language, its
descendants over several generations, and the mechanical sound and grammar
changes between them. The result is a pseudo-academic LaTeX pamphlet, written
as if by an English-speaking linguist, with tables, syntax trees, glossed
examples, and generated fonts for each language's script.

This is the Rust rewrite of [con-lang-gen](https://github.com/robert-d-schultz/con-lang-gen).
The design is in [docs/DESIGN.md](docs/DESIGN.md).

## Layout

| Path | What |
| --- | --- |
| `engine/` | The seeded simulation; writes the JSON family record |
| `publisher/` | Reads the record; builds the LaTeX pamphlet and fonts |
| `viewer/` | Read-only web viewer for a family record |
| `data/` | Catalogues, concept lists, grammatical categories |
| `schema/` | The family-record JSON Schema |
| `golden/` | Golden seeds and expected outputs |
| `docs/` | Design document |

## Building

```
cargo build
cargo test
```

## Licence

The code is MIT-licensed. Generated pamphlets and fonts are released under CC0.
