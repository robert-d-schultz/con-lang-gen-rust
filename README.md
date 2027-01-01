# con-lang-gen-rust

Generates a fictional language family from one seed: a proto-language, its
descendants over several generations, and the mechanical sound and grammar
changes between them. The result is a pseudo-academic LaTeX pamphlet, written
as if by an English-speaking linguist, with tables, syntax trees, glossed
examples, and generated fonts for each language's script.

This is the Rust rewrite of [con-lang-gen](https://github.com/robert-d-schultz/con-lang-gen).
The documentation starts at [docs/README.md](docs/README.md).

## Layout

| Path | What |
| --- | --- |
| `engine/` | The seeded simulation; writes the JSON family record |
| `publisher/` | Reads the record; builds the LaTeX pamphlet and fonts |
| `viewer/` | Read-only web viewer for a family record |
| `data/` | Catalogues, concept lists, grammatical categories |
| `schema/` | The family-record JSON Schema |
| `golden/` | Golden seeds and expected outputs |
| `docs/` | [Design, architecture, how each part works, open issues](docs/README.md) |

## Building

```
cargo build
./check.sh
```

## Use

```
cargo run -p conlang-engine -- generate --seed 42 --out family.json
cargo run -p conlang-publisher -- --record family.json --out build --pdf
```

The first command writes the family record. The second writes
`build/pamphlet.tex` and, with `--pdf`, `build/pamphlet.pdf`. Building the
PDF needs [Tectonic](https://github.com/tectonic-typesetting/tectonic/releases)
(one executable on your PATH; it downloads the LaTeX packages it needs on
first use) or LuaLaTeX. To
browse a record, open `viewer/index.html` and drop the record onto it.

The prose comes from templates. A language model can polish it for style,
which is off by default and costs money. Copy `polish.example.toml` to
`polish.toml`, fill in the provider, model, key and spending cap, and add
`--polish polish.toml` to the second command. Add `--estimate` as well to see
the likely cost without sending anything. The model never handles the forms,
numbers and names, a rewrite that breaks a rule is thrown away, and polished
paragraphs are cached so that none is paid for twice.

The family is a dated tree of a proto-language, its
descendants over three or four generations (some extinct), and the sound
laws, grammatical changes and word replacements on every branch. Its peoples
live on a map with coasts, mountains and rivers, where all land is settled:
their territories spread and shrink, and they migrate at the cost of
others, and neighbours borrow words from each other. The pamphlet has an
introduction with a circular family tree, the reconstructed homeland with the
archaeological sites that speak for it, and maps of the family's spread, and then goes back in time:
from the living languages, through those known from writing, to the ancestors
and the proto-language, which are reconstructed. Every language has a chapter
with a grammar sketch, glossed example sentences, its writing system, the sound
laws and other changes that made it, and its words. Before the reconstructions
stands their evidence: cognate sets, sound correspondences and the descent of
the scripts. An appendix has one short text in the proto-language and every
attested language. Each script is set in a font
generated for it, written to `build/fonts/`. Known faults are listed in
[docs/ISSUES.md](docs/ISSUES.md), and what is not built yet in
[docs/IDEAS.md](docs/IDEAS.md).

## Licence

The code is MIT-licensed. Generated pamphlets and fonts are released under CC0.
