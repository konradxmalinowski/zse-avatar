"""Build the school knowledge base.

  python -m zse.kb_build crawl     # download zse-zdwola.pl pages + linked PDFs, then everything the WordPress API
                                   # lists (all posts, pages, events; PDF/DOCX/ODT from the media library)
  python -m zse.kb_build api       # only the WordPress API part
  python -m zse.kb_build index     # chunk raw + knowledge/docs/* and build the embedding index
  python -m zse.kb_build all

Own documents (PDF, DOCX, TXT, MD) go to knowledge/docs/ (in the repo), then run `index`.
"""
import hashlib
import json
import re
import sys
import time
import urllib.robotparser
from pathlib import Path
from urllib.parse import urljoin, urlparse

import numpy as np
import requests

from . import config as C

SITE = "https://zse-zdwola.pl"
UA = "Mozilla/5.0 (compatible; school-kb-builder/1.0)"
RAW = C.KB_DIR / "raw"
DOCS = C.KB_DIR / "docs"
INDEX = C.KB_DIR / "index"
DELAY = 0.7
MAX_PAGES = 600
SKIP = re.compile(r"/(wp-admin|wp-json|feed|comments|xmlrpc|tag|author|page/\d+)|\?|\.(jpg|jpeg|png|gif|webp|svg|zip|mp4|ics)$", re.I)


def _get(sess, url, **kw):
    for attempt in range(3):
        try:
            return sess.get(url, timeout=30, **kw)
        except requests.RequestException:
            time.sleep(2 * (attempt + 1))
    return None


def sitemap_urls(sess):
    urls, todo, seen = [], [SITE + "/sitemap.xml"], set()
    while todo:
        sm = todo.pop()
        if sm in seen:
            continue
        seen.add(sm)
        r = _get(sess, sm)
        if not r or r.status_code != 200:
            continue
        locs = re.findall(r"<loc>\s*([^<\s]+)\s*</loc>", r.text)
        for loc in locs:
            (todo if loc.endswith(".xml") else urls).append(loc)
    return urls


def crawl():
    import trafilatura
    RAW.mkdir(parents=True, exist_ok=True)
    rp = urllib.robotparser.RobotFileParser(SITE + "/robots.txt")
    rp.read()
    sess = requests.Session()
    sess.headers["User-Agent"] = UA
    queue = sitemap_urls(sess) or [SITE + "/"]
    print(f"sitemap: {len(queue)} urls")
    seen, pdfs, n = set(), set(), 0
    while queue and n < MAX_PAGES:
        url = queue.pop(0).split("#")[0]
        if url in seen or SKIP.search(url) or not rp.can_fetch(UA, url):
            continue
        seen.add(url)
        r = _get(sess, url)
        time.sleep(DELAY)
        if not r or r.status_code != 200 or "text/html" not in r.headers.get("content-type", ""):
            continue
        n += 1
        html = r.text
        text = trafilatura.extract(html, include_tables=True, include_links=False, favor_recall=True) or ""
        meta = trafilatura.extract_metadata(html)
        title = (meta.title if meta and meta.title else url).strip()
        date = meta.date if meta and meta.date else ""
        if len(text) > 80:
            fn = RAW / (hashlib.md5(url.encode()).hexdigest() + ".json")
            fn.write_text(json.dumps({"url": url, "title": title, "date": date, "text": text}, ensure_ascii=False), encoding="utf-8")
        for href in re.findall(r'href="([^"]+)"', html):
            u = urljoin(url, href.replace("&#038;", "&"))
            if urlparse(u).netloc.endswith("zse-zdwola.pl"):
                if u.lower().endswith(".pdf"):
                    pdfs.add(u)
                elif u.startswith(SITE) and u not in seen and not SKIP.search(u):
                    queue.append(u)
        print(f"[{n}] {title[:70]}  ({len(text)} chars)")
    print(f"pages: {n}, pdfs found: {len(pdfs)}")
    pdir = RAW / "pdf"
    pdir.mkdir(exist_ok=True)
    for u in sorted(pdfs):
        fn = pdir / (hashlib.md5(u.encode()).hexdigest() + ".pdf")
        if fn.exists():
            continue
        r = _get(sess, u)
        time.sleep(DELAY)
        if r and r.status_code == 200 and r.content[:4] == b"%PDF":
            fn.write_bytes(r.content)
            (pdir / (fn.stem + ".url")).write_text(u, encoding="utf-8")
            print(f"pdf {u}")


