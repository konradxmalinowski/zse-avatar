//! The school's knowledge: verified answers (FAQ), the prepared copy of the school website and the user's own files.
//!
//! The base ships with the application and is replaced by updates. Whatever the user adds lives in the data folder:
//! `faq.md` (entries with the same key override the shipped ones) and `docs/` (PDF, DOCX, ODT, TXT, MD).

use crate::{
    regex,
    search::{covered, similarity, stems, Idf, Passages},
    text::{fold, has, sub},
};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
};

/// A question gets the ready FAQ answer when it is this similar to one entry and clearly less similar to every other.
/// Measured on 334 questions (tests/faq.rs): no wrong ready answers; what misses goes to the model with the right passage.
pub const FAQ_MIN: f32 = 0.57;
pub const FAQ_MARGIN: f32 = 0.15;
/// A question that mostly speaks of something else gets no ready answer, however short the matching wording is.
pub const FAQ_COVERED: f32 = 0.45;
/// Lowest relevance of a passage that is shown to the model.
pub const PASSAGE_MIN: f32 = 0.42;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FaqEntry {
    pub key: String,
    pub questions: Vec<String>,
    pub answer: String,
    /// Written or changed by the user.
    #[serde(default)]
    pub own: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chunk {
    pub text: String,
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(skip)]
    archive: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DocInfo {
    pub name: String,
    pub bytes: u64,
    pub chunks: usize,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct KbStatus {
    pub faq: usize,
    pub faq_own: usize,
    pub chunks: usize,
    pub docs: Vec<DocInfo>,
    pub built_ms: u64,
}

pub fn parse_faq(text: &str) -> Vec<FaqEntry> {
    let t = time::OffsetDateTime::now_utc();
    parse_faq_on(text, &format!("{:04}-{:02}-{:02}", t.year(), t.month() as u8, t.day()))
}

/// A line "! od 2027-02-01 text" replaces the answer from that day on, so that last year's dates are never spoken.
fn parse_faq_on(text: &str, today: &str) -> Vec<FaqEntry> {
    let mut out = vec![];
    for block in format!("\n{text}").split("\n## ").skip(1) {
        let mut lines = block.lines();
        let key = lines.next().unwrap_or("").trim().to_string();
        let (mut questions, mut answer, mut later) = (vec![], vec![], None::<(&str, &str)>);
        for l in lines.map(str::trim) {
            if let Some(q) = l.strip_prefix("? ") {
                questions.push(q.trim().to_string());
            } else if let Some((day, text)) = l.strip_prefix("! od ").and_then(|x| x.trim().split_once(' ')) {
                if day <= today && later.is_none_or(|(d, _)| d < day) {
                    later = Some((day, text.trim()));
                }
            } else if !l.is_empty() && !l.starts_with('#') {
                answer.push(l);
            }
        }
        if let Some((_, text)) = later {
            answer = vec![text];
        }
        if !key.is_empty() && !questions.is_empty() && !answer.is_empty() {
            out.push(FaqEntry { key, questions, answer: answer.join(" "), own: false });
        }
    }
    out
}

pub fn write_faq(entries: &[FaqEntry]) -> String {
    let mut s = String::from("# Własne odpowiedzi awatara. Wpis o tym samym kluczu zastępuje odpowiedź dołączoną do programu.\n");
    for e in entries {
        s += &format!("\n## {}\n", e.key);
        for q in &e.questions {
            s += &format!("? {}\n", q.replace('\n', " "));
        }
        s += &format!("{}\n", e.answer.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    s
}

/// Cut a document into passages of up to `size` characters that overlap a little.
pub fn chunk(text: &str, size: usize, overlap: usize) -> Vec<String> {
    let t = sub(regex!(r"[ \t]+"), text, " ");
    let t = sub(regex!(r"\n{3,}"), &t, "\n\n");
    let mut paras: Vec<Vec<char>> = vec![];
    let mut at = 0;
    let t = t.trim();
    let mut push = |s: &str| {
        let s = s.trim();
        if !s.is_empty() {
            paras.push(s.chars().collect());
        }
    };
    for m in regex!(r"\n\s*\n|\n(?=[-•*\d]+[.)]?\s)").find_iter(t).filter_map(|m| m.ok()) {
        push(&t[at..m.start()]);
        at = m.end();
    }
    push(&t[at..]);
    let trim = |c: &[char]| c.iter().collect::<String>().trim().to_string();
    let (mut out, mut cur): (Vec<String>, String) = (vec![], String::new());
    for mut p in paras {
        if cur.chars().count() + p.len() < size {
            cur = trim(&format!("{cur}\n{}", p.iter().collect::<String>()).chars().collect::<Vec<_>>());
            continue;
        }
        if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        while p.len() > size {
            // last ". " that fits
            let cut = (0..size - 1).rev().find(|i| p[*i] == '.' && p[*i + 1] == ' ').filter(|i| *i > size / 2).map_or(size, |i| i + 1);
            out.push(trim(&p[..cut]));
            p = p[cut.saturating_sub(overlap)..].to_vec();
        }
        let tail: String = p.iter().collect();
        cur = match out.last() {
            Some(l) if overlap > 0 => {
                let n = l.chars().count();
                format!("{}\n{tail}", l.chars().skip(n.saturating_sub(overlap)).collect::<String>())
            }
            _ => tail,
        };
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out.retain(|c| c.chars().count() > 60);
    out
}

fn xml_text(bytes: &[u8], paragraph: &[&str], cell: &[&str]) -> Result<String> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_reader(bytes);
    let (mut out, mut buf) = (String::new(), vec![]);
    loop {
        match r.read_event_into(&mut buf)? {
            Event::Text(t) => out.push_str(&t),
            Event::CData(t) => out.push_str(&t),
            // "&amp;" and "&#322;" arrive separately from the text around them.
            Event::GeneralRef(r) => match r.resolve_char_ref()? {
                Some(c) => out.push(c),
                None => out.push_str(quick_xml::escape::resolve_predefined_entity(&r).unwrap_or(" ")),
            },
            Event::End(e) if paragraph.contains(&e.name().as_ref()) => out.push('\n'),
            Event::End(e) if cell.contains(&e.name().as_ref()) => out.push_str(" | "),
            Event::Eof => return Ok(out),
            _ => {}
        }
        buf.clear();
    }
}

/// Plain text of a document.
pub fn read_document(p: &Path) -> Result<String> {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if fs::metadata(p)?.len() > 60 << 20 {
        bail!("plik jest większy niż 60 MB");
    }
    let member = |name: &str| -> Result<Vec<u8>> {
        let mut z = zip::ZipArchive::new(fs::File::open(p)?).context("to nie jest poprawny plik dokumentu")?;
        let mut v = vec![];
        z.by_name(name)?.take(80 << 20).read_to_end(&mut v)?;
        Ok(v)
    };
    let text = match ext.as_str() {
        "txt" | "md" => String::from_utf8_lossy(&fs::read(p)?).into_owned(),
        "docx" => xml_text(&member("word/document.xml")?, &["w:p"], &["w:tc"])?,
        "odt" => xml_text(&member("content.xml")?, &["text:p", "text:h"], &["table:table-cell"])?,
        // The PDF library panics on some damaged files; that must not take the application down.
        "pdf" => std::panic::catch_unwind(|| pdf_extract::extract_text(p)).map_err(|_| anyhow::anyhow!("nie udało się odczytać PDF"))??,
        _ => bail!("nieobsługiwany format .{ext} (obsługiwane: PDF, DOCX, ODT, TXT, MD)"),
    };
    if text.trim().chars().count() < 60 {
        bail!("dokument nie zawiera tekstu (może to skan)");
    }
    Ok(text)
}

/// Lists of people never enter the knowledge base.
fn personal(c: &str) -> bool {
    let list = regex!(r"\b\d{1,3}[.)]?\s*\|?\s*[A-ZĄĆĘŁŃÓŚŹŻ][a-ząćęłńóśźż]+(?:-[A-ZĄĆĘŁŃÓŚŹŻ][a-ząćęłńóśźż]+)?\s+[A-ZĄĆĘŁŃÓŚŹŻ][a-ząćęłńóśźż]+");
    list.find_iter(c).filter(|m| m.is_ok()).count() >= 6 || crate::safety::named_people(c).len() >= 5
}

/// The FAQ entry closest to a question.
pub struct FaqMatch<'a> {
    pub entry: &'a FaqEntry,
    pub score: f32,
    /// Distance to the second best entry.
    pub margin: f32,
    /// Part of the question that some wording of this entry covers.
    pub covered: f32,
}

impl FaqMatch<'_> {
    pub fn ready(&self) -> bool {
        self.score >= FAQ_MIN && self.margin >= FAQ_MARGIN && self.covered >= FAQ_COVERED
    }
    /// Without a language model a likely answer is better than none.
    pub fn likely(&self) -> bool {
        self.ready() || self.score >= 0.42 && self.margin >= 0.10 && self.covered >= FAQ_COVERED
    }
}

pub struct Knowledge {
    pub faq: Vec<FaqEntry>,
    faq_stems: Vec<(usize, Vec<String>)>,
    faq_idf: Idf,
    chunks: Vec<Chunk>,
    index: Passages,
    pub status: KbStatus,
}

pub struct Context_ {
    pub text: String,
    pub sources: Vec<String>,
}

fn is_followup(q: &str) -> bool {
    q.split_whitespace().count() <= 7
        && (has(regex!(r"(?i)^\s*(a|i|oraz|to|no|a co|a jak|a ile|a kiedy|a gdzie)\b"), q)
            || has(regex!(r"(?i)\b(tego|tym|tam|tej|ten|ta|tę|tych|nim|niej|nich|go|jego|jej|ich|tamt\w*)\b"), q))
}

impl Knowledge {
    /// `base`: folder shipped with the application (`faq.md`, `chunks.jsonl`); `own`: the user's folder.
    pub fn load(base: &Path, own: &Path) -> Result<Self> {
        let t = std::time::Instant::now();
        let mut faq = parse_faq(&fs::read_to_string(base.join("faq.md")).context("brak bazy wiedzy (faq.md)")?);
        for mut e in parse_faq(&fs::read_to_string(own.join("faq.md")).unwrap_or_default()) {
            e.own = true;
            match faq.iter_mut().find(|x| x.key == e.key) {
                Some(x) => *x = e,
                None => faq.push(e),
            }
        }
        let mut chunks: Vec<Chunk> = vec![];
        for l in fs::read_to_string(base.join("chunks.jsonl")).context("brak bazy wiedzy (chunks.jsonl)")?.lines() {
            let c: Chunk = serde_json::from_str(l)?;
            // FAQ answers are taken from the current faq.md below. Error pages of the website carry nothing.
            if c.url != "dokument: faq.md" && !c.title.starts_with("Ups!") {
                chunks.push(c);
            }
        }
        for e in &faq {
            chunks.push(Chunk {
                text: format!("{}\n{}", e.questions.join(" "), e.answer),
                title: e.questions[0].clone(),
                url: "FAQ".into(),
                date: String::new(),
                pinned: true,
                archive: None,
            });
        }
        let mut docs = vec![];
        let mut files: Vec<PathBuf> =
            fs::read_dir(own.join("docs")).map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default();
        files.sort();
        for f in files {
            let name = f.file_name().unwrap_or_default().to_string_lossy().to_string();
            let bytes = f.metadata().map_or(0, |m| m.len());
            match read_document(&f) {
                Ok(text) => {
                    let all = chunk(&text, 900, 150);
                    let title = f.file_stem().unwrap_or_default().to_string_lossy().replace(['_', '-'], " ");
                    let before = chunks.len();
                    chunks.extend(all.into_iter().filter(|c| !personal(c)).map(|text| Chunk {
                        text,
                        title: title.clone(),
                        url: format!("dokument: {name}"),
                        date: String::new(),
                        pinned: true,
                        archive: None,
                    }));
                    docs.push(DocInfo { name, bytes, chunks: chunks.len() - before, error: None });
                }
                Err(e) => docs.push(DocInfo { name, bytes, chunks: 0, error: Some(format!("{e:#}")) }),
            }
        }
        mark_archive(&mut chunks);
        let index = Passages::new(chunks.iter().map(|c| (c.title.as_str(), c.text.as_str())));
        let faq_stems: Vec<(usize, Vec<String>)> = faq.iter().enumerate().flat_map(|(i, e)| e.questions.iter().map(move |q| (i, stems(q)))).collect();
        // Rarity is judged among topics, not among the many ways to ask about one topic.
        let topics: Vec<Vec<String>> = faq.iter().map(|e| e.questions.iter().flat_map(|q| stems(q)).collect()).collect();
        let faq_idf = Idf::new(topics.iter().map(|v| v.as_slice()));
        let status = KbStatus {
            faq: faq.len(),
            faq_own: faq.iter().filter(|e| e.own).count(),
            chunks: chunks.len(),
            docs,
            built_ms: t.elapsed().as_millis() as u64,
        };
        Ok(Self { faq, faq_stems, faq_idf, chunks, index, status })
    }

    pub fn best_faq(&self, question: &str) -> Option<FaqMatch<'_>> {
        // "Cześć! Kim jesteś?" is a question, not a greeting.
        let bare = sub(regex!(r"(?i)^\s*(cześć|hej|hejka|siema|witaj|witam|dzień dobry|dobry wieczór)[\s,.!]+(?=\w)"), question, "");
        let question = bare.as_str();
        let q = stems(question);
        let folded = fold(question);
        let plain = |s: &str| fold(s).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        let me = plain(&folded);
        // A question made of stop words only ("Kim jesteś?") can still match literally.
        if let Some(e) = self.faq.iter().find(|e| e.questions.iter().any(|x| plain(x) == me)) {
            return Some(FaqMatch { entry: e, score: 1.0, margin: 1.0, covered: 1.0 });
        }
        if q.is_empty() {
            return None;
        }
        let mut per = vec![0.0f32; self.faq.len()];
        for (i, v) in &self.faq_stems {
            per[*i] = per[*i].max(similarity(&self.faq_idf, &q, v));
        }
        let best = (0..per.len()).max_by(|a, b| per[*a].total_cmp(&per[*b]))?;
        let second = per.iter().enumerate().filter(|(i, _)| *i != best).map(|x| *x.1).fold(0.0, f32::max);
        let covered = self.faq_stems.iter().filter(|(i, _)| *i == best).map(|(_, v)| covered(&self.faq_idf, &q, v)).fold(0.0, f32::max);
        (per[best] > 0.0).then(|| FaqMatch { entry: &self.faq[best], score: per[best], margin: per[best] - second, covered })
    }

    /// Passages for the model. A short follow-up ("a ile to trwa?") is searched together with the previous question.
    pub fn context(&self, question: &str, previous: Option<&str>, max_chars: usize) -> Context_ {
        let mut score = self.index.score(question);
        if let Some(p) = previous.filter(|_| is_followup(question)) {
            for (s, o) in score.iter_mut().zip(self.index.score(&format!("{p} {question}"))) {
                *s = s.max(o - 0.02);
            }
        }
        // The closest ready answer always reaches the model, even when it was not close enough to be spoken as it is.
        if let Some(m) = self.best_faq(question).filter(|m| m.score >= 0.42) {
            if let Some(i) = self.chunks.iter().position(|c| c.url == "FAQ" && c.title == m.entry.questions[0]) {
                score[i] = score[i].max(1.0);
            }
        }
        let mut hits: Vec<(f32, usize)> = score
            .into_iter()
            .enumerate()
            .map(|(i, s)| {
                let c = &self.chunks[i];
                let blank_form = c.text.matches('…').count() + c.text.matches(".....").count() * 5 > 20;
                (s + if c.pinned { 0.06 } else { 0.0 } - if c.archive.is_some() { 0.05 } else { 0.0 } - if blank_form { 1.0 } else { 0.0 }, i)
            })
            .filter(|x| x.0 >= PASSAGE_MIN)
            .collect();
        hits.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut per: HashMap<&str, usize> = HashMap::new();
        hits.retain(|(_, i)| {
            let n = per.entry(self.chunks[*i].url.as_str()).or_insert(0);
            *n += 1;
            *n <= if self.chunks[*i].url == "FAQ" { 3 } else { 2 }
        });
        hits.truncate(6);
        let (mut text, mut sources) = (String::new(), vec![]);
        for (n, (_, i)) in hits.iter().enumerate() {
            let c = &self.chunks[*i];
            let mut head = format!("[{}] {}", n + 1, c.title);
            match c.archive {
                Some(y) => head += &format!(" [ARCHIWUM: dotyczy roku {y} lub wcześniej]"),
                None if !c.date.is_empty() => head += &format!(" ({})", c.date),
                None => {}
            }
            let block = format!("{head}\n{}\n\n", c.text);
            if text.chars().count() + block.chars().count() > max_chars {
                break;
            }
            text += &block;
            if !sources.contains(&c.title) {
                sources.push(c.title.clone());
            }
        }
        Context_ { text: text.trim().to_string(), sources }
    }
}

/// Page dates are unreliable (old pages get edited), so the newest year a page mentions decides: over three years
/// back means it describes the past.
fn mark_archive(chunks: &mut [Chunk]) {
    let this = time::OffsetDateTime::now_utc().year() as u32;
    let mut newest: HashMap<String, u32> = HashMap::new();
    for c in chunks.iter() {
        for y in regex!(r"\b(19[6-9]\d|20[0-4]\d)\b").find_iter(&c.text).filter_map(|m| m.ok()).filter_map(|m| m.as_str().parse::<u32>().ok()) {
            let e = newest.entry(c.url.clone()).or_insert(0);
            *e = (*e).max(y);
        }
    }
    for c in chunks.iter_mut().filter(|c| !c.pinned) {
        c.archive = newest.get(&c.url).copied().filter(|y| *y + 3 < this);
    }
}

/// Add a document of the user after checking that it can be read. Returns the stored file name.
pub fn add_document(own: &Path, src: &Path) -> Result<String> {
    read_document(src)?;
    let dir = own.join("docs");
    fs::create_dir_all(&dir)?;
    let name = src.file_name().context("nazwa pliku")?.to_string_lossy().to_string();
    let taken: HashSet<String> = fs::read_dir(&dir)?.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
    let mut target = name.clone();
    let (stem, ext) = name.rsplit_once('.').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((name.clone(), String::new()));
    let mut n = 2;
    while taken.contains(&target) {
        target = format!("{stem} ({n}).{ext}");
        n += 1;
    }
    fs::copy(src, dir.join(&target))?;
    Ok(target)
}

pub fn remove_document(own: &Path, name: &str) -> Result<()> {
    if name.contains(['/', '\\']) || name.starts_with('.') {
        bail!("niepoprawna nazwa pliku");
    }
    fs::remove_file(own.join("docs").join(name)).with_context(|| format!("nie można usunąć {name}"))
}

/// Create or replace one of the user's own answers.
pub fn save_faq(own: &Path, mut e: FaqEntry) -> Result<()> {
    e.questions.retain(|q| !q.trim().is_empty());
    if e.questions.is_empty() || e.answer.trim().is_empty() {
        bail!("wpis musi mieć co najmniej jedno pytanie i odpowiedź");
    }
    if e.key.trim().is_empty() {
        e.key = stems(&e.questions[0]).into_iter().take(4).collect::<Vec<_>>().join("_");
        if e.key.is_empty() {
            e.key = "wpis".into();
        }
    }
    e.key = e.key.replace(['\n', '#'], " ").trim().to_string();
    fs::create_dir_all(own)?;
    let p = own.join("faq.md");
    let mut all = parse_faq(&fs::read_to_string(&p).unwrap_or_default());
    all.retain(|x| x.key != e.key);
    all.push(e);
    crate::store::write_atomic(&p, write_faq(&all).as_bytes())
}

/// Remove one of the user's own answers. A shipped answer with the same key comes back.
pub fn delete_faq(own: &Path, key: &str) -> Result<()> {
    let p = own.join("faq.md");
    let mut all = parse_faq(&fs::read_to_string(&p).unwrap_or_default());
    all.retain(|x| x.key != key);
    crate::store::write_atomic(&p, write_faq(&all).as_bytes())
}

#[doc(hidden)]
pub fn _is_followup(q: &str) -> bool {
    is_followup(q)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_dated_answer_gives_way_to_the_general_one() {
        let faq = "## ferie\n? Kiedy ferie?\n! od 2027-02-01 Termin ogłasza ministerstwo.\nOd osiemnastego stycznia.\n";
        assert_eq!(parse_faq_on(faq, "2027-01-31")[0].answer, "Od osiemnastego stycznia.");
        assert_eq!(parse_faq_on(faq, "2027-02-01")[0].answer, "Termin ogłasza ministerstwo.");
    }

    #[test]
    fn documents_are_read() {
        let d = tempfile::tempdir().unwrap();
        let docx = d.path().join("a.docx");
        let mut z = zip::ZipWriter::new(fs::File::create(&docx).unwrap());
        z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all("<w:document xmlns:w=\"x\"><w:p><w:t>Koło R&amp;D dzia&#322;a we wtorki od piętnastej do siedemnastej w sali dwieście dwa.</w:t></w:p><w:p><w:t>Zapisy u opiekuna.</w:t></w:p></w:document>".as_bytes()).unwrap();
        z.finish().unwrap();
        assert_eq!(
            read_document(&docx).unwrap(),
            "Koło R&D działa we wtorki od piętnastej do siedemnastej w sali dwieście dwa.\nZapisy u opiekuna.\n"
        );

        // A PDF with a correct table of offsets, then one that used to overflow the stack.
        let line = "The robotics club meets every Tuesday from three to five in room two hundred and two.";
        let content = format!("BT /F1 12 Tf 20 700 Td ({line}) Tj ET");
        let pdf = |extra: &str| {
            let objects = [
                format!("<</Type/Catalog/Pages 2 0 R{extra}>>"),
                "<</Type/Pages/Kids[3 0 R]/Count 1>>".into(),
                "<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 800]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>".into(),
                format!("<</Length {}>>\nstream\n{content}\nendstream", content.len()),
                "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".into(),
            ];
            let (mut out, mut at) = (String::from("%PDF-1.4\n"), vec![]);
            for (i, o) in objects.iter().enumerate() {
                at.push(out.len());
                out += &format!("{} 0 obj\n{o}\nendobj\n", i + 1);
            }
            let x = out.len();
            out += "xref\n0 6\n0000000000 65535 f \n";
            at.iter().for_each(|a| out += &format!("{a:010} 00000 n \n"));
            out + &format!("trailer\n<</Size 6/Root 1 0 R>>\nstartxref\n{x}\n%%EOF\n")
        };
        let p = d.path().join("a.pdf");
        fs::write(&p, pdf("")).unwrap();
        assert!(read_document(&p).unwrap().contains("every Tuesday"));
        fs::write(&p, pdf(&format!("/X {}{}", "[".repeat(20000), "]".repeat(20000)))).unwrap();
        assert!(read_document(&p).is_err());
        fs::write(&p, "%PDF-1.4 uszkodzony").unwrap();
        assert!(read_document(&p).is_err());
    }
}
