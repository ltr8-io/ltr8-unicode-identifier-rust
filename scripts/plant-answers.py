"""Plants one wrong answer of each member a case can state, or a fault of layout, in a copy of the
hub's suite, and prints the id of each case it changed, or the name of the file, one a line.

Each wrong answer is planted in a case that the reader runs and that nothing else would refuse: the
answer is changed in one place. A case with a list anywhere in it states a lone surrogate, which the
port declares that it lacks, and is not taken. A line may be followed by a tab and the words that
the reader's failure has to hold.

usage: plant-answers.py answers|layout HUB_CASES_DIR OUT_DIR [LTR8CASES_PY]
"""

import json
import shutil
import sys
from pathlib import Path

REASONS = [
    "EMPTY", "NOT_NORMALIZED", "NOT_START_CHARACTER", "JOINER_OUT_OF_CONTEXT",
    "MEDIAL_AFTER_MEDIAL", "NOT_IDENTIFIER_CHARACTER", "MEDIAL_AT_END",
]  # fmt: skip


def load(directory: Path):
    return [(p, json.loads(p.read_text(encoding="ascii"))) for p in sorted(directory.glob("*.json"))]


def has_array(value) -> bool:
    if isinstance(value, list):
        return True
    if isinstance(value, dict):
        return any(has_array(v) for v in value.values())
    return False


def runs(case) -> bool:
    """Whether the reader runs the case: it is none that the port declares it lacks."""
    return not has_array(case)


