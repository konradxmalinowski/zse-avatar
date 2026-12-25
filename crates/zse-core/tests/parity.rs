//! The filters were first written in Python and proven at the school's booth. 1190 texts (test cases, visitors'
//! questions, answers, website passages) with the verdicts of that version guard the port.

use serde::Deserialize;
use zse_core::{grounding, kb, polish, safety};

#[derive(Deserialize)]
struct Case {
    s: String,
    cat: Option<String>,
    person: bool,
    mail: String,
    polish: String,
    nums: Vec<String>,
    src: String,
    bad: Vec<String>,
    follow: bool,
    people: usize,
    chunk: Vec<String>,
}

#[test]
fn filters_agree_with_the_original() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("data/parity.json")).unwrap();
    let r = polish::Rules::default();
    let mut diff = vec![];
    for c in &cases {
        let mut check = |what: &str, got: String, want: String| {
            if got != want {
                diff.push(format!("{what}: {:?}\n   got  {got:?}\n   want {want:?}", zse_core::text::head(&c.s, 140)));
            }
        };
        check("category", format!("{:?}", safety::classify(&c.s).map(|x| x.0)), format!("{:?}", c.cat.as_deref()));
        check("person", safety::names_private_person(&c.s, &r.allowed_people).to_string(), c.person.to_string());
        check("mail", safety::mask_emails(&c.s, &r.official_emails), c.mail.clone());
        check("polish", polish::polish(&c.s, &r), c.polish.clone());
        let mut nums: Vec<String> = grounding::number_words(&c.s).into_iter().collect();
        nums.sort();
        check("numbers", nums.join(" "), c.nums.join(" "));
        let mut bad = grounding::ungrounded_numbers(&c.s, &c.src);
        bad.sort();
        bad.dedup();
        check("ungrounded", bad.join(" "), c.bad.join(" "));
        check("follow-up", kb::_is_followup(&c.s).to_string(), c.follow.to_string());
        check("people", safety::named_people(&c.s).len().to_string(), c.people.to_string());
        check("chunks", kb::chunk(&[c.s.as_str(); 3].concat(), 300, 60).join("¦"), c.chunk.join("¦"));
    }
    assert!(diff.is_empty(), "{} differences\n{}", diff.len(), diff.iter().take(25).cloned().collect::<Vec<_>>().join("\n"));
}
