"""Numbers in an answer as values: digits and Polish number words, so both can be checked against the sources."""
import re

_NUM = re.compile(r"\d+(?:[.,:]\d+)*")
_THOUSANDS = re.compile(r"(?<=\d) (?=\d{3}(?!\d))")

_WORDS = {
    0: "zero",
    1: "jeden jedna jedno jednego jednej jednemu jednym",
    2: "dwa dwie dwóch dwu dwoma dwom",
    3: "trzy trzech trzem trzema",
    4: "cztery czterech czterem czterema",
    5: "pięć pięciu",
    6: "sześć sześciu",
    7: "siedem siedmiu",
    8: "osiem ośmiu",
    9: "dziewięć dziewięciu",
    10: "dziesięć dziesięciu",
    11: "jedenaście jedenastu",
    12: "dwanaście dwunastu",
    13: "trzynaście trzynastu",
    14: "czternaście czternastu",
    15: "piętnaście piętnastu",
    16: "szesnaście szesnastu",
    17: "siedemnaście siedemnastu",
    18: "osiemnaście osiemnastu",
    19: "dziewiętnaście dziewiętnastu",
    20: "dwadzieścia dwudziestu",
    30: "trzydzieści trzydziestu",
    40: "czterdzieści czterdziestu",
    50: "pięćdziesiąt pięćdziesięciu",
    60: "sześćdziesiąt sześćdziesięciu",
    70: "siedemdziesiąt siedemdziesięciu",
    80: "osiemdziesiąt osiemdziesięciu",
    90: "dziewięćdziesiąt dziewięćdziesięciu",
    100: "sto stu",
    200: "dwieście dwustu",
    300: "trzysta trzystu",
    400: "czterysta czterystu",
    500: "pięćset pięciuset",
    600: "sześćset sześciuset",
    700: "siedemset siedmiuset",
    800: "osiemset ośmiuset",
    900: "dziewięćset dziewięciuset",
    1000: "tysiąc tysiące tysięcy tysiąca tysiącem",
}
# Ordinals from "fourth" up; "pierwszy", "drugi" and "trzeci" are ordinary words ("w pierwszej kolejności").
_ORDINALS = {
    4: "czwart", 5: "piąt", 6: "szóst", 7: "siódm", 8: "ósm", 9: "dziewiąt", 10: "dziesiąt", 11: "jedenast",
    12: "dwunast", 13: "trzynast", 14: "czternast", 15: "piętnast", 16: "szesnast", 17: "siedemnast",
    18: "osiemnast", 19: "dziewiętnast", 20: "dwudziest", 30: "trzydziest", 40: "czterdziest",
    50: "pięćdziesiąt", 60: "sześćdziesiąt", 100: "setn", 1000: "tysięczn",
}
_VALUE = {w: v for v, forms in _WORDS.items() for w in forms.split()}
_ORD_RX = re.compile("^(" + "|".join(sorted(_ORDINALS.values(), key=len, reverse=True)) + r")(y|a|e|ego|ej|emu|ym|ymi|ych|ą)$")
_ORD_VALUE = {stem: v for v, stem in _ORDINALS.items()}
_SINGLE_ONE = {"jeden", "jedna", "jedno", "jednego", "jednej", "jednemu", "jednym"}


def _word_value(token: str):
    """Value of one number word (cardinal or ordinal) or None."""
    if token in _VALUE:
        return _VALUE[token]
    m = _ORD_RX.match(token)
    if m:
        return _ORD_VALUE[m.group(1)]
    return None


def number_words(text: str) -> set:
    """Values (as strings) of number words in the text; consecutive words are combined ("dwadzieścia pięć" = 25).

    A lone "jeden/jedna/jedno" is skipped: it is an article-like word ("jeden z kierunków").
    """
    tokens = re.findall(r"[^\W\d_]+|[,.;:!?()]", text.lower())
    out, run = set(), []

    def flush():
        if not run:
            return
        if len(run) == 1 and run[0][0] in _SINGLE_ONE:
            return
        total = cur = 0
        for _, v in run:
            if v == 1000:
                total += (cur or 1) * 1000
                cur = 0
            else:
                cur += v
        out.add(str(total + cur))

    for t in tokens:
        v = _word_value(t)
        if v is None:
            flush()
            run = []
        else:
            run.append((t, v))
    flush()
    return out


def digit_numbers(text: str, join_thousands: bool = True) -> list:
    return _NUM.findall(_THOUSANDS.sub("", text) if join_thousands else text)


def ungrounded_numbers(answer: str, source: str) -> list:
    """Numbers (digits or words) of the answer that the source does not contain.

    "1 500" is read both as 1500 and as 1 and 500 (phone numbers are written in groups); an answer passes the digit
    check when either reading is found in the source. A number word may also match one part of a source figure
    ("ósma" and "8:30"), a digit figure must match whole.
    """
    digits = set()
    for n in digit_numbers(source) + digit_numbers(source, join_thousands=False):
        digits |= {n, n.replace(",", ".")}
    parts = {p for n in digits for p in re.split(r"[.,:]", n)}

    words = number_words(source)
    known = digits | words

    def missing(nums):
        return [n for n in nums if n not in known and n.replace(",", ".") not in known]

    joined, split = missing(digit_numbers(answer)), missing(digit_numbers(answer, join_thousands=False))
    bad = joined if joined and split else []
    bad += [n for n in number_words(answer) if n not in known | parts]
    return bad