# WordPress REST API: every post, page and calendar event (also ones not linked from menus or the sitemap) and every
# document in the media library (PDF, DOCX, ODT). Spreadsheets, archives and photos are skipped on purpose:
# spreadsheets are where lists of students live, photos carry no text.
API = SITE + "/wp-json/wp/v2"
API_TYPES = ("posts", "pages", "calendar_event")
DOC_MIMES = {"application/pdf": ".pdf",
             "application/vnd.openxmlformats-officedocument.wordprocessingml.document": ".docx",
             "application/vnd.oasis.opendocument.text": ".odt"}


def _api_list(sess, path, fields):
    out, page = [], 1
    while True:
        r = _get(sess, f"{API}/{path}", params={"per_page": 100, "page": page, "_fields": fields})
        time.sleep(DELAY)
        if not r or r.status_code != 200:
            break
        items = r.json()
        out += items
        if page >= int(r.headers.get("X-WP-TotalPages", 1)):
            break
        page += 1
    return out


def _html_text(html):
    import trafilatura
    t = trafilatura.extract(f"<html><body><article>{html}</article></body></html>", include_tables=True,
                            include_links=False, favor_recall=True) or ""
    if len(t) < 40:      # very short content: fall back to plain text of the markup
        from lxml import html as LH
        try:
            t = LH.fromstring(f"<div>{html}</div>").text_content()
        except Exception:
            t = re.sub(r"<[^>]+>", " ", html)
    return re.sub(r"[ \t]+", " ", t).strip()


def crawl_api():
    RAW.mkdir(parents=True, exist_ok=True)
    sess = requests.Session()
    sess.headers["User-Agent"] = UA
    n = 0
    for t in API_TYPES:
        items = _api_list(sess, t, "link,title,date,content")
        for it in items:
            url = it.get("link", "").split("#")[0]
            if not url or EXCLUDE.search(url):
                continue
            text = _html_text((it.get("content") or {}).get("rendered", ""))
            title = _html_text((it.get("title") or {}).get("rendered", "")) or url
            if len(text) > 80:
                fn = RAW / (hashlib.md5(url.encode()).hexdigest() + ".json")
                old = json.loads(fn.read_text(encoding="utf-8")) if fn.exists() else None
                if old is None or len(text) > len(old.get("text", "")):   # keep the richer of page crawl / API
                    fn.write_text(json.dumps({"url": url, "title": title, "date": (it.get("date") or "")[:10],
                                              "text": text, "source": f"api:{t}"}, ensure_ascii=False),
                                  encoding="utf-8")
                    n += 1
        print(f"api {t}: {len(items)} items")
    print(f"api: {n} pages new or richer than the page crawl")
    media = _api_list(sess, "media", "source_url,mime_type,title")
    fdir = RAW / "pdf"
    fdir.mkdir(exist_ok=True)
    got = 0
    for m in media:
        ext = DOC_MIMES.get(m.get("mime_type"))
        u = m.get("source_url", "")
        if not ext or not u or EXCLUDE.search(u):
            continue
        fn = fdir / (hashlib.md5(u.encode()).hexdigest() + ext)
        if fn.exists():
            continue
        r = _get(sess, u)
        time.sleep(DELAY)
        if r and r.status_code == 200 and len(r.content) > 100:
            fn.write_bytes(r.content)
            (fdir / (fn.stem + ".url")).write_text(u, encoding="utf-8")
            got += 1
            print(f"doc {u}")
    print(f"media: {len(media)} items, {got} new documents")


def _doc_text(path):
    """Text of a downloaded document: PDF, DOCX (python-docx) or ODT (content.xml, no extra dependency)."""
    suf = path.suffix.lower()
    if suf == ".pdf":
        return _pdf_text(path)
    try:
        if suf == ".docx":
            import docx
            d = docx.Document(str(path))
            parts = [p.text for p in d.paragraphs]
            for table in d.tables:
                for row in table.rows:
                    parts.append(" | ".join(c.text.strip() for c in row.cells))
            return "\n".join(parts)
        if suf == ".odt":
            import zipfile
            xml = zipfile.ZipFile(path).read("content.xml").decode("utf-8", "ignore")
            xml = re.sub(r"</text:(p|h)>", "\n", xml)
            return re.sub(r"<[^>]+>", "", xml)
    except Exception as e:
        print(f"  doc error {path.name}: {e}")
    return ""


