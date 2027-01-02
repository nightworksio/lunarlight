"""A runner of the shared vectors, written as a project outside this
repository would write one: from vectors/README.md and the shapes at the
head of crates/lunarlight-backoff/tests/vectors.rs alone, in Python's
standard library, with an implementation of `backoff` of its own.

    python3 .github/scripts/vector_runner.py <vectors directory> backoff [<part>...]

It reads every case below vectors/backoff/ (or below each part), answers
each with the code below, and writes one line of JSON for each, as
schemas/vector-result.schema.json says. Its exit status is 0 when every
case passed, 1 when one failed or there was none, and 2 when it could not
run. `problems` is what reads such a report, as lunarlight-check does.

test_vector_runner.py runs it over vectors/backoff/ and over broken copies
of it (the scripts job runs that), so the contract is shown to be enough to
write a runner from, and a case this runner cannot answer fails there."""
import json
import os
import pathlib
import sys

# The keys of a vector, all required, and no other.
ENVELOPE = {"component", "case", "input", "expect"}
# The components whose texts have a seam, `<>`, that is taken out first.
SEAMED = {"oauth", "openid", "redact", "webhook"}
# The outcomes of a case.
OUTCOMES = {"pass", "fail"}


class Refused(Exception):
    """The component refuses its input, for the kind it names, and names the
    places the refusal is about, each under the key its shape gives."""

    def __init__(self, kind: str, **places):
        super().__init__(kind)
        self.kind = kind
        self.places = places


class Unrunnable(Exception):
    """The case cannot be run: it is not in the format, or of a kind or with
    a key this runner does not know."""


def cases(directory: pathlib.Path) -> list[tuple[str, pathlib.Path]]:
    """Every case below `directory`, by its name, read from the directory as
    it is. A name that begins with `.` is passed over, and so is all below a
    directory whose name does."""
    if not directory.is_dir():
        raise OSError(f"{directory} is no directory")
    found = []
    for at, directories, files in os.walk(directory, onerror=raise_it):
        directories[:] = [name for name in directories if not name.startswith(".")]
        for name in files:
            if name.endswith(".json") and not name.startswith("."):
                path = pathlib.Path(at, name)
                case = path.relative_to(directory).with_suffix("").as_posix()
                found.append((case, path))
    return sorted(found)


def raise_it(error: OSError) -> None:
    raise error


def unseamed(value):
    """`value` with every `<>` taken out of its texts, keys included."""
    if isinstance(value, str):
        return value.replace("<>", "")
    if isinstance(value, list):
        return [unseamed(item) for item in value]
    if isinstance(value, dict):
        return {unseamed(key): unseamed(item) for key, item in value.items()}
    return value


def refuse_constant(name: str):
    raise ValueError(f"{name} is not JSON")


def read(path: pathlib.Path, component: str, case: str):
    """The input and the expectation of the vector at `path`, held to the
    format."""
    try:
        text = path.read_bytes().decode("utf-8")
        if text.startswith("﻿"):
            raise ValueError("it begins with a byte order mark")
        vector = json.loads(text, parse_constant=refuse_constant)
    except ValueError as error:
        raise Unrunnable(f"not a vector: {error}") from error
    if not isinstance(vector, dict) or set(vector) != ENVELOPE:
        raise Unrunnable("not a vector: it holds other keys than component, case, input and expect")
    if vector["component"] != component or vector["case"] != case:
        raise Unrunnable(f"names {vector['component']}/{vector['case']}, and is {component}/{case}")
    expect = vector["expect"]
    if not expected(expect):
        raise Unrunnable("its expect is neither ok nor an error with the places it names")
    if component in SEAMED:
        return unseamed(vector["input"]), unseamed(expect)
    return vector["input"], expect


def snake_case(text) -> bool:
    return isinstance(text, str) and text != "" and all(
        character in "abcdefghijklmnopqrstuvwxyz0123456789_" for character in text
    )


