# The polish pass

`publisher/src/polish/`. With `--polish polish.toml` a language model rewrites the templates' prose for flow. It is off by default, costs money, and makes the book's wording no longer follow from the seed. `polish.example.toml` explains the settings.

**Prose is found in the finished LaTeX** (`prose.rs`), so templates need no markup for it: lines in the main matter outside every environment that begin with a letter and have only inline commands. Paragraphs with fewer than 12 words of their own are left alone. Captions, tables, examples, translations and the colophon are never sent.

**Facts are frozen.** Commands, glosses, numbers, names (of languages, lands, states, other families, people and scholars), citations and everything outside ASCII become numbered markers: "[1] split into [2] and [3]." A list says what each stands for, but the model never writes a fact out and so can't misspell one.

**Neighbours go together.** A request has up to ten paragraphs, in the order of the book, and asks that no two of them open alike.

**Rewrites are checked.** The markers must all be there, once each and in order. No number or name may be new. Negatives and the words that a claim turns on ("usually", "before", "voiced", "living", "follows") must be the same as in the source. The length must be similar, and half of the words that carry the matter must be kept, so that the answer to another paragraph is noticed. Anything else keeps the template's paragraph. The check is strict because a good rewrite refused costs little. It is no proof, which is one more reason why the pass is off by default.

**Providers** (`provider.rs`): Anthropic's API, OpenAI's and whatever offers the same, and any program that reads a prompt and writes a reply. One that fails stops the polishing, never the book. No redirect is followed, since the key would go along. A mistake in the settings is told by its line and never by its text, which may hold the key.

**Cost.** `--estimate` shows the price and sends nothing. A request is sent only if the most it could cost still fits under the cap. The prices come from the settings, so the cap is as right as they are. With a program for a provider it is approximate: the program is told the most tokens it may answer with (`POLISH_MAX_TOKENS` in its environment), but nothing makes it keep to that, and the cost is guessed from the text.

**The cache** has a file per paragraph, named by a hash of the instructions, the model, the effort and the paragraph. Refused replies are kept too, so none is paid for twice; delete the file to try again. If the disk fails, the replies still go into the book, and the run says that they were not kept.

**Marking.** Each polished paragraph has a comment in the LaTeX, and the colophon says how many there are and which model wrote them.
