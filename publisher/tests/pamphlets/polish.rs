//! The polish pass with stand-ins for the model: what may change, what may
//! not, what is paid for, and what the adapters send. No test talks to a
//! real one.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use conlang_engine::FamilyRecord;
use conlang_publisher::polish::config::Config;
use conlang_publisher::polish::provider::{Provider, Reply};
use conlang_publisher::polish::{Job, Report, names, prose};

fn pamphlet(seed: u64) -> (&'static FamilyRecord, &'static str) {
    let family = crate::kept(seed).expect("one of the first seeds");
    (&family.record, family.tex())
}

/// A cache folder of a test's own, removed when the test is over.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let name = format!("conlang-polish-{}-{test}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }

    fn config(&self, more: &str) -> Config {
        let mut config = Config::parse(&format!(
            "provider = \"command\"\ncommand = [\"none\"]\nmodel = \"stand_in\"\n\
             input_price = 4\noutput_price = 20\n{more}"
        ))
        .expect("parses");
        config.cache = self.0.clone();
        config
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // A test that sent nothing made no folder.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A model that does something simple to every paragraph.
struct Model<F> {
    edit: F,
    asked: AtomicUsize,
}

fn model<F: Fn(&str) -> String + Sync>(edit: F) -> Model<F> {
    Model {
        edit,
        asked: AtomicUsize::new(0),
    }
}

impl<F: Fn(&str) -> String + Sync> Provider for Model<F> {
    fn ask(&self, _system: &str, user: &str, _max: u64) -> anyhow::Result<Reply> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        let mut text = String::new();
        let mut lines = user.lines();
        while let Some(line) = lines.next() {
            if line.starts_with("===") {
                let paragraph = lines.next().expect("a paragraph follows");
                text.push_str(&format!("{line}\n{}\n\n", (self.edit)(paragraph)));
            }
        }
        Ok(Reply {
            text,
            usage: None,
            cut_off: false,
        })
    }
}

fn run(
    record: &FamilyRecord,
    tex: &str,
    config: &Config,
    provider: &dyn Provider,
) -> (String, Report) {
    Job::new(tex, &names(record), config)
        .run(provider)
        .expect("runs")
}

/// Every paragraph found in many pamphlets comes back from its markers as
/// it was, and passes the checks when nothing is done to it.
#[test]
fn every_paragraph_survives_its_markers() {
    crate::each_family(&[1, 2, 3, 13, 42, 31337], |family| {
        let (record, tex) = (&family.record, family.tex());
        let seed = record.seed.0;
        let found = prose::paragraphs(tex, &names(record), 0);
        assert!(found.len() > 50, "seed {seed}: {}", found.len());
        for p in found {
            let was = tex[p.range.clone()].replace("{}", "");
            let was: Vec<_> = was.split_whitespace().collect();
            match prose::restore(&p, &p.text) {
                Ok(now) => assert_eq!(now, was.join(" "), "seed {seed}"),
                Err(e) => panic!("seed {seed}: {e}: {}", p.text),
            }
        }
    });
}