def expected(expect) -> bool:
    """Whether `expect` is `{"ok": <answer>}` alone, or an error's kind in
    snake_case beside the places it names, each a word or a whole number
    under a snake_case key."""
    if not isinstance(expect, dict):
        return False
    if "ok" in expect:
        return len(expect) == 1
    places = [value for key, value in expect.items() if key != "error"]
    return (
        snake_case(expect.get("error"))
        and all(snake_case(key) for key in expect)
        and all(
            (isinstance(value, str) and value != "")
            or (isinstance(value, int) and not isinstance(value, bool) and value >= 0)
            for value in places
        )
    )


def same(expected, answered) -> bool:
    """Whether two JSON values are equal as vectors/README.md compares them:
    objects by their keys in any order, lists in order, texts by their code
    points, and numbers by their value as doubles. A boolean is no number."""
    if isinstance(expected, bool) or isinstance(answered, bool):
        return type(expected) is type(answered) and expected == answered
    if isinstance(expected, (int, float)) and isinstance(answered, (int, float)):
        return float(expected) == float(answered)
    if isinstance(expected, dict) and isinstance(answered, dict):
        return expected.keys() == answered.keys() and all(
            same(item, answered[key]) for key, item in expected.items()
        )
    if isinstance(expected, list) and isinstance(answered, list):
        return len(expected) == len(answered) and all(map(same, expected, answered))
    return type(expected) is type(answered) and expected == answered


# The component this runner implements: `backoff`, from the shapes at the
# head of its Rust runner. Every wait is in whole milliseconds, every draw
# from 0 to 65535, and each division is rounded down.

DRAWS = 65536


def fields(given, *names: str) -> list:
    """The values of `names` in the object `given`, which holds them and
    nothing else: a key this runner does not read fails the case."""
    if not isinstance(given, dict) or set(given) != set(names):
        raise Unrunnable(f"the input is not an object of {', '.join(names)}")
    return [given[name] for name in names]


def whole(value) -> int:
    if isinstance(value, bool) or not isinstance(value, int) or value < 0:
        raise Unrunnable(f"{value!r} is no whole number")
    return value


