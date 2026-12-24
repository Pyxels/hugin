"""A fake Claude API with made-up answers, to operate the coach without a key or costs.

Run it:              nix run nixpkgs#python3 -- tools/fake-claude.py [port]
Point the app at it: sed -i -e 's#https://api.anthropic.com/v1#http://10.0.2.2:8098/v1#' \\
                         -e 's/https_only(true)/https_only(false)/' crates/nutrition/src/claude.rs
                     then `just run`. Never commit that. `git checkout` on the file takes it back,
                     and with it every other change there that is not committed yet.
                     `just fmt` and `just check` fail while it is in place.
Keys:                whatever starts with "good" is accepted.
Change how it acts:  curl localhost:8098/mode/<modes joined with +>, until the next change:
                     ok (a short answer), long (200 words), lookup (asks for last October first),
                     propose (a line to add), replace (the first line of the page about the user),
                     wrong (a line that replaces none, corrected when Hugin sends it back),
                     grow (an answer after which the conversation is long),
                     refuse, cutoff, schema and empty (an unusable answer, each asked for twice),
                     retention (Opus is not allowed, Sonnet is), reject (401), credit, model (404),
                     429, 500, slow (20 s for each answer)
It prints every request without its key and content. Labels and meals get no usable answer.
"""

import json
import sys
import time
from datetime import date
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PAGE = "# Page about the person\n"
SHORT = "Take it easy today. You slept 5 h 05, and your HRV of 38 ms is below your normal 45 to 62."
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
modes = {"ok"}


def blocks(request):
    for message in request["messages"]:
        if isinstance(message["content"], list):
            yield from message["content"]


def page(request):
    """The lines of the page about the user as they were last sent."""
    texts = [b["text"] for b in blocks(request) if b.get("text", "").startswith(PAGE)]
    return texts[-1].removeprefix(PAGE).splitlines() if texts else []


def lines(request):
    """What the answer proposes for the page about the user."""
    now = time.strftime("%T")
    if "propose" in modes:
        yield {"line": f"Likes to run early in the morning ({now}).", "replaces": None}
    if "replace" in modes:
        yield {"line": f"The knee is fine again ({now}).", "replaces": page(request)[0]}
    if "wrong" in modes:
        is_sent_back = "page_lines are wrong" in request["messages"][-1]["content"][-1].get("text", "")
        replaces = None if is_sent_back else "No such line"
        yield {"line": f"Likes hills ({now}).", "replaces": replaces}


def answer(request):
    """How the message ends, and its content."""
    if "refuse" in modes:
        return "refusal", []
    if "cutoff" in modes:
        return "max_tokens", [{"type": "text", "text": "This is cut o"}]
    if "schema" in modes:
        return "schema_enforcement_failed", []
    if "empty" in modes or "tools" not in request:
        return "end_turn", []
    is_looked_up = request["messages"][-1]["content"][0]["type"] == "tool_result"
    if "lookup" in modes and not is_looked_up:
        year = date.today().year - (date.today().month < 11)
        period = {"from": f"{year}-10-01", "to": f"{year}-10-31"}
        return "tool_use", [{"type": "tool_use", "id": "call", "name": "look_up_period", "input": period}]
    said = {"answer": LONG if "long" in modes else SHORT, "page_lines": list(lines(request))}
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
        if not self.is_refused(self.path):
            self.reply(200, {"type": "model"})

    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if "slow" in modes:
            time.sleep(20)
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
