import json
import re

import pytest

from zse import stats


@pytest.fixture(autouse=True)
def _fresh_stats(tmp_path, monkeypatch):
    monkeypatch.setattr(stats, "STATS_DIR", tmp_path)
    monkeypatch.setattr(stats, "_day", None)
    monkeypatch.setattr(stats, "_c", stats.Counter())
    return tmp_path


def test_should_count_and_persist_to_daily_file(tmp_path):
    stats.count("conversations")
    stats.count("questions_voice", 2)
    stats.count("faq:kierunki")
    files = list(tmp_path.glob("*.json"))
    assert len(files) == 1
    saved = json.loads(files[0].read_text(encoding="utf-8"))
    assert saved == {"conversations": 1, "faq:kierunki": 1, "questions_voice": 2}


def test_summary_should_sort_topics_and_add_up_answers():
    for key, n in (("kierunki", 3), ("erasmus", 5), ("staszic", 1)):
        stats.count(f"faq:{key}", n)
    stats.count("answers_llm", 2)
    stats.count("refusals")
    stats.count("questions_text", 4)
    stats.count("questions_voice", 7)
    day = stats.summary()["day"]
    assert list(day["faq_topics"]) == ["erasmus", "kierunki", "staszic"]
    assert day["answers_faq"] == 9
    assert day["answers_llm"] == 2 and day["refusals"] == 1
    assert day["questions"] == 11


def test_totals_should_include_previous_days(tmp_path):
    (tmp_path / "2026-11-20.json").write_text(json.dumps({"conversations": 40, "faq:staszic": 12}), encoding="utf-8")
    stats.count("conversations", 2)
    s = stats.summary()
    assert s["total"]["conversations"] == 42
    assert s["total"]["faq_topics"]["staszic"] == 12
    assert "2026-11-20" in s["days"]


def test_files_should_never_contain_question_text(tmp_path):
    stats.count("questions_voice")
    stats.count("faq:kierunki")
    for p in tmp_path.glob("*.json"):
        for key, value in json.loads(p.read_text(encoding="utf-8")).items():
            assert re.fullmatch(r"[a-z_]+(:[a-z0-9_]+)?", key), key   # counter names only, no free text
            assert isinstance(value, int)
