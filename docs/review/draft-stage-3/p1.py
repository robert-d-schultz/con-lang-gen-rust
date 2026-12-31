import re,io,sys
def sub(path, pairs):
    s=open(path,encoding='utf8',newline='').read()
    crlf='\r\n' in s
    s=s.replace('\r\n','\n')
    for a,b in pairs:
        assert s.count(a)==1,(path,s.count(a),a[:80])
        s=s.replace(a,b)
    if crlf: s=s.replace('\n','\r\n')
    open(path,'w',encoding='utf8',newline='').write(s)
sub('engine/src/phonology/rule.rs',[
("""    #[must_use]
    fn swapped(first: Self, second: Self) -> [Self; 2] {
        [second, first]
    }
}

impl Carrier for Segment {""","""    #[must_use]
    fn swapped(first: Self, second: Self) -> [Self; 2] {
        [second, first]
    }
    /// Hands on what the string cannot be without, such as the word's stress,
    /// when `lost` has been deleted from it: `rest` is what is left, and `at`
    /// the place in it where `lost` stood.
    fn bequeathed(_lost: Self, _rest: &mut [Self], _at: usize) {}
}

impl Carrier for Segment {"""),
("""        let mut out = units.to_vec();
        out.remove(first);
        syllables""","""        let mut out = units.to_vec();
        let lost = out.remove(first);
        T::bequeathed(lost, &mut out, first);
        syllables"""),
("""                out.remove(i);
                syllables""","""                let lost = out.remove(i);
                T::bequeathed(lost, &mut out, i);
                syllables"""),
])
sub('engine/src/history/form.rs',[
("""    /// The nucleus of a stressed syllable. Stress stays on its vowel through
    /// every change; it never moves by sound change alone.
""","""    /// The nucleus of a stressed syllable. Stress stays on its vowel through
    /// every change, and goes to the nearest vowel left if that one is lost.
"""),
("""        [Self { morph: a, ..second }, Self { morph: b, ..first }]
    }
}
""","""        [Self { morph: a, ..second }, Self { morph: b, ..first }]
    }

    /// The main stress goes to the nearest vowel left, and of two that are as
    /// near to the one that follows.
    fn bequeathed(lost: Self, rest: &mut [Self], at: usize) {
        if !lost.stressed {
            return;
        }
        // Counted in half steps, so that what stood after the loss is nearer.
        let distance = |i: usize| if i < at { 2 * (at - i) } else { 2 * (i - at) + 1 };
        let vowels = rest.iter_mut().enumerate().filter(|(_, u)| u.seg.is_vowel());
        if let Some((_, heir)) = vowels.min_by_key(|(i, _)| distance(*i)) {
            heir.stressed = true;
        }
    }
}
"""),
])