def wait(given) -> dict:
    first, longest, jitter, failures, draw = fields(
        given, "first_ms", "longest_ms", "jitter", "failures", "draw"
    )
    first, longest, failures = whole(first), whole(longest), whole(failures)
    if not isinstance(jitter, bool):
        raise Unrunnable("jitter is no boolean")
    cap = max(longest, first)
    # Doubling past the cap only grows a number that is then held to it, so
    # the doubling stops once it is there, however many failures there were.
    waited = min(first << min(failures, cap.bit_length() + 1), cap)
    if jitter and draw is not None:
        half = waited // 2
        # A wait of some time is at least a millisecond, however it is moved.
        waited = max(half + half * whole(draw) // DRAWS, min(waited, 1))
    return {"wait_ms": waited}


def jitter(given) -> dict:
    waited, percent, draw = (whole(value) for value in fields(given, "wait_ms", "percent", "draw"))
    if percent > 100:
        raise Refused("out_of_range")
    spread = waited * percent // 100
    # Moved to no later than the latest instant every language counts
    # exactly, and a longer wait never moved longer.
    moved = waited - spread + 2 * spread * draw // DRAWS
    return {"wait_ms": min(moved, max(waited, MOST_INSTANT))}


def share(given) -> dict:
    whole_ms, draw = (whole(value) for value in fields(given, "whole_ms", "draw"))
    return {"wait_ms": whole_ms * draw // DRAWS}


# A breaker: every instant is whole milliseconds since 1970, held to 0 and to
# MOST_INSTANT, and every count and hash 32 bits.

MOST_INSTANT = 2**53 - 1
MOST_COUNT = 2**32 - 1
KEPT = ("failures", "trips", "open_until_ms", "trial_until_ms", "target")


def target_hash(name: str) -> int:
    """The 32-bit FNV-1a hash of `name`'s UTF-8."""
    hashed = 2166136261
    for byte in name.encode("utf-8"):
        hashed = ((hashed ^ byte) * 16777619) & MOST_COUNT
    return hashed


def target(given) -> dict:
    (name,) = fields(given, "name")
    if not isinstance(name, str):
        raise Unrunnable("name is no text")
    return {"hash": target_hash(name)}


def kept_breaker(value) -> dict:
    """The breaker `value` keeps, refused as unreadable where it is none: an
    object of the five keys, the last three of which may be null or left out."""
    if not isinstance(value, dict) or not set(value) <= set(KEPT):
        raise Refused("unreadable")
    breaker = {}
    for key, most in zip(KEPT, (MOST_COUNT, MOST_COUNT, MOST_INSTANT, MOST_INSTANT, MOST_COUNT)):
        number = value.get(key)
        if number is None and key not in ("failures", "trips"):
            breaker[key] = None
            continue
        if isinstance(number, bool) or not isinstance(number, int) or not 0 <= number <= most:
            raise Refused("unreadable")
        breaker[key] = number
    return breaker


def kept(given) -> dict:
    (value,) = fields(given, "kept")
    return {"breaker": kept_breaker(value)}


STEP = {"at_ms", "event", "admission", "outcome", "target", "after_ms", "draw"}


class Stepping:
    """A breaker taken through its steps: what it admits, and what an
    admission it settles does to it."""

    def __init__(self, given):
        if not isinstance(given, dict) or not {"trip", "steps"} <= set(given) <= {"trip", "breaker", "steps"}:
            raise Unrunnable("the input is not an object of trip, breaker and steps")
        failures_to_open, first, longest, jittered, trial = fields(
            given["trip"], "failures", "first_ms", "longest_ms", "jitter", "trial_ms"
        )
        self.pause = {"first_ms": whole(first), "longest_ms": whole(longest), "jitter": jittered}
        self.failures_to_open, self.trial = max(whole(failures_to_open), 1), max(whole(trial), 1)
        held = given.get("breaker")
        self.breaker = kept_breaker({"failures": 0, "trips": 0} if held is None else held)

    def paused(self, trips: int, draw) -> int:
        return wait({**self.pause, "failures": trips, "draw": draw})["wait_ms"]

    def opened(self, now: int, pause_ms: int, trial_settled: bool) -> None:
        breaker = self.breaker
        if trial_settled or breaker["open_until_ms"] is None:
            breaker["trial_until_ms"] = None
        self.extended(now, pause_ms)
        breaker["trips"] = min(breaker["trips"] + 1, MOST_COUNT)

    def extended(self, now: int, pause_ms: int) -> None:
        until = min(now + pause_ms, MOST_INSTANT)
        was = self.breaker["open_until_ms"]
        self.breaker["open_until_ms"] = until if was is None else max(was, until)

    def admit(self, now: int) -> tuple:
        """The kind of the admission at `now`, and until when it holds. An
        open breaker past its pause admits one trial, and only one until
        the trial's time is up."""
        breaker = self.breaker
        until = breaker["open_until_ms"]
        if until is None:
            return ("closed", None)
        if now < until:
            return ("open", until)
        if breaker["trial_until_ms"] is not None and now < breaker["trial_until_ms"]:
            return ("trying", breaker["trial_until_ms"])
        breaker["trial_until_ms"] = min(now + self.trial, MOST_INSTANT)
        return ("trial", breaker["trial_until_ms"])

    def settle(self, now: int, step: dict, admission: tuple) -> None:
        """What `step`'s outcome does to the breaker. An admission the
        breaker refused, open or trying, was never sent, so its outcome
        moves nothing."""
        kind, until = admission
        if kind in ("open", "trying"):
            return
        outcome, draw = step.get("outcome"), step.get("draw")
        is_trial = kind == "trial" and self.breaker["trial_until_ms"] == until
        if outcome == "answered":
            self.breaker = kept_breaker({"failures": 0, "trips": 0})
        elif outcome == "untold":
            self.untold(is_trial)
        elif outcome == "throttled":
            self.throttled(now, step, draw, is_trial)
        elif outcome == "failed":
            self.failed(now, step, draw, is_trial)
        else:
            raise Unrunnable(f"{outcome!r} is no outcome")

    def untold(self, is_trial: bool) -> None:
        """What says nothing of the target ends a trial, and no more."""
        if is_trial:
            self.breaker["trial_until_ms"] = None

    def throttled(self, now: int, step: dict, draw, is_trial: bool) -> None:
        """A target that asks for a pause opens the breaker for as long as
        it names, up to the longest one, or for the breaker's own."""
        named = step.get("after_ms")
        if named is not None and whole(named) == 0:
            # It names no time to wait, so it says nothing of when.
            self.untold(is_trial)
            return
        limit = max(self.pause["first_ms"], self.pause["longest_ms"])
        if self.breaker["open_until_ms"] is not None and not is_trial:
            # A late one counts no opening, and extends the pause it
            # is in where it names a later end.
            if named is not None:
                self.extended(now, min(whole(named), limit))
            return
        pause_ms = self.paused(self.breaker["trips"], draw) if named is None else min(whole(named), limit)
        self.opened(now, pause_ms, is_trial)

    def failed(self, now: int, step: dict, draw, is_trial: bool) -> None:
        """A failure counts towards opening, but not while the breaker is
        open outside its trial, and not again for the target it last
        failed for, which only ends a trial."""
        breaker = self.breaker
        about = None if step.get("target") is None else target_hash(step["target"])
        if breaker["open_until_ms"] is not None and not is_trial:
            return
        if about is not None and about == breaker["target"]:
            if is_trial:
                breaker["trial_until_ms"] = None
            return
        breaker["failures"] = min(breaker["failures"] + 1, MOST_COUNT)
        breaker["target"] = about
        if is_trial or breaker["failures"] >= self.failures_to_open:
            self.opened(now, self.paused(breaker["trips"], draw), is_trial)


def stepped(given) -> dict:
    """A breaker taken through its steps."""
    stepping = Stepping(given)
    admissions = {}
    answers = []
    for number, step in enumerate(given["steps"]):
        if not isinstance(step, dict) or not {"at_ms", "event"} <= set(step) <= STEP:
            raise Unrunnable(f"step {number} is not a step")
        now = min(max(step["at_ms"], 0), MOST_INSTANT)
        if step["event"] == "admit":
            admission = stepping.admit(now)
            admissions[number] = admission
            answers.append({"admission": {"kind": admission[0], "until_ms": admission[1]},
                            "breaker": dict(stepping.breaker)})
            continue
        if step["event"] != "settle" or step.get("admission") not in admissions:
            raise Unrunnable(f"step {number} settles no admission")
        stepping.settle(now, step, admissions[step["admission"]])
        answers.append({"breaker": dict(stepping.breaker)})
    return {"steps": answers}


# A token bucket: kept as the one instant it is full again, in whole
# milliseconds since 1970, from 0 to MOST_INSTANT, and paced by a rate of
# one request each `every_ms` with room for `burst`, a burst of none being
# one. The whole bucket, the interval times the burst, is counted exactly,
# as Rust counts it in 128 bits.


def kept_bucket(value) -> dict:
    """The bucket `value` keeps, refused as unreadable where it is none: an
    object of `full_at_ms` alone, a whole number no later than MOST_INSTANT."""
    if not isinstance(value, dict) or set(value) != {"full_at_ms"}:
        raise Refused("unreadable")
    full_at = value["full_at_ms"]
    if isinstance(full_at, bool) or not isinstance(full_at, int) or not 0 <= full_at <= MOST_INSTANT:
        raise Refused("unreadable")
    return {"full_at_ms": full_at}


def kept_bucket_case(given) -> dict:
    (value,) = fields(given, "kept")
    return {"bucket": kept_bucket(value)}


def peeked(every: int, burst: int, full_at: int, now: int, cost: int) -> tuple[dict, int]:
    """What taking `cost` at `now` comes to, and the instant the bucket is
    full at after it where it is taken. A cost the bucket refuses leaves it
    as it was, and one past what it holds when full never goes."""
    held = burst or 1
    if every == 0:
        return {"admitted": True, "remaining": held, "wait_ms": 0, "full_in_ms": 0}, full_at
    whole_ms = every * held
    start = max(full_at, now)
    following = min(start + every * cost, MOST_INSTANT)
    ahead = max(following - now, 0)
    if cost <= held and ahead <= whole_ms:
        remaining = min((whole_ms - ahead) // every, MOST_COUNT)
        return {"admitted": True, "remaining": remaining, "wait_ms": 0, "full_in_ms": ahead}, following
    left = max(whole_ms - (start - now), 0)
    return {
        "admitted": False,
        "remaining": min(left // every, MOST_COUNT),
        "wait_ms": max(ahead - whole_ms, 0) if cost <= held else None,
        "full_in_ms": start - now,
    }, full_at


def turned(every: int, burst: int, full_at: int, now: int) -> tuple[int, int]:
    """How long the next turn from `now` waits, and the instant the bucket is
    full at after it: a cost of one that is always taken."""
    if every == 0:
        return 0, full_at
    following = min(max(full_at, now) + every, MOST_INSTANT)
    return max(following - now - every * (burst or 1), 0), following


def filling(given) -> tuple[int, int, int]:
    """The rate a bucket is paced by, as its interval and its burst, and the
    instant it is full at before its first step: 1970 where none is kept."""
    if not isinstance(given, dict) or not {"rate", "steps"} <= set(given) <= {"rate", "bucket", "steps"}:
        raise Unrunnable("the input is not an object of rate, bucket and steps")
    every, burst = (whole(value) for value in fields(given["rate"], "every_ms", "burst"))
    if burst > MOST_COUNT:
        raise Unrunnable(f"{burst} is no count of 32 bits")
    held = given.get("bucket")
    return every, burst, 0 if held is None else kept_bucket(held)["full_at_ms"]


def taken_at(number: int, step: dict) -> int:
    """The instant step `number`, a take, a peek or a turn, is at. An instant
    before 1970 is 1970 to the bucket."""
    keys = {"take": {"cost"}, "peek": {"cost"}, "turn": set()}.get(step["event"])
    if keys is None or set(step) != {"at_ms", "event", *keys}:
        raise Unrunnable(f"step {number} is not a take, a peek, a turn or a giving back")
    at = step["at_ms"]
    if isinstance(at, bool) or not isinstance(at, int):
        raise Unrunnable(f"step {number}'s at_ms is no whole number")
    return max(at, 0)


def filled(given) -> dict:
    """A bucket taken from, peeked at, given back to and asked for turns,
    step by step."""
    every, burst, full_at = filling(given)
    answers = []
    for number, step in enumerate(given["steps"]):
        if not isinstance(step, dict) or "event" not in step:
            raise Unrunnable(f"step {number} is not a step")
        if step["event"] == "turn":
            wait_ms, full_at = turned(every, burst, full_at, taken_at(number, step))
            answers.append({"turn": {"wait_ms": wait_ms}, "bucket": {"full_at_ms": full_at}})
            continue
        cost = whole(step.get("cost"))
        if step["event"] == "give_back":
            if set(step) != {"event", "cost"}:
                raise Unrunnable(f"step {number} gives back at a time")
            full_at = max(full_at - every * cost, 0)
            answers.append({"bucket": {"full_at_ms": full_at}})
            continue
        taken, after = peeked(every, burst, full_at, taken_at(number, step), cost)
        if step["event"] == "take":
            full_at = after
        answers.append({"taken": taken, "bucket": {"full_at_ms": full_at}})
    return {"steps": answers}


# Every kind this runner answers, by the directory that tells it. Any other
# is refused, never answered as one of these.
KINDS = {
    "backoff": {
        "wait": wait,
        "jitter": jitter,
        "share": share,
        "breaker": stepped,
        "kept": kept,
        "target": target,
        "bucket": filled,
        "kept-bucket": kept_bucket_case,
    }
}


def answer(component: str, case: str, given) -> dict:
    kind = case.split("/", 1)[0]
    answering = KINDS[component].get(kind)
    if answering is None:
        raise Unrunnable(f"{kind}/ is no kind of case this runner knows")
    try:
        return {"ok": answering(given)}
    except Refused as refused:
        # The places are answered beside the kind, so a refusal meets the case
        # only where it names exactly the places the case expects.
        return {"error": refused.kind, **refused.places}


def outcome(component: str, case: str, path: pathlib.Path) -> dict:
    """How one case was answered, as a line of the report."""
    line = {"component": component, "case": case}
    try:
        given, expect = read(path, component, case)
        answered = answer(component, case, given)
    except Unrunnable as why:
        return {**line, "outcome": "fail", "detail": str(why)}
    except Exception as crash:  # A crash fails its case, and the run goes on.
        return {**line, "outcome": "fail", "detail": f"crashed: {crash!r}"}
    if same(expect, answered):
        return {**line, "outcome": "pass"}
    shown = json.dumps(expect, sort_keys=True), json.dumps(answered, sort_keys=True)
    return {**line, "outcome": "fail", "detail": "expected {}, answered {}".format(*shown)}


def directories(vectors: pathlib.Path, component: str, parts: list[str]) -> list[pathlib.Path]:
    """The directories a run reads: the component's, or each part below it."""
    root = vectors / component
    return [root / part for part in parts] if parts else [root]


def run(vectors: pathlib.Path, component: str, parts: list[str], out) -> int:
    """Runs the cases, writes the report to `out`, and gives the exit status."""
    if component not in KINDS:
        print(f"vector_runner: this runner implements {', '.join(KINDS)} alone", file=sys.stderr)
        return 2
    root = vectors / component
    try:
        found = []
        for directory in directories(vectors, component, parts):
            found += [(directory.relative_to(root), case, path) for case, path in cases(directory)]
    except OSError as error:
        print(f"vector_runner: {error}", file=sys.stderr)
        return 2
    failed = 0
    for below, case, path in found:
        name = (below / case).as_posix()
        line = outcome(component, name, path)
        failed += line["outcome"] == "fail"
        out.write(json.dumps(line, ensure_ascii=False) + "\n")
    return 1 if failed or not found else 0


def problems(vectors: pathlib.Path, component: str, parts: list[str], report: str) -> list[str]:
    """What is wrong with a runner's report, as what reads it holds it: every
    line valid against the result schema, the cases it names exactly the
    files below the directories it was handed, each once and at least one,
    and every one passed."""
    found = []
    named = []
    for number, text in enumerate(report.splitlines(), 1):
        try:
            line = json.loads(text, parse_constant=refuse_constant)
        except ValueError:
            found.append(f"line {number} is not JSON")
            continue
        if not valid_line(line):
            found.append(f"line {number} is not a result")
            continue
        if line["component"] != component:
            found.append(f"line {number} is of {line['component']}, and the run of {component}")
        named.append(line["case"])
        if line["outcome"] != "pass":
            found.append(f"{line['case']} failed")
    root = vectors / component
    files = [
        (directory.relative_to(root) / case).as_posix()
        for directory in directories(vectors, component, parts)
        for case, _ in cases(directory)
    ]
    found += [f"{case} is not reported" for case in sorted(set(files) - set(named))]
    found += [f"{case} is no case of the run" for case in sorted(set(named) - set(files))]
    found += [f"{case} is reported more than once" for case in sorted({c for c in named if named.count(c) > 1})]
    if not named:
        found.append("no case was run")
    return found


def valid_line(line) -> bool:
    """Whether `line` holds to schemas/vector-result.schema.json."""
    return (
        isinstance(line, dict)
        and {"component", "case", "outcome"} <= set(line) <= {"component", "case", "outcome", "detail"}
        and all(isinstance(value, str) for value in line.values())
        and line["component"] != ""
        and all(character in "abcdefghijklmnopqrstuvwxyz0123456789-" for character in line["component"])
        and line["case"] != ""
        and line["outcome"] in OUTCOMES
    )


def main(arguments: list[str]) -> int:
    if len(arguments) < 2:
        print("usage: vector_runner.py <vectors directory> <component> [<part>...]", file=sys.stderr)
        return 2
    vectors, component, *parts = arguments
    return run(pathlib.Path(vectors), component, parts, sys.stdout)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
