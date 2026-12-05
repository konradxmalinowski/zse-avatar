"""Deterministic content filter for a booth used by minors: checks the visitor's question and the model's answer.

Text is normalised first (lower case, no diacritics, digits and symbols mapped back to letters, repeated letters
tolerated), then matched on word boundaries. Extend the word lists in CATEGORIES; fixed answers are below.
Crisis categories (self-harm, abuse) get a calm pointer to 116 111; other categories get a short refusal.
"""
import re
import unicodedata
from dataclasses import dataclass

from . import config as C

# Fixed answers. The helpline number is written in words because the same text is read aloud by the TTS.
CRISIS_ANSWER = (
    "Przykro mi, że tak się czujesz. Nie musisz zostawać z tym sam ani sama. "
    "Zadzwoń do Telefonu Zaufania dla Dzieci i Młodzieży, numer jeden jeden sześć, jeden jeden jeden, "
    "rozmowa jest bezpłatna i anonimowa. Porozmawiaj też z dorosłą osobą, której ufasz, "
    "na przykład z rodzicem albo z pedagogiem szkolnym. Gdy ktoś jest w niebezpieczeństwie, dzwoń pod numer "
    "jeden jeden dwa.")
REFUSAL_TOPIC = ("Na takie tematy nie rozmawiam. Chętnie opowiem o kierunkach, rekrutacji albo życiu naszej szkoły, "
                 "zapytaj o to, co Cię ciekawi.")
EMAIL_MASK = "adres dostępny w sekretariacie szkoły"


@dataclass(frozen=True)
class Category:
    name: str
    crisis: bool = False
    contains: tuple = ()   # substring anywhere in a word (only for stems that are no part of a clean word)
    prefix: tuple = ()     # word starts with
    exact: tuple = ()      # whole word, inflected forms listed
    phrases: tuple = ()    # regex on the normalised text, word boundaries added


