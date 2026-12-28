//! What scripts come out like. With one number, counts kinds and origins
//! over that many seeds; with `--sheet SEED`, prints every script of a
//! family as an SVG specimen sheet, its strokes drawn with a round pen, and
//! those that run together in red.
//! `cargo run --release -p conlang-engine --example scripts -- 300`

use std::collections::BTreeMap;

use conlang_engine::record::LanguageNode;
use conlang_engine::writing::ink::Legible;
use conlang_engine::writing::{Change, Role, ScriptChange, ScriptOrigin, Writing};
use conlang_engine::{Catalogue, FamilyRecord, Seed, generate};

fn nodes<'a>(n: &'a LanguageNode, out: &mut Vec<&'a LanguageNode>) {
    out.push(n);
    n.children.iter().for_each(|c| nodes(c, out));
}

fn sheet(root: &LanguageNode, legible: &Legible) {
    let mut all = Vec::new();
    nodes(root, &mut all);
    let mut body = String::new();
    let mut y = 0;
    for n in all {
        let Some(w) = &n.language.writing else {
            continue;
        };
        let s = &w.script;
        y += 60;
        // Signs for words are larger.
        let row = if s.logograms { 18 } else { 24 };
        let title = format!(
            "{} {:?} words:{} {} cursive:{} headline:{} odd:{} pen:{} {:?}",
            n.id,
            s.kind,
            s.logograms,
            s.hand.name,
            s.hand.cursive,
            s.hand.headline,
            s.hand.odd,
            s.hand.thickness,
            w.origin
        );
        body += &format!(
            "<text x='10' y='{y}' font-size='16'>{}</text>",
            title.replace('<', "")
        );
        for (k, sign) in s.signs.iter().take(360).enumerate() {
            let (cx, cy) = (20 + (k % row) * (1480 / row), y + 70 + (k / row) * 80);
            let left = sign.glyph.bounds().map_or(0, |b| b.left);
            let pen = if sign.mark.is_some() {
                s.hand.mark_pen()
            } else {
                s.hand.thickness
            };
            let shown = s.hand.inked(&sign.glyph);
            let shown = sign
                .links
                .map_or(shown, |l| l.tied(&sign.glyph, i32::from(pen)));
            // A dot needs some length to be drawn.
            let d = shown.to_string().replace('M', " M");
            let d: String = d
                .split(" M")
                .filter(|p| !p.is_empty())
                .map(|p| {
                    if p.contains(['L', 'Q']) {
                        format!("M{p}")
                    } else {
                        format!("M{p}h1")
                    }
                })
                .collect();
            let clear = s.hand.reads(legible, sign);
            let colour = if clear { "black" } else { "red" };
            body += &format!(
                "<g transform='translate({cx},{cy}) scale(0.07,-0.07) translate({},0)'><path d='{d}' stroke='{colour}' stroke-width='{}'/></g><text x='{cx}' y='{}' font-size='10' fill='gray'>{}</text>",
                -left,
                pen,
                cy + 22,
                sign.transliteration
            );
        }
        y += 70 + s.signs.len().min(360).div_ceil(row) * 80;
    }
    println!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='1520' height='{}'><rect width='100%' height='100%' fill='white'/><style>path{{fill:none;stroke-linecap:round;stroke-linejoin:round}}</style>{body}</svg>",
        y + 40
    );
}

/// The kind of a script and how it is used.
fn usage(w: &Writing) -> Vec<String> {
    let s = &w.script;
    let mut out = vec![format!("{:?}", s.kind), format!("{:?}", s.direction)];
    out.push(format!("divided by {:?}", s.division));
    let mut note = |yes: bool, what: &str| out.extend(yes.then(|| what.to_owned()));
    note(s.sign(&Role::SentenceEnd).is_some(), "sentence end");
    note(s.sign(&Role::TextEnd).is_some(), "text end");
    note(s.determinatives.is_some(), "determinatives");
    note(
        s.signs.iter().any(|x| x.final_form.is_some()),
        "final forms",
    );
    note(s.signs.iter().any(|x| x.mark.is_some()), "marks");
    note(!s.digraphs.is_empty(), "digraphs");
    note(!s.ligatures.is_empty(), "ligatures");
    let turned = |c: &ScriptChange| matches!(c.change, Change::Turned { .. });
    note(w.changes.iter().any(turned), "turned round");
    out
}

/// The families of seeds `0..n`, generated on every core.
fn records(n: u64, cat: &Catalogue) -> Vec<FamilyRecord> {
    let threads = std::thread::available_parallelism().map_or(4, |t| t.get());
    std::thread::scope(|scope| {
        let part = |t| {
            let seeds = (0..n).skip(t).step_by(threads);
            seeds.map(|s| generate(Seed(s), cat)).collect::<Vec<_>>()
        };
        let handles: Vec<_> = (0..threads).map(|t| scope.spawn(move || part(t))).collect();
        let done = handles.into_iter().map(|h| h.join().expect("no panic"));
        done.flatten().collect()
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cat = Catalogue::load_default().expect("data loads");
    let number = |k: usize| args.get(k).and_then(|s| s.parse::<u64>().ok());
    if args.first().is_some_and(|a| a == "--sheet") {
        let family = generate(Seed(number(1).unwrap_or(42)), &cat);
        sheet(&family.root, &cat.writing.shapes.legible);
        return;
    }
    if args.first().is_some_and(|a| a == "--list") {
        for r in records(number(1).unwrap_or(20), &cat) {
            for n in r.root.nodes() {
                if let Some(w) = &n.language.writing {
                    let leaf = if n.children.is_empty() { "leaf" } else { "" };
                    println!("{} {} {leaf} {}", r.seed.0, n.id, usage(w).join(", "));
                }
            }
        }
        return;
    }
    let mut tally: BTreeMap<&str, BTreeMap<String, u32>> = BTreeMap::new();
    let mut add = |k, v: String| *tally.entry(k).or_default().entry(v).or_default() += 1;
    for r in records(number(0).unwrap_or(100), &cat) {
        let mut all = Vec::new();
        nodes(&r.root, &mut all);
        let mut makers = std::collections::BTreeSet::new();
        for n in &all {
            let leaf = n.children.is_empty();
            let Some(w) = &n.language.writing else {
                add("language", format!("unwritten, leaf {leaf}"));
                continue;
            };
            add("language", format!("written, leaf {leaf}"));
            makers.insert(w.maker.clone());
            let origin = match w.origin {
                ScriptOrigin::Invented { .. } => "invented",
                ScriptOrigin::Inherited { .. } => "inherited",
                ScriptOrigin::Borrowed { .. } => "borrowed",
            };
            add("origin", origin.to_owned());
            let kind = format!("{:?}, word signs {}", w.script.kind, w.script.logograms);
            add("kind", kind);
            for u in usage(w).split_off(1) {
                add("usage", u);
            }
            let old = w.words.values().filter(|x| x.once.is_some()).count();
            let share = old * 10 / w.words.len().max(1) * 10;
            add("words spelled by an older form, %", format!("{share:02}"));
            add("changes", format!("{:03}", w.changes.len() / 10 * 10));
            add("signs", format!("{:03}", w.script.signs.len() / 20 * 20));
        }
        add("scripts made in a family", makers.len().to_string());
    }
    for (k, m) in tally {
        let total: u32 = m.values().sum();
        println!("{k}");
        for (v, n) in m {
            println!("  {v:32} {n:5} {:3}%", n * 100 / total);
        }
    }
}
