"""A fake Claude API with made-up answers, to operate the coach, meals and labels without a key or
costs.

Run it:              nix run nixpkgs#python3 -- tools/fake-claude.py [port]
Point the app at it: HUGIN_CLAUDE_HOST=http://10.0.2.2:8098/v1 just run, and `just run` to go back.
                     A release build ignores it. `just ask` reaches it at http://localhost:8098/v1.
Keys:                whatever starts with "good" is accepted.
Change how it acts:  curl localhost:8098/mode/<modes joined with +>, until the next change:
                     ok (a short answer), long (200 words), lookup (asks for last October first),
                     propose (a line to add), replace (the first line of the page about the user),
                     wrong (a line that replaces none, corrected when Hugin sends it back),
                     less (a card: 4 h this week), week (a card: other hours next week),
                     move (two workouts of the weeks ahead change places),
                     date (a new race), goal (hold the weight, or lose some if it is held),
                     many (a card of eight changes, with a new typical week and a workout less),
                     broken (a card for a week that is over, a good one when Hugin sends it back),
                     grow (an answer after which the conversation is long),
                     refuse, cutoff, schema and empty (an unusable answer, each asked for twice),
                     retention (Opus is not allowed, Sonnet is), reject (401), credit, model (404),
                     429, 500, slow (20 s for each answer), slow:<seconds>
                     none (no food or table on the photo)
After `just clock`:  curl localhost:8098/today/<YYYY-MM-DD>, to give it the same day
It prints every request without its key and content. A meal is always spaghetti, a label muesli.
"""

import json
import re
import sys
import time
from datetime import date, datetime, timedelta
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PAGE = "# Page about the person\n"
SHORT = "Take it easy today. You slept 5 h 05, and your HRV of 38 ms is below your normal 45 to 62."
LESS = "Keep the hard run, it helps you most. The long run gets shorter."
LONG = "\n".join(
    [
        "This is the first sentence of a long answer. The week was solid, but less easy than those before.",
        "- " + "Volume: 3 h 27 on foot, 70 % of the target, for Tuesday's run ended after 20 of 50 minutes. " * 3,
        "- " + "Climbing: 255 of 480 m, and the hard run on Thursday has none recorded. " * 4,
        "- " + "Intensity: only 64 % easy instead of 80 %, and the long run was faster than easy too. " * 4,
        "Keep the next long run slower. This is the last sentence.",
    ]
)
ERRORS = {
    "reject": (401, "authentication_error", "invalid x-api-key"),
    "credit": (400, "billing_error", "Your credit balance is too low"),
    "model": (404, "not_found_error", "model"),
    "429": (429, "rate_limit_error", "slow down"),
    "500": (500, "api_error", "Internal server error"),
}
RETENTION = "In order to access this model, your organization or workspace must have data retention enabled."
# What is asked for is told by a name in its schema. The last food is in no table.
MEAL = [
    ("Spaghetti", "gekocht", 280, [155, 5.5, 31, 0.9, 1.8, 0.6, 0.01]),
    ("Tomatensauce", None, 150, [55, 1.5, 7, 2.2, 1.5, 5, 0.8]),
    ("Parmesan", None, 20, [390, 35, 0.1, 28, 0, 0.1, 1.6]),
    ("Dinkelwaffel mit Mohn", None, 40, [380, 11, 60, 10, None, None, None]),
]
VALUES = ["kcal", "protein", "carbs", "fat", "fibre", "sugar", "salt"]
LABEL = {
    "is_table": True, "name": "Nussmüsli", "brand": "Nordhof", "per": "100 g", "serving": "60 g",
    "kj": "1750 kJ", "kcal": "418 kcal", "fat": "15 g", "carbs": "54 g", "sugar": "11 g",
    "fibre": "9,2 g", "protein": "12 g", "salt": "0,05 g", "has_alcohol": False, "has_polyols": False,
}  # fmt: skip
modes = {"ok"}
clock_shift = timedelta(0)