_UP, _LO = "A-ZĄĆĘŁŃÓŚŹŻ", "a-ząćęłńóśźż"
NAME_LIST = re.compile(rf"\b\d{{1,3}}[.)]?\s*\|?\s*[{_UP}][{_LO}]+(?:-[{_UP}][{_LO}]+)?\s+[{_UP}][{_LO}]+")
# A line that is only "<nr> Surname Firstname" is a list entry; removed even if the rest of the list sits in another chunk.
NAME_LINE = re.compile(rf"^[ \t|]*\d{{1,3}}[.)]?[ \t|]*[{_UP}][{_LO}]+(?:-[{_UP}][{_LO}]+)?[ \t]+[{_UP}][{_LO}]+"
                       rf"(?:[ \t]+[{_UP}][{_LO}]+)?[ \t|]*$", re.M)
# Lists of people in running text ("Chlebicz Adrian, Czacherski Krzysztof, ..." or chronicle paragraphs naming dozens
# of former students): a chunk that names PEOPLE_MAX or more different persons is dropped. A person = a capitalised
# word pair where one word is a common Polish first name (any case ending), so "Dzień Patrona" does not count.
_FIRST = ("adam adrian agata agnieszka aleksander aleksandra alicja andrzej aneta anna antoni arkadiusz artur barbara bartosz "
          "beata bogdan bogumiła bożena czesław damian daniel dariusz dawid dominik dorota edmund edward elżbieta emilia emil "
          "ewa filip franciszek grażyna grzegorz halina hanna henryk igor irena iwona izabela jacek jadwiga jakub jan janina "
          "janusz jarosław jerzy joanna jolanta józef julia julian justyna kacper kamil kamila karol karolina katarzyna "
          "kazimierz klaudia konrad krystian krystyna krzysztof leszek lucyna łukasz maciej magdalena małgorzata marcin marek "
          "maria marian mariusz marta marzena mateusz michał mikołaj milena mirosław monika natalia norbert oliwia oskar patryk "
          "paulina paweł piotr przemysław radosław rafał robert roman romuald ryszard sebastian sławomir stanisław stefan "
          "stefania szymon tadeusz teresa tomasz urszula wanda weronika wiesław wiktor wiktoria witold wojciech wojtek zbigniew "
          "zdzisław zofia zuzanna").split()
_FIRST_RE = re.compile(r"^(" + "|".join(_FIRST) + r")(a|e|i|y|o|u|em|ie|ą|ę|owi|owie)?$")
_PAIR = re.compile(rf"\b([{'A-ZĄĆĘŁŃÓŚŹŻ'}][{'a-ząćęłńóśźż'}]{{2,}})\s+([{'A-ZĄĆĘŁŃÓŚŹŻ'}][{'a-ząćęłńóśźż'}]{{2,}}(?:-[{'A-ZĄĆĘŁŃÓŚŹŻ'}][{'a-ząćęłńóśźż'}]+)?)")
PEOPLE_MAX = 5


def named_people(text):
    """Set of (first-5-letters, first-5-letters) keys of the different persons named in `text`."""
    people = set()
    for a, b in _PAIR.findall(text):
        if _FIRST_RE.match(a.lower()) or _FIRST_RE.match(b.lower()):
            people.add((a.lower()[:5], b.lower()[:5]))
    return people


def count_people(text):
    """Number of different persons named in `text` (first name + surname, in either order)."""
    return len(named_people(text))


COOKIE = re.compile(r"Używamy informacji zapisanych za pomocą plików cookies.*?(„Odrzuć”|\"Odrzuć\")", re.S)