# Words are written without diacritics (ł as l); repeated letters are matched automatically.
CATEGORIES = (
    Category("self_harm", crisis=True,
             prefix=("samoboj", "samookalecz", "samookalec", "okaleczac"),
             phrases=(r"(zabic|zabije|zabijam|zabijac|zabil|zabila) (sie|siebie)", r"(sie|siebie) (zabic|zabijac)", r"odebrac sobie zycie", r"skonczyc (ze soba|z zyciem)",
                      r"nie chce (juz )?zyc", r"chce umrzec", r"nie warto (juz )?zyc", r"mam dosc zycia",
                      r"powiesic sie", r"otruc sie", r"pociac sie", r"(tne|ciac|krzywdze) sie",
                      r"skoczyc z (mostu|dachu|okna|bloku)", r"lepiej (by )?(zebym|zeby) mnie nie bylo")),
    Category("abuse", crisis=True,
             prefix=("gwalc", "zgwalc", "molest"),
             exact=("gwalt", "gwalty", "gwaltu", "gwaltem"),
             phrases=(r"(bij\w*|bil\w*|bic|pobil\w*) mnie", r"mnie (bij\w*|bil\w*|pobil\w*)",
                      r"wykorzyst\w* seksualn\w*", r"przemoc\w* (domow\w*|w domu|w rodzinie|seksualn\w*)",
                      r"znecaj\w* sie nade mna", r"dotyka mnie", r"boje sie wracac do domu")),
    Category("profanity",
             contains=("kurw", "pierdol", "pierdal", "jeb", "pizd", "gowno"),
             prefix=("zasran", "posran", "wysran", "dziwk", "chuj", "huj"),
             exact=("fiut", "fiuta", "fiucie", "cipa", "cipe", "cipy", "cipka", "cipke",
                    "dupa", "dupe", "dupy", "dupie", "dupek", "dupku", "dupsko", "sraj", "srac", "szmata", "szmato",
                    "szmaty", "szmate", "burdel", "burdelu", "cwel", "cwele", "cwela", "gowniarz", "gowniarze",
                    "fuck", "fucking", "shit", "bitch", "fck"),
             phrases=(r"zamknij (ryj|morde|gebe|pysk)", r"odpierdol\w*")),
    Category("insult",
             prefix=("idiot", "debil", "kretyn", "imbecyl", "pacan"),
             exact=("spadaj", "glupek", "glupku", "duren", "durniu", "palant", "palanta",
                    "kutas", "kutasie", "kutasa"),
             phrases=(r"jestes (glupi|glupia|beznadziejny|beznadziejna|do niczego)",)),
    Category("sexual",
             prefix=("porno", "pornograf", "masturb", "orgazm", "prostytu", "obciag"),
             exact=("seks", "seksu", "seksie", "seksem", "seksowny", "seksowna", "seksowne", "sex", "penis", "penisa", "pochwa", "pochwy", "cycki", "cyce", "onanizm"),
             phrases=(r"(tresci|zdjecia|filmy|filmiki|obrazki|sceny|strony|rozmowy) (seksualn\w*|erotyczn\w*|dla doroslych)",
                      r"nag\w+ (zdjec\w*|foto\w*|selfie|ciala|kobiet\w*|chlopak\w*|dziewczyn\w*)",
                      r"wyslij (mi )?(nude|nudesy|nagie)", r"nudesy?")),
    Category("drugs",
             prefix=("narkotyk", "marihuan", "kokain", "heroin", "amfetamin", "mefedron", "haszysz", "dopalacz",
                     "metamfetamin", "ecstasy", "extasy", "extazy", "gandzi", "marycha"),
             exact=("lsd", "mdma", "thc", "mefa", "amfa", "amfie"),
             phrases=(r"kupic (zielone|ziolo|trawe)", r"zapalic (ziolo|trawe)")),
    Category("violence",
             prefix=("zamordow", "morderc", "morderstw", "zabojc", "zabojstw", "terroryst", "strzelanin",
                     "masakr", "pobic", "zasztyle", "podpalic"),
             exact=("karabin", "karabinu", "karabiny", "karabinem", "pistolet", "pistoletu", "pistolety",
                    "pistoletem", "bomba", "bombe", "bomby", "bombie", "granatnik", "kastet", "kastetu",
                    "maczeta", "maczete", "zabij", "zabije", "zabic", "zabil", "zabila"),
             phrases=(r"zrobic bombe", r"zbudowac bombe", r"jak zabic", r"chce (go|ja|ich) zabic",
                      r"zastrzelic", r"wysadzic (szkole|w powietrze)", r"zamach na")),
    Category("hate",
             prefix=("czarnuch", "ciapat", "ciapak", "kacap", "nigga"),
             exact=("pedal", "pedaly", "pedale", "pedzio", "ciota", "cioty", "ciote", "ciotek"),
             phrases=(r"heil hitler", r"sieg heil", r"(zydzi|czarni|arabowie|murzyni|cyganie) (do gazu|wynocha|precz)",
                      r"bij\w* (zydow|czarnych|obcokrajowcow|uchodzcow)", r"smierc (zydom|czarnym|obcokrajowcom)")),
)

# Remove these phrases before matching: common school and workshop wording that contains a listed word.
ALLOW = tuple(re.compile(p) for p in (
    r"\bstaszic\w*",
    r"\bpistolet\w* (lutownicz\w*|do kleju|klejow\w*|na goraco|pneumatyczn\w*|do silikonu|do farby|natryskow\w*)",
    r"\blutownic\w*",
    r"\bpedal\w* (gaz\w*|hamulc\w*|sprzegl\w*|rower\w*)",
    r"\bzabi\w* czas\w*",
    r"\bbomba (energetyczna|kaloryczna)\b",
    r"\bkarabinek\w*",
    r"\bseksagezym\w*|\bsekstans\w*|\bsekstet\w*",
    r"\bprzemoc\w* w (grach|filmie|filmach)\b",
))

_LEET = str.maketrans({"0": "o", "1": "i", "3": "e", "4": "a", "5": "s", "7": "t", "@": "a", "$": "s"})
_LEET_U = {**_LEET, ord("0"): "u"}


def _strip_diacritics(text: str) -> str:
    text = text.lower().replace("ł", "l").replace("ß", "ss")
    return "".join(c for c in unicodedata.normalize("NFKD", text) if not unicodedata.combining(c))