def today():
    return (datetime.now() + clock_shift).date()


def blocks(request):
    for message in request["messages"]:
        if isinstance(message["content"], list):
            yield from message["content"]


def page(request):
    """The lines of the page about the user as they were last sent."""
    texts = [b["text"] for b in blocks(request) if b.get("text", "").startswith(PAGE)]
    return texts[-1].removeprefix(PAGE).splitlines() if texts else []


def is_sent_back(request, part):
    return f"These {part} are wrong" in request["messages"][-1]["content"][-1].get("text", "")


def section(request, heading):
    """The lines of a section as it was last sent."""
    texts = [b["text"] for b in blocks(request) if b.get("text", "").startswith(f"# {heading}\n")]
    return texts[-1].splitlines()[1:] if texts else []


def change(item, action, values, day="", name=""):
    values = [{"field": field, "value": str(value)} for field, value in values.items()]
    return {"item": item, "action": action, "day": str(day), "name": name, "number": 1, "values": values}


def days_ahead(request):
    """The days with a workout in the weeks ahead."""
    days = []
    for line in section(request, "Weeks ahead"):
        if line.startswith("## Week from"):
            monday = datetime.strptime(re.search(r"\d+ \w+ \d+", line)[0], "%d %b %Y").date()
        elif found := re.match(r"- (\w{3}) \d+ \w+ ", line):
            weekday = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].index(found[1])
            days.append(monday + timedelta(weekday))
    return sorted(set(days))


def moved(request):
    """The first two days with a workout change places."""
    one, other = days_ahead(request)[:2]
    return [change("workout", "change", {"day": a}, b) for a, b in [(one, other), (other, one)]]


def many(request):
    """A workout goes, one gets a note and one is new, with a key date and a typical week."""
    gone, noted, fuller = days_ahead(request)[1:4]
    yield change("workout", "delete", {}, gone)
    yield change("workout", "change", {"note": "Only if the knee is fine"}, noted)
    yield change("workout", "add", {"kind": "bike", "minutes": 45}, fuller)
    yield change("key_date", "add", {"kind": "note"}, today() + timedelta(24), "Visit from Ada")
    yield change("typical_workout", "add", {"kind": "run", "minutes": 30, "km": 5}, "Tuesday", "Short")
    yield change("typical_workout", "add", {"kind": "strength", "minutes": 30}, "Thursday", "Short")
    yield change("typical_workout", "add", {"kind": "hike", "long": "true", "minutes": 90, "km": 7}, "Sunday", "Short")


def cards(request):
    """What the answer proposes for the plan and the calorie goal."""
    monday = today() - timedelta(today().weekday())
    shorter = change("week", "change", {"minutes": 200 + int(time.time()) % 100}, monday + timedelta(7))
    if "less" in modes:
        less = change("week", "change", {"minutes": 240, "longest_km": 13}, monday)
        yield {"reason": "Then the week fits into 4 hours.", "changes": [less]}
    if "week" in modes:
        yield {"reason": "You said that you have less time next week.", "changes": [shorter]}
    if "move" in modes:
        yield {"reason": "Then the hard one comes after a rest.", "changes": moved(request)}
    if "date" in modes:
        race = change("key_date", "add", {"kind": "race"}, today() + timedelta(24), "Fun Run")
        yield {"reason": "You want to run this race.", "changes": [race]}
    if "goal" in modes:
        is_held = any("hold the weight" in line for line in section(request, "Weight and calorie goal"))
        goal = change("calorie_goal", "change", {"weekly_percent": -0.25 if is_held else 0})
        yield {"reason": "Your training needs the energy.", "changes": [goal]}
    if "many" in modes:
        yield {"reason": "You asked for easier weeks until the race.", "changes": [shorter, *many(request)]}
    if "broken" in modes:
        over = change("week", "change", {"minutes": 60}, monday - timedelta(7))
        fixed = is_sent_back(request, "cards")
        yield {"reason": "It was too much.", "changes": [shorter if fixed else over]}