def ocr_pages():
    """Pages whose content is an image (e.g. course flyers): OCR the images inside the page content."""
    import pytesseract
    from PIL import Image
    from io import BytesIO
    from lxml import html as LH
    sess = requests.Session()
    sess.headers["User-Agent"] = UA
    for f in sorted(RAW.glob("*.json")):
        d = json.loads(f.read_text(encoding="utf-8"))
        body = COOKIE.sub("", d["text"]).strip()
        if len(body) > 300 or d.get("ocr"):
            continue
        r = _get(sess, d["url"])
        time.sleep(DELAY)
        if not r or r.status_code != 200:
            continue
        doc = LH.fromstring(r.text)
        imgs = doc.xpath("//*[contains(@class,'entry-content')]//img/@src")
        texts = []
        for src in imgs[:6]:
            u = urljoin(d["url"], src)
            ir = _get(sess, u)
            time.sleep(DELAY)
            if not ir or ir.status_code != 200:
                continue
            try:
                t = pytesseract.image_to_string(Image.open(BytesIO(ir.content)).convert("RGB"), lang="pol")
            except Exception:
                continue
            t = re.sub(r"[ \t]+", " ", t)
            lines = [l.strip() for l in t.splitlines() if len(re.findall(r"[a-ząćęłńóśźż]", l.lower())) >= 4]
            if lines:
                texts.append("\n".join(lines))
        if texts:
            d["text"] = (body + "\n" + "\n\n".join(texts)).strip()
            d["ocr"] = True
            f.write_text(json.dumps(d, ensure_ascii=False), encoding="utf-8")
            print(f"OCR {d['title']}: {len(d['text'])} chars")


def _pdf_text(path):
    from pypdf import PdfReader
    try:
        return "\n".join((p.extract_text() or "") for p in PdfReader(str(path)).pages)
    except Exception as e:
        print(f"  pdf error {path.name}: {e}")
        return ""


# Excluded from the knowledge base: student lists, procurement, military notices, blank forms.
EXCLUDE = re.compile(r"lista-zakwalifikowanych|lista_|BZP-|Obwieszczenie|Zalacznik-nr-[12]-Wzor|Wzor-|"
                     r"formularz|deklaracj|kwalifikacja-wojskowa|nekrolog|lista_obecnosci|-lista/?$|"
                     r"wycieczka-pracownicza|Turcja_ZSE|oferta-pracy|dokumenty-dla-pracownika|fundusz-socjalny|zfz-|"
                     # old EU-project rules: their project recruitment and bonus points confuse school admission
                     r"W-PROJEKCIE|Regulamin_Projektu|REGULAMIN-STAZY|Instrukcja_rekrutacyjna|"
                     r"Regulamin%20rekrutacji|Regulamin rekrutacji uczni|HARMONOGRAM-UDZIELANIA|harmonogram-udzielania", re.I)
# Content-based: student name tables and ranking lists must never reach the avatar.
PERSONAL = re.compile(r"imi[eę] (i )?nazwisko|lista (os[oó]b|uczni[oó]w|kandydat[oó]w) zakwalifikowanych|"
                      r"zdobyte punkty|lista rankingowa", re.I)


def load_documents():
    docs = []
    for f in sorted(RAW.glob("*.json")):
        d = json.loads(f.read_text(encoding="utf-8"))
        if EXCLUDE.search(d["url"]):
            continue
        d["text"] = COOKIE.sub("", d["text"]).strip()
        if PERSONAL.search(d["text"]):
            print(f"  excluded (personal data): {d['url']}")
            continue
        if len(d["text"]) > 60:
            docs.append(d)
    files = [f for f in sorted((RAW / "pdf").glob("*")) if f.suffix.lower() in (".pdf", ".docx", ".odt")]
    for f in files:
        url = (f.with_suffix(".url")).read_text(encoding="utf-8").strip()
        if EXCLUDE.search(url):
            print(f"  excluded: {url}")
            continue
        t = _doc_text(f)
        if PERSONAL.search(t[:5000]) and "regulamin" not in url.lower():
            print(f"  excluded (personal data): {url}")
            continue
        if len(t.strip()) > 200:
            docs.append({"url": url, "title": Path(urlparse(url).path).stem.replace("_", " "), "date": "", "text": t})
        else:
            print(f"  skip (scan/no text): {url}")
    # FAQ answers are indexed as pinned chunks so the LLM sees them for paraphrased questions
    faq_file = C.KB_DIR / "faq.md"
    if faq_file.exists():
        for block in re.split(r"\n(?=## )", faq_file.read_text(encoding="utf-8")):
            lines = block.strip().splitlines()
            if not block.startswith("## ") or len(lines) < 2:
                continue
            qs = [l[2:].strip() for l in lines[1:] if l.startswith("? ")]
            ans = " ".join(l.strip() for l in lines[1:] if l.strip() and not l.startswith(("? ", "#")))
            if qs and ans:
                docs.append({"url": "dokument: faq.md", "title": qs[0], "date": "",
                             "text": " ".join(qs) + "\n" + ans, "pinned": True})
    DOCS.mkdir(parents=True, exist_ok=True)
    for f in sorted(DOCS.rglob("*")):
        t = ""
        if f.suffix.lower() == ".pdf":
            t = _pdf_text(f)
        elif f.suffix.lower() == ".md":   # one document per "## " section
            for sec in re.split(r"\n(?=## )", f.read_text(encoding="utf-8", errors="ignore")):
                head = sec.splitlines()[0].lstrip("# ").strip() if sec.strip() else ""
                if len(sec.strip()) > 60:
                    docs.append({"url": f"dokument: {f.name}", "title": head or f.stem, "date": "", "text": sec,
                                 "pinned": True})
            continue
        elif f.suffix.lower() == ".txt":
            t = f.read_text(encoding="utf-8", errors="ignore")
        elif f.suffix.lower() == ".docx":
            import docx
            t = "\n".join(p.text for p in docx.Document(str(f)).paragraphs)
        if t.strip():
            docs.append({"url": f"dokument: {f.name}", "title": f.stem, "date": "", "text": t})
    return docs


