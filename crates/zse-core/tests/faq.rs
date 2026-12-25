//! Does the avatar pick the right ready answer? 50 questions of the school's own test set and 56 other wordings,
//! some as a speech recogniser hears them, some without any ready answer.

use serde::Deserialize;
use std::path::Path;
use zse_core::kb::Knowledge;

#[derive(Deserialize)]
struct Q {
    q: String,
    faq: Option<String>,
}

fn kb() -> Knowledge {
    Knowledge::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/knowledge"), Path::new("/nonexistent")).unwrap()
}

#[test]
fn right_ready_answer() {
    let k = kb();
    for (set, min_hit) in [(include_str!("data/questions.json"), 0.75), (include_str!("data/questions_more.json"), 0.70)] {
        let set: Vec<Q> = serde_json::from_str(set).unwrap();
        let (mut hit, mut want, mut wrong) = (0, 0, 0);
        for q in &set {
            let (e, s, r) = k.best_faq(&q.q).map(|m| (m.entry.key.clone(), m.score, m.ready())).unwrap_or_default();
            let got = r.then_some(e.clone());
            want += q.faq.is_some() as u32;
            let ok = got == q.faq;
            hit += (ok && q.faq.is_some()) as u32;
            wrong += (got.is_some() && !ok) as u32;
            if !ok {
                println!(
                    "{:<62} chce {:<18} ma {e} {s:.2}{}",
                    q.q,
                    q.faq.clone().unwrap_or("-".into()),
                    if got.is_some() { "  <-- ZLE" } else { "" }
                );
            }
        }
        println!("trafione {hit}/{want}, bledne {wrong}\n");
        assert!(hit as f32 >= min_hit * want as f32, "only {hit} of {want}");
        // A wrong ready answer is worse than none: the model still gets the right passage when nothing matches.
        assert!(wrong == 0, "{wrong} wrong answers");
    }
}

#[test]
fn the_model_sees_the_right_passage_when_there_is_no_ready_answer() {
    let k = kb();
    for set in [include_str!("data/questions.json"), include_str!("data/questions_more.json")] {
        let set: Vec<Q> = serde_json::from_str(set).unwrap();
        let (mut n, mut ok) = (0, 0);
        for q in set.iter().filter(|q| q.faq.is_some()) {
            if k.best_faq(&q.q).is_some_and(|m| m.ready()) {
                continue;
            }
            n += 1;
            let a = &k.faq.iter().find(|e| Some(&e.key) == q.faq.as_ref()).unwrap().answer;
            let c = k.context(&q.q, None, 5000);
            let found = c.text.contains(a.as_str());
            ok += found as u32;
            println!("{} {}", if found { "ok  " } else { "BRAK" }, q.q);
        }
        println!("{ok}/{n}");
        assert!(ok * 10 >= n * 7, "{ok} of {n}");
    }
}