def lines(request):
    """What the answer proposes for the page about the user."""
    now = time.strftime("%T")
    if "propose" in modes:
        yield {"line": f"Likes to run early in the morning ({now}).", "replaces": None}
    if "replace" in modes:
        yield {"line": f"The knee is fine again ({now}).", "replaces": page(request)[0]}
    if "wrong" in modes:
        replaces = None if is_sent_back(request, "page_lines") else "No such line"
        yield {"line": f"Likes hills ({now}).", "replaces": replaces}


def photo_answer(request):
    """The foods of a meal or the values of a label, None for the coach."""
    schema = json.dumps(request)
    if '"per_100_g"' in schema:
        foods = [] if "none" in modes else MEAL
        return {
            "foods": [
                {"food": food, "how": how, "grams": grams, "per_100_g": dict(zip(VALUES, values)), "has_alcohol": False}
                for food, how, grams, values in foods
            ]
        }
    if '"is_table"' in schema:
        return LABEL | {"is_table": "none" not in modes}
    return None


def answer(request):
    """How the message ends, and its content."""
    if "refuse" in modes:
        return "refusal", []
    if "cutoff" in modes:
        return "max_tokens", [{"type": "text", "text": "This is cut o"}]
    if "schema" in modes:
        return "schema_enforcement_failed", []
    if "empty" not in modes and (read := photo_answer(request)):
        return "end_turn", [{"type": "text", "text": json.dumps(read)}]
    if "empty" in modes or "tools" not in request:
        return "end_turn", []
    is_looked_up = request["messages"][-1]["content"][0]["type"] == "tool_result"
    if "lookup" in modes and not is_looked_up:
        year = today().year - (today().month < 11)
        period = {"from": f"{year}-10-01", "to": f"{year}-10-31"}
        return "tool_use", [{"type": "tool_use", "id": "call", "name": "look_up_period", "input": period}]
    said = {
        "answer": LONG if "long" in modes else LESS if "less" in modes else SHORT,
        "cards": list(cards(request)),
        "page_lines": list(lines(request)),
    }
    return "end_turn", [
        {"type": "thinking", "thinking": "", "signature": "x" * (200_000 if "grow" in modes else 100)},
        {"type": "text", "text": json.dumps(said)},
    ]


class Claude(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path.startswith("/mode/"):
            modes.clear()
            modes.update(self.path.removeprefix("/mode/").split("+"))
            return self.reply(200, {})
        if self.path.startswith("/today/"):
            global clock_shift
            clock_shift = date.fromisoformat(self.path.removeprefix("/today/")) - date.today()
            return self.reply(200, {})
        if not self.is_refused(self.path):
            self.reply(200, {"type": "model"})

    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        print("arrived", flush=True)
        for mode in modes:
            if mode.startswith("slow"):
                time.sleep(int(mode.partition(":")[2] or 20))
        if self.is_refused(request["model"]):
            return
        reason, content = answer(request)
        usage = {"input_tokens": 200, "cache_creation_input_tokens": 9000, "output_tokens": 400}
        self.reply(200, {"type": "message", "stop_reason": reason, "content": content, "usage": usage})

    def is_refused(self, model):
        if not self.headers.get("x-api-key", "").startswith("good"):
            error = ERRORS["reject"]
        elif "retention" in modes and "opus" in model:
            error = 400, "invalid_request_error", RETENTION
        else:
            error = next((ERRORS[mode] for mode in modes if mode in ERRORS), None)
        if error:
            status, kind, message = error
            self.reply(status, {"type": "error", "error": {"type": kind, "message": message}})
        return error is not None

    def reply(self, status, body):
        body = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
        print(time.strftime("%T"), status, self.command, self.path, flush=True)

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8098
    # The emulator reaches the host's loopback at 10.0.2.2.
    ThreadingHTTPServer(("127.0.0.1", port), Claude).serve_forever()