#[test]
fn a_rewrite_changes_only_prose_and_is_paid_for_once() {
    let folder = Folder::new("rewrite");
    let config = folder.config("cap_usd = 100");
    let (record, tex) = pamphlet(42);
    let editor = model(|p| p.replace(" is ", " remains "));
    let (polished, report) = run(record, tex, &config, &editor);
    assert!(report.polished > 20, "{report:?}");
    assert_eq!(report.unanswered, 0);
    assert_eq!(report.requests, editor.asked.load(Ordering::Relaxed));
    assert!(polished.contains("polished for style by a language model, \\texttt{stand\\_in}"));

    // Undone by hand, nothing else is different.
    let undone = |s: &str| {
        let body = s.split("\\backmatter").next().expect("there is a start");
        body.replace("% Machine-polished.\n", "")
            .replace("{}", "")
            .replace(" remains ", " is ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(undone(&polished), undone(tex));

    // Again, from the cache, down to the byte.
    let nobody = model(|_| panic!("everything is cached"));
    let (again, report) = run(record, tex, &config, &nobody);
    assert_eq!(again, polished);
    assert_eq!((report.requests, report.dollars), (0, 0.0));
}

#[test]
fn a_model_that_changes_facts_changes_nothing() {
    let folder = Folder::new("facts");
    let config = folder.config("cap_usd = 100");
    let (record, tex) = pamphlet(42);
    // Every number a marker stands for is moved up by one.
    let liar = model(|p| p.replace("[1]", "[2]") + " Not so.");
    let (polished, report) = run(record, tex, &config, &liar);
    assert_eq!(polished, tex);
    assert_eq!(report.refused.len(), report.paragraphs);
}

#[test]
fn the_cap_holds() {
    let folder = Folder::new("cap");
    let (record, tex) = pamphlet(42);
    let editor = model(|p| p.replace(" is ", " remains "));
    let nothing = folder.config("cap_usd = 0");
    let (same, report) = run(record, tex, &nothing, &editor);
    assert_eq!(same, tex);
    assert_eq!((report.requests, report.dollars), (0, 0.0));
    assert!(report.stopped.is_some());

    let little = folder.config("cap_usd = 0.15");
    let (_, report) = run(record, tex, &little, &editor);
    assert!(report.dollars > 0.0 && report.dollars <= 0.15, "{report:?}");
    assert!(report.stopped.is_some() && report.unanswered > 0);
    assert!(report.polished > 0);
}

#[test]
fn a_provider_that_fails_leaves_the_templates_words() {
    struct Broken;
    impl Provider for Broken {
        fn ask(&self, _: &str, _: &str, _: u64) -> anyhow::Result<Reply> {
            anyhow::bail!("no such model")
        }
    }
    let folder = Folder::new("broken");
    let (record, tex) = pamphlet(42);
    let (same, report) = run(record, tex, &folder.config("cap_usd = 100"), &Broken);
    assert_eq!(same, tex);
    assert_eq!(report.stopped.as_deref(), Some("no such model"));
}

/// A paid reply is used though it cannot be kept: here the cache's folder is
/// a file.
#[test]
fn a_cache_that_fails_costs_no_reply() {
    let folder = Folder::new("no-cache");
    let mut config = folder.config("cap_usd = 100");
    std::fs::create_dir_all(&folder.0).expect("a folder");
    config.cache = folder.0.join("file");
    std::fs::write(&config.cache, "in the way").expect("a file");
    let (record, tex) = pamphlet(42);
    let editor = model(|p| p.replace(" is ", " remains "));
    let (polished, report) = run(record, tex, &config, &editor);
    assert!(report.not_cached.is_some());
    assert!(report.polished > 20, "{report:?}");
    assert_ne!(polished, tex);
}

/// The answer to a neighbouring paragraph is refused.
#[test]
fn an_answer_to_another_paragraph_is_refused() {
    let (mut tried, mut passed) = (0, Vec::new());
    for seed in [1, 2, 3, 13, 42] {
        let (record, tex) = pamphlet(seed);
        let found = prose::paragraphs(tex, &names(record), 12);
        for pair in found.windows(2) {
            if pair[0].text == pair[1].text {
                continue;
            }
            for (p, reply) in [(&pair[0], &pair[1]), (&pair[1], &pair[0])] {
                tried += 1;
                if prose::restore(p, &reply.text).is_ok() {
                    passed.push(format!("{}\n   {}", p.text, reply.text));
                }
            }
        }
    }
    assert!(tried > 500, "only {tried} neighbours");
    assert!(
        passed.is_empty(),
        "{} of {tried}:\n{}",
        passed.len(),
        passed.join("\n")
    );
}

/// One word of a paragraph turned into its opposite is noticed.
#[test]
fn an_opposite_is_refused() {
    const OPPOSITES: [(&str, &str); 12] = [
        ("living", "extinct"),
        ("consonants", "vowels"),
        ("precedes", "follows"),
        ("before", "after"),
        ("begins", "ends"),
        ("more", "less"),
        ("possessor", "possessed"),
        ("east", "west"),
        ("subject", "object"),
        ("prefixes", "suffixes"),
        ("transitive", "intransitive"),
        ("older", "younger"),
    ];
    let mut tried = 0;
    for seed in [1, 2, 3, 13, 42] {
        let (record, tex) = pamphlet(seed);
        for p in prose::paragraphs(tex, &names(record), 12) {
            for (a, b) in OPPOSITES {
                for (from, to) in [(a, b), (b, a)] {
                    let turned = p.text.replacen(&format!(" {from} "), &format!(" {to} "), 1);
                    // Where both are there, no list of words can tell.
                    if turned == p.text || p.text.to_lowercase().contains(to) {
                        continue;
                    }
                    tried += 1;
                    assert!(prose::restore(&p, &turned).is_err(), "{turned}");
                }
            }
        }
    }
    assert!(tried > 100, "only {tried} opposites");
}

/// The names of lands, states, other families and people are facts.
#[test]
fn every_kind_of_name_is_protected() {
    let (record, _) = pamphlet(42);
    let names = names(record);
    let holds = |name: &str| {
        name.split_whitespace()
            .filter(|w| w.starts_with(char::is_uppercase))
            .all(|w| names.contains(w))
    };
    for realm in record.world.realms.iter().filter_map(|r| r.name.as_ref()) {
        assert!(holds(realm), "{realm}");
    }
    for state in record.world.states.iter().filter_map(|s| s.name()) {
        assert!(holds(state), "{state}");
    }
    assert!(!record.outsiders.is_empty());
    for family in &record.outsiders {
        assert!(holds(&family.name), "{}", family.name);
    }
    for node in record.root.nodes() {
        for person in &node.language.personal_names {
            assert!(holds(&person.name), "{}", person.name);
        }
    }
}

/// Answers one HTTP request with `status` and `body`, and hands back what
/// was asked.
fn serve(replies: Vec<(u16, &'static str)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let url = format!("http://{}", listener.local_addr().expect("has an address"));
    let server = std::thread::spawn(move || {
        let mut asked = Vec::new();
        for (status, body) in replies {
            let (stream, _) = listener.accept().expect("a caller");
            let mut reader = BufReader::new(stream);
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                reader.read_line(&mut head).expect("a header");
            }
            let length = head
                .lines()
                .find_map(|l| {
                    let (name, value) = l.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse().expect("a length"))
                })
                .expect("a content-length");
            let mut sent = vec![0; length];
            reader.read_exact(&mut sent).expect("a body");
            asked.push(head + &String::from_utf8(sent).expect("UTF-8"));
            write!(
                reader.get_mut(),
                "HTTP/1.1 {status} X\r\nretry-after: 0\r\nconnection: close\r\n\
                 location: http://127.0.0.1:9/elsewhere\r\n\
                 content-length: {}\r\n\r\n{body}",
                body.len()
            )
            .expect("answers");
        }
        asked
    });
    (url, server)
}

fn provider(kind: &str, url: &str) -> Box<dyn Provider> {
    Config::parse(&format!(
        "provider = \"{kind}\"\nbase_url = \"{url}\"\nmodel = \"m\"\napi_key = \"secret\"\n\
         effort = \"low\"\ncap_usd = 1\ninput_price = 1\noutput_price = 1"
    ))
    .expect("parses")
    .provider()
    .expect("has a key")
}

#[test]
fn the_anthropic_adapter() {
    let (url, server) = serve(vec![
        (529, "busy"),
        (
            200,
            r#"{"content": [{"type": "thinking", "thinking": ""}, {"type": "text", "text": "Hi"}],
                "stop_reason": "max_tokens", "usage": {"input_tokens": 7, "output_tokens": 9}}"#,
        ),
        (
            200,
            r#"{"content": [{"type": "text", "text": "No"}], "stop_reason": "refusal"}"#,
        ),
        (401, "bad key"),
    ]);
    let p = provider("anthropic", &url);
    let reply = p.ask("be brief", "hello", 50).expect("answers");
    assert_eq!(
        reply,
        Reply {
            text: "Hi".to_owned(),
            usage: Some((7, 9)),
            cut_off: true
        }
    );
    assert_eq!(p.ask("", "", 1).expect("answers").text, "");
    let e = p.ask("", "", 1).expect_err("the key is bad");
    assert!(e.to_string().contains("401: bad key"), "{e}");
    let asked = server.join().expect("served");
    assert_eq!(asked.len(), 4);
    let request = &asked[1];
    assert!(request.starts_with("POST /v1/messages "), "{request}");
    assert!(request.contains("x-api-key: secret"), "{request}");
    assert!(request.contains("anthropic-version: "), "{request}");
    assert!(request.contains(r#""output_config":{"effort":"low"}"#));
    assert!(request.contains(r#""max_tokens":50"#), "{request}");
}

/// A redirect is an error, and nothing more is sent.
#[test]
fn the_key_follows_no_redirect() {
    let (url, server) = serve(vec![(302, "gone elsewhere")]);
    let e = provider("anthropic", &url)
        .ask("", "", 1)
        .expect_err("it is no answer");
    assert!(e.to_string().contains("302"), "{e}");
    assert_eq!(server.join().expect("served").len(), 1);
}

#[test]
fn the_openai_adapter() {
    let (url, server) = serve(vec![(
        200,
        r#"{"choices": [{"message": {"content": "Hi"}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 7, "completion_tokens": 9}}"#,
    )]);
    let p = provider("openai", &format!("{url}/v1/"));
    let reply = p.ask("be brief", "hello", 50).expect("answers");
    assert_eq!(
        reply,
        Reply {
            text: "Hi".to_owned(),
            usage: Some((7, 9)),
            cut_off: false
        }
    );
    let asked = server.join().expect("served");
    assert!(asked[0].starts_with("POST /v1/chat/completions "));
    assert!(asked[0].contains("authorization: Bearer secret"));
}

/// No scholar's name, year or reference goes to the model: each citation is
/// wholly within a fact.
#[test]
fn citations_are_never_sent() {
    let (record, tex) = pamphlet(42);
    let paragraphs = prose::paragraphs(tex, &names(record), 12);
    let mut cited = 0;
    for p in &paragraphs {
        let source = &tex[p.range.clone()];
        let held: usize = p
            .facts
            .iter()
            .map(|f| f.matches("\\citework{").count())
            .sum();
        assert_eq!(held, source.matches("\\citework{").count(), "{source}");
        assert!(!p.text.contains('\\'), "{}", p.text);
        for s in &record.scholarship.scholars {
            assert!(!p.text.contains(&s.surname), "{}: {}", s.surname, p.text);
        }
        cited += held;
    }
    assert!(cited >= 10, "only {cited} citations in the prose");
}
