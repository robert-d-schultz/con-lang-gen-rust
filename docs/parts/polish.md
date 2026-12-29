# The polish pass

`publisher/src/polish/`. With `--polish polish.toml` a language model rewrites the templates' prose for flow. It is off by default, costs money, and makes the book's wording no longer follow from the seed. `polish.example.toml` explains the settings.

**Prose is found in the finished LaTeX** (`prose.rs`), so templates need no markup for it: lines in the main matter outside every environment that begin with a letter and have only inline commands. Paragraphs with fewer than 12 words of their own are left alone. Captions, tables, examples, translations and the colophon are never sent.

**Facts are frozen.** Commands, glosses, numbers, names, citations and everything outside ASCII become numbered markers: "[1] split into [2] and [3]." A list says what each stands for, but the model never writes a fact out and so can't misspell one.

**Neighbours go together.** A request has up to ten paragraphs, in the order of the book, and asks that no two of them open alike.

**Rewrites are checked.** The markers must all be there, once each and in order. No number, name, negative or loaded word ("usually", "before", "voiced") may be new, and the length must be similar. Anything else keeps the template's paragraph. The check is strict because a good rewrite refused costs little. It is no proof, which is one more reason why the pass is off by default.

**Providers** (`provider.rs`): Anthropic's API, OpenAI's and whatever offers the same, and any program that reads a prompt and writes a reply. One that fails stops the polishing, never the book.

**Cost.** `--estimate` shows the price and sends nothing. A request is sent only if the most it could cost still fits under the cap. The prices come from the settings, so the cap is as right as they are.

**The cache** has a file per paragraph, named by a hash of the instructions, the model, the effort and the paragraph. Refused replies are kept too, so none is paid for twice; delete the file to try again.

**Marking.** Each polished paragraph has a comment in the LaTeX, and the colophon says how many there are and which model wrote them.