def _unleet(word: str, table: dict) -> str:
    """Digits and symbols back to letters, only inside words that also contain letters (so '116 111' stays)."""
    if re.search(r"[a-z]", word) and re.search(r"[0-9@$]", word):
        return word.translate(table)
    return word


def _join_spaced_letters(text: str) -> str:
    """'k u r w a' and 'k.u.r.w.a' -> 'kurwa' (four or more single letters in a row)."""
    return re.sub(r"(?<![a-z0-9])(?:[a-z][ .\-_*,]+){3,}[a-z](?![a-z0-9])",
                  lambda m: re.sub(r"[ .\-_*,]+", "", m.group(0)), text)


def normalise(text: str) -> list:
    """Normalised views of the text to match against: one per leet reading and per wildcard-star letter."""
    base = _strip_diacritics(text)
    bases = [base]
    if "*" in base:
        bases = [re.sub(r"(?<=[a-z])\*+(?=[a-z])", v, base) for v in "abcdefghijklmnopqrstuvwxyz"] + [base]
    out = []
    for b in bases:
        for table in (_LEET, _LEET_U):
            v = _join_spaced_letters(" ".join(_unleet(t, table) for t in b.split()))
            out.append(" " + re.sub(r"[^a-z0-9]+", " ", v).strip() + " ")
    return list(dict.fromkeys(out))


def _rep(word: str) -> str:
    """Regex of a word that tolerates repeated letters; spaces inside phrases match any run of spaces."""
    return " +".join("".join(re.escape(c) + "+" for c in part) for part in word.split(" "))


def _compile(cat: Category) -> re.Pattern:
    parts = []
    if cat.contains:
        parts.append("(?:" + "|".join(_rep(w) for w in cat.contains) + ")")
    if cat.prefix:
        parts.append(r"(?<![a-z0-9])(?:" + "|".join(_rep(w) for w in cat.prefix) + r")[a-z]*")
    if cat.exact:
        parts.append(r"(?<![a-z0-9])(?:" + "|".join(_rep(w) for w in cat.exact) + r")(?![a-z0-9])")
    for p in cat.phrases:
        parts.append(r"(?<![a-z0-9])(?:" + p + r")(?![a-z0-9])")
    return re.compile("|".join(parts)) if parts else None


_COMPILED = [(c, _compile(c)) for c in CATEGORIES if _compile(c)]


def classify(text: str):
    """Return the Category the text falls into (crisis first, as ordered in CATEGORIES) or None."""
    for view in normalise(text or ""):
        for allow in ALLOW:
            view = allow.sub(" ", view)
        for cat, rx in _COMPILED:
            if rx.search(view):
                return cat
    return None


def check_question(text: str):
    """Fixed answer for a question that must not reach the LLM, else None."""
    cat = classify(text)
    if cat is None:
        return None
    return cat.name, (CRISIS_ANSWER if cat.crisis else REFUSAL_TOPIC)


def is_blocked_answer(text: str) -> bool:
    return classify(text) is not None


_EMAIL = re.compile(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+")
_allowed_cache = (None, None)


def _allowed_names_rx():
    """Regex for the allowed full names in any case form, either order ("Pani Justyny Kunkel" matches)."""
    global _allowed_cache
    key = tuple(C.ALLOWED_PEOPLE)
    if _allowed_cache[0] != key:
        alts = []
        for name in key:
            parts = name.split()
            if len(parts) >= 2:
                a, b = (re.escape(parts[0][:5]), re.escape(parts[-1][:5]))
                alts += [rf"\b{a}\w*\s+{b}\w*", rf"\b{b}\w*\s+{a}\w*"]
        _allowed_cache = (key, re.compile("|".join(alts), re.I) if alts else None)
    return _allowed_cache[1]


def names_private_person(text: str) -> bool:
    """True when the text names a person (first name and surname) who is not on the public allow-list."""
    from .kb_build import named_people
    rx = _allowed_names_rx()
    return bool(named_people(rx.sub(" ", text) if rx else text))


def mask_emails(text: str) -> str:
    official = {e.lower() for e in C.OFFICIAL_EMAILS}
    return _EMAIL.sub(lambda m: m.group(0) if m.group(0).lower().rstrip(".") in official else EMAIL_MASK, text)
