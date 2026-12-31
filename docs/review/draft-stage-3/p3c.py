def edit(path,subs):
    s=open(path,encoding='utf8',newline='').read()
    for t in subs:
        x,y=t[:2]; n=t[2] if len(t)>2 else 1
        assert s.count(x)==n,(path,s.count(x),x[:100]); s=s.replace(x,y)
    open(path,'w',encoding='utf8',newline='').write(s)
edit('publisher/src/history_view.rs',[
("""    /// became of them.
    pub split: Option<SplitView>,
""","""    /// became of them.
    pub splits: Vec<SplitView>,
"""),
("/// One of the parent's allophonic rules, and what became of its sounds.\n","/// One of the parent's allophonic rules, and what became of its sounds, or\n/// of some of them.\n"),
("                split: c.split.as_ref().map(|s| split_view(s, history)),\n","                splits: c.splits.iter().map(|s| split_view(s, history)).collect(),\n"),
("""partition(|(_, c)| {
        c.split
            .as_ref()
            .is_some_and(|s| s.outcome == SplitOutcome::Allophonic)
    });
""","""partition(|(_, c)| c.is_allophonic());
"""),
("""            .map(|i| InheritedView {
                name: i.name.clone(),
                split: split_view(&i.split, history),
            })
""","""            .flat_map(|i| i.splits.iter().map(|s| (&i.name, s)))
            .map(|(name, s)| InheritedView {
                name: name.clone(),
                split: split_view(s, history),
            })
"""),
])
edit('publisher/templates/history.tex',[
("""((* if law.split *))((( fate(law.split, lname) )))
((* endif *))
""","""((* for s in law.splits *))((( fate(s, lname) )))
((* endfor *))
"""),
])
edit('viewer/index.html',[
("const SUPPORTED_SCHEMA = 33;","const SUPPORTED_SCHEMA = 34;"),
("""      c.split ? `${c.split.sounds.map((p) => `${p.from} > ${p.to}`).join(", ")}: ${c.split.outcome.status}${c.split.outcome.after ? ` after law ${c.split.outcome.after}` : ""}${(c.split.lost || []).map((x) => `; ${x.sound} later lost${x.after ? ` (law ${x.after})` : ""}`).join("")}` : "",
""","""      (c.splits || []).map((s) => `${s.sounds.map((p) => `${p.from} > ${p.to}`).join(", ")}: ${s.outcome.status}${s.outcome.after ? ` after law ${s.outcome.after}` : ""}${(s.lost || []).map((x) => `; ${x.sound} later lost${x.after ? ` (law ${x.after})` : ""}`).join("")}`).join(". "),
"""),
])
edit('engine/src/lib.rs',[("RECORD_SCHEMA_VERSION: u32 = 33","RECORD_SCHEMA_VERSION: u32 = 34")])
edit('docs/HISTORY.md',[("""a genitive of the language's `own` |
""","""a genitive of the language's `own` |
| 34 | `splits` of a law or an inherited rule by what became of the sounds, in place of one `split` |
""")])
edit('engine/tests/families/invariants.rs',[
("""    use conlang_engine::history::SplitOutcome;
    use conlang_engine::phonology::allophony::surface;
""","""    use conlang_engine::phonology::allophony::surface;
"""),
("""                history
                    .inherited
                    .iter()
                    .any(|i| i.rule == r.rule && i.split.outcome == SplitOutcome::Allophonic)
                    || changes.iter().any(|c| {
                        c.rules.contains(&r.rule)
                            && c.split
                                .as_ref()
                                .is_some_and(|s| s.outcome == SplitOutcome::Allophonic)
                    })
            });
""","""                let mut whole = history.inherited.iter().filter(|i| i.is_allophonic());
                let mut laws = changes.iter().filter(|c| c.is_allophonic());
                whole.any(|i| i.rule == r.rule)
                    || laws.any(|c| c.rules.contains(&r.rule))
                    || splits_of(history).any(|s| s.is_allophonic() && s.rules.contains(&r.rule))
            });
"""),
("""/// The allophonic rules that the log accounts for turn each daughter form
""","""/// What became of the new sounds of the laws and of the parent's rules.
fn splits_of(history: &History) -> impl Iterator<Item = &Split> {
    let own = history.sound_changes.iter().flat_map(|c| &c.splits);
    own.chain(history.inherited.iter().flat_map(|i| &i.splits))
}

/// The allophonic rules that the log accounts for turn each daughter form
"""),
("""                let splits = history
                    .sound_changes
                    .iter()
                    .filter_map(|c| c.split.as_ref())
                    .chain(history.inherited.iter().map(|i| &i.split));
                for s in splits {
""","""                for s in splits_of(history) {
"""),
])
edit('docs/parts/sound-change.md',[
("""This is secondary split (Hock 1991, ch. 4; Campbell 2013, ch. 2). The log says which law did it.
""","""This is secondary split (Hock 1991, ch. 4; Campbell 2013, ch. 2). The log says which law did it.
- Each source is judged by itself: when [d͡z] of /d/ has lost its condition, [t͡s] of /t/ may be as predictable as ever. The daughter then keeps the law as a rule for /t/ alone.
- The words at the end of the branch decide. A sound that one law made unpredictable is an allophone again if another brings the order back.
"""),
])
