import zipfile

from zse import kb_build


def test_odt_text_should_keep_paragraphs(tmp_path):
    odt = tmp_path / "plan.odt"
    content = ('<?xml version="1.0"?><office:document-content><office:body><office:text>'
               '<text:h>Dzień otwarty</text:h><text:p>Zapraszamy w marcu.</text:p>'
               '<text:p>Sala <text:span>gimnastyczna</text:span></text:p></office:text></office:body>'
               '</office:document-content>')
    with zipfile.ZipFile(odt, "w") as z:
        z.writestr("content.xml", content)
    text = kb_build._doc_text(odt)
    assert text.splitlines()[:3] == ["Dzień otwarty", "Zapraszamy w marcu.", "Sala gimnastyczna"]


def test_unknown_or_broken_document_should_give_empty_text(tmp_path):
    bad = tmp_path / "broken.odt"
    bad.write_bytes(b"not a zip")
    assert kb_build._doc_text(bad) == ""


def test_name_list_lines_should_be_removed():
    text = "Lista uczestników\n1. Kowalski Jan\n2 Nowak Anna Maria\nSpotkanie o 12:00 w auli."
    cleaned = kb_build.NAME_LINE.sub("", text)
    assert "Kowalski" not in cleaned and "Nowak" not in cleaned
    assert "Spotkanie o 12:00 w auli." in cleaned


def test_count_people_should_find_names_in_both_orders():
    text = ("Do projektu zakwalifikowali się: Chlebicz Adrian, Czacherski Krzysztof, Ilski Marcin, "
            "Klimczak Jakub oraz Anna Kowalska.")
    assert kb_build.count_people(text) == 5


def test_count_people_should_ignore_names_of_things():
    text = ("Dzień Patrona obchodzimy w listopadzie. Rada Pedagogiczna, Samorząd Uczniowski i Stanisław Staszic "
            "to ważne nazwy w Zespole Szkół Elektronicznych w Zduńskiej Woli.")
    assert kb_build.count_people(text) == 1