def answers(loaded, tools):
    taken: set[str] = set()
    touched: set[Path] = set()
    planted: list[str] = []

    def plant(label, fits, mutate, words=None):
        for path, data in loaded:
            for case in data["cases"]:
                if case["id"] not in taken and runs(case) and fits(case):
                    mutate(case)
                    taken.add(case["id"])
                    touched.add(path)
                    planted.append(case["id"] + (f"\t{words}" if words else ""))
                    return case
        raise SystemExit(f"no case to plant: {label}")

    plain = lambda c: not c.get("options")
    text = lambda c: "input" in c
    octets = lambda c: "octets" in c
    accepted = lambda c: "accepted" in c
    refusal = lambda c: isinstance(c.get("refused"), dict)
    # A reason of syntax, and one of a limit: a limit has no value and its index is not a place
    # that a rule refuses at.
    limits = ("INPUT_LENGTH", "MARKS_IN_A_ROW")
    reason = lambda c: (refusal(c) and "reason" in c["refused"]
                        and c["refused"]["reason"] not in limits)
    limit = lambda c: refusal(c) and c["refused"].get("reason") == "INPUT_LENGTH"
    marks = lambda c: refusal(c) and c["refused"].get("reason") == "MARKS_IN_A_ROW"
    valued = lambda c: reason(c) and "value" in c["refused"]
    constraint = lambda c: refusal(c) and "constraint" in c["refused"]
    is_options = lambda c: refusal(c) and c["refused"].get("options") is True

    def code_point_index_differs(c):
        """The index counts code points, and the bytes before it are more."""
        if not reason(c) or "input" not in c:
            return False
        shown = c["refused"].get("value", c["input"])
        index = c["refused"]["index"]
        return len(shown[:index].encode("utf-8")) != index

    def to_bytes(c):
        shown = c["refused"].get("value", c["input"])
        c["refused"]["index"] = len(shown[: c["refused"]["index"]].encode("utf-8"))

    # The value read.
    plant("accepted", lambda c: text(c) and plain(c) and accepted(c),
          lambda c: c.update(accepted=c["accepted"] + "x"))
    plant("accepted, shorter", lambda c: text(c) and plain(c) and accepted(c) and len(c["accepted"]) > 1,
          lambda c: c.update(accepted=c["accepted"][:-1]))
    plant("accepted, changed by its form", lambda c: text(c) and c.get("options") and accepted(c)
          and c["accepted"] != c["input"],
          lambda c: c.update(accepted=c["input"]))
    plant("the text asked, of a case that is accepted", lambda c: text(c) and plain(c) and accepted(c),
          lambda c: c.update(input=c["input"] + "-"))
    # The verdict, each way.
    plant("accepted said to be refused", lambda c: text(c) and accepted(c),
          lambda c: (c.pop("accepted"), c.update(refused={"reason": "EMPTY", "index": 0})))
    plant("refused said to be accepted", lambda c: text(c) and reason(c) and not valued(c),
          lambda c: (c.pop("refused"), c.update(accepted=c["input"])))
    plant("a reason said to be a constraint", lambda c: text(c) and reason(c),
          lambda c: c.update(refused={"constraint": "max_length"}))
    plant("a constraint said to be a reason", lambda c: text(c) and constraint(c),
          lambda c: c.update(refused={"reason": "EMPTY", "index": 0}))
    plant("octets refused said to be accepted", lambda c: octets(c) and reason(c),
          lambda c: (c.pop("refused"), c.update(accepted="a")))
    plant("a limit said to be accepted", lambda c: text(c) and limit(c),
          lambda c: (c.pop("refused"), c.update(accepted="a")))
    plant("a limit said to be a constraint", lambda c: text(c) and limit(c),
          lambda c: c.update(refused={"constraint": "max_length"}))
    plant("a limit said to be a rule of syntax", lambda c: text(c) and limit(c),
          lambda c: c["refused"].update(reason="NOT_START_CHARACTER", index=0))
    plant("a limit of octets said to be a rule of syntax", lambda c: octets(c) and limit(c),
          lambda c: c["refused"].update(reason="NOT_IDENTIFIER_CHARACTER"))
    plant("the limit of a text, one index on", lambda c: text(c) and limit(c),
          lambda c: c["refused"].update(index=c["refused"]["index"] + 1))
    plant("the limit of a text, one index before", lambda c: text(c) and limit(c),
          lambda c: c["refused"].update(index=c["refused"]["index"] - 1))
    plant("the limit of octets, one index on", lambda c: octets(c) and limit(c),
          lambda c: c["refused"].update(index=c["refused"]["index"] + 1))
    plant("the limit of octets, one index before", lambda c: octets(c) and limit(c),
          lambda c: c["refused"].update(index=c["refused"]["index"] - 1))
    # The limit on marks in a row, which is a limit of its own and no rule of syntax.
    plant("marks in a row said to be accepted", lambda c: text(c) and marks(c),
          lambda c: (c.pop("refused"), c.update(accepted="a")))
    plant("marks in a row said to be a constraint", lambda c: text(c) and marks(c),
          lambda c: c.update(refused={"constraint": "max_length"}))
    plant("marks in a row said to be a rule of syntax", lambda c: text(c) and marks(c),
          lambda c: c["refused"].update(reason="NOT_START_CHARACTER"))
    plant("marks in a row said to be the input ceiling", lambda c: text(c) and marks(c),
          lambda c: c["refused"].update(reason="INPUT_LENGTH"))
    plant("marks in a row, one index on", lambda c: text(c) and marks(c),
          lambda c: c["refused"].update(index=c["refused"]["index"] + 1))
    plant("marks in a row, one index before", lambda c: text(c) and marks(c) and c["refused"]["index"] > 0,
          lambda c: c["refused"].update(index=c["refused"]["index"] - 1))
    plant("marks in a row, an index of bytes where a code point is meant",
          lambda c: text(c) and marks(c) and len(c["input"][: c["refused"]["index"]].encode("utf-8")) != c["refused"]["index"],
          lambda c: c["refused"].update(index=len(c["input"][: c["refused"]["index"]].encode("utf-8"))))
    plant("an input ceiling said to be marks in a row", lambda c: text(c) and limit(c),
          lambda c: c["refused"].update(reason="MARKS_IN_A_ROW"))
    plant("a read said to be refused for its marks", lambda c: text(c) and plain(c) and accepted(c),
          lambda c: (c.pop("accepted"), c.update(refused={"reason": "MARKS_IN_A_ROW", "index": 0})))
    # The reason, of a text, of a text with a value, and of octets.
    def other(case):
        now = case["refused"]["reason"]
        case["refused"]["reason"] = next(r for r in REASONS if r != now)

    plant("reason", lambda c: text(c) and plain(c) and reason(c) and not valued(c), other)
    plant("reason with a value", valued, other)
    plant("reason of octets", lambda c: octets(c) and reason(c), other)
    # The index: one on, one before, one that counts bytes, and each of those past the end.
    plant("index", lambda c: text(c) and plain(c) and reason(c) and not valued(c),
          lambda c: c["refused"].update(index=c["refused"]["index"] + 1))
    plant("index before", lambda c: text(c) and reason(c) and c["refused"]["index"] > 0,
          lambda c: c["refused"].update(index=c["refused"]["index"] - 1))
    plant("index of a value", lambda c: valued(c),
          lambda c: c["refused"].update(index=c["refused"]["index"] + 1))
    plant("index of bytes where a code point is meant", code_point_index_differs, to_bytes)
    plant("index of octets", lambda c: octets(c) and reason(c) and c["refused"]["index"] > 0,
          lambda c: c["refused"].update(index=c["refused"]["index"] - 1))
    plant("index of octets, on", lambda c: octets(c) and reason(c),
          lambda c: c["refused"].update(index=c["refused"]["index"] + 1))
    plant("index past the end of octets", lambda c: octets(c) and reason(c),
          lambda c: c["refused"].update(index=len(c["octets"]) // 2 + 1), "past the end")
    plant("index past the end of a text",
          lambda c: text(c) and reason(c) and not valued(c) and c["refused"]["index"] == len(c["input"]),
          lambda c: c["refused"].update(index=len(c["input"]) + 1), "past the end")
    # The value of a refusal: another, none, and one where there is none.
    plant("value", valued, lambda c: c["refused"].update(value=c["refused"]["value"] + "x"))
    plant("value, shorter", lambda c: valued(c) and len(c["refused"]["value"]) > 1,
          lambda c: c["refused"].update(value=c["refused"]["value"][:-1]))
    plant("value left out", valued, lambda c: c["refused"].pop("value"))
    plant("a value where there is none",
          lambda c: text(c) and reason(c) and not valued(c) and not c.get("options"),
          lambda c: c["refused"].update(value=c["input"] + "x"))
    # The constraint, of a text and of octets.
    other_constraint = lambda c: c["refused"].update(
        constraint="min_length" if c["refused"]["constraint"] == "max_length" else "max_length")
    plant("constraint max", lambda c: text(c) and constraint(c) and c["refused"]["constraint"] == "max_length", other_constraint)
    plant("constraint min", lambda c: text(c) and constraint(c) and c["refused"]["constraint"] == "min_length", other_constraint)
    # The options: that make no parser, said to make one, and the reverse.
    plant("options said to make a parser", is_options,
          lambda c: (c.pop("refused"), c.update(input="a", accepted="a")))
    plant("options that make a parser, said to make none", lambda c: text(c) and accepted(c) and c.get("options"),
          lambda c: (c.pop("accepted"), c.pop("input"), c.update(refused={"options": True})))
    plant("the options of a refusal, taken away", lambda c: reason(c) and text(c) and "medial" in c.get("options", {})
          and c["refused"]["reason"] in ("MEDIAL_AT_END", "MEDIAL_AFTER_MEDIAL"),
          lambda c: c.pop("options"))
    plant("a length option that is changed", lambda c: constraint(c) and "max_length" in c.get("options", {}),
          lambda c: c["options"].update(max_length=c["options"]["max_length"] + 1000))

    for path, data in loaded:
        if path in touched:
            path.write_text(tools.dump_family(data["family"], data["about"], data["cases"]), encoding="ascii")
    return planted


def layout(files):
    notes = []
    one, two = files[0], files[1]
    lines = one.read_text(encoding="ascii").split("\n")
    first = json.loads(lines[1].rstrip(","))
    second = json.loads(lines[2].rstrip(","))
    second["id"] = first["id"]
    lines[2] = json.dumps(second) + ("," if lines[2].endswith(",") else "")
    one.write_text("\n".join(lines), encoding="ascii")
    notes.append(f"{one.name}: {first['id']} appears twice")
    raw = two.read_bytes()
    two.write_bytes(raw.replace(b'"about": "', b'"about": "\xc3\xa9', 1))
    notes.append(f"{two.name}: neither printable ASCII nor a line feed")
    return notes


def main():
    kind, source, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(source, out)
    if kind == "layout":
        notes = layout(sorted(out.glob("*.json")))
    else:
        import importlib.util

        spec = importlib.util.spec_from_file_location("ltr8cases", sys.argv[4])
        tools = importlib.util.module_from_spec(spec)
        sys.modules["ltr8cases"] = tools
        spec.loader.exec_module(tools)
        notes = answers(load(out), tools)
    print("\n".join(notes))


main()