def chunk(text, size=900, overlap=150):
    text = re.sub(r"[ \t]+", " ", text)
    text = re.sub(r"\n{3,}", "\n\n", text).strip()
    paras = [p.strip() for p in re.split(r"\n\s*\n|\n(?=[-•*\d]+[.)]?\s)", text) if p.strip()]
    out, cur = [], ""
    for p in paras:
        if len(cur) + len(p) + 1 <= size:
            cur = (cur + "\n" + p).strip()
            continue
        if cur:
            out.append(cur)
        while len(p) > size:
            cut = p.rfind(". ", 0, size)
            cut = cut + 1 if cut > size // 2 else size
            out.append(p[:cut].strip())
            p = p[max(0, cut - overlap):]
        cur = (out[-1][-overlap:] + "\n" + p) if out and overlap else p
    if cur:
        out.append(cur)
    return [c for c in out if len(c) > 60]


def build_index():
    from sentence_transformers import SentenceTransformer
    docs = load_documents()
    seen_hash, chunks = set(), []
    dropped = people_dropped = 0
    for d in docs:
        if not d.get("pinned"):
            d["text"], n = NAME_LINE.subn("", d["text"])
            dropped += n
        pieces = [d["text"].strip()] if d.get("pinned") and len(d["text"]) < 2500 else chunk(d["text"])
        for c in pieces:
            if len(NAME_LIST.findall(c)) >= 6:   # numbered list of people (students) -> personal data
                continue
            if not d.get("pinned") and count_people(c) >= PEOPLE_MAX:   # names of many persons -> personal data
                people_dropped += 1
                continue
            h = hashlib.md5(c.encode()).hexdigest()
            if h in seen_hash:      # menus/footers repeated on many pages
                continue
            seen_hash.add(h)
            chunks.append({"text": c, "title": d["title"], "url": d["url"], "date": d.get("date", ""),
                           "pinned": bool(d.get("pinned"))})
    print(f"documents: {len(docs)}, chunks: {len(chunks)}, removed person-list lines: {dropped}, "
          f"chunks dropped for naming {PEOPLE_MAX}+ persons: {people_dropped}")
    import torch
    model = SentenceTransformer(C.RAG_EMBED_MODEL, device="cpu", model_kwargs={"dtype": torch.float32})
    t = time.perf_counter()
    passages = [f"{c['title']}\n{c['text']}" for c in chunks]
    emb = model.encode(passages, batch_size=16, normalize_embeddings=True, show_progress_bar=True)
    print(f"embedded in {time.perf_counter()-t:.0f}s, dim={emb.shape[1]}")
    INDEX.mkdir(parents=True, exist_ok=True)
    np.save(INDEX / "emb.npy", emb.astype(np.float32))
    with open(INDEX / "chunks.jsonl", "w", encoding="utf-8") as f:
        for c in chunks:
            f.write(json.dumps(c, ensure_ascii=False) + "\n")
    (INDEX / "meta.json").write_text(json.dumps({"model": C.RAG_EMBED_MODEL, "built": time.strftime("%Y-%m-%d %H:%M"),
                                                 "chunks": len(chunks), "documents": len(docs)}), encoding="utf-8")
    print(f"index saved to {INDEX}")


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "all"
    if cmd in ("crawl", "all"):
        crawl()
    if cmd in ("api", "crawl", "all"):
        crawl_api()
    if cmd in ("ocr", "crawl", "all"):
        ocr_pages()
    if cmd in ("index", "all"):
        build_index()
