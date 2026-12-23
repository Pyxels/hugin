"""A fake Garmin server with made-up records, to operate the sync without Garmin.

Run it:              nix run nixpkgs#python3 -- tools/fake-garmin.py
Point the app at it: sed -i -e 's#https://personal.connectapi.garmin.com#http://10.0.2.2:8099#' \\
                         -e 's/https_only(true)/https_only(false)/' crates/garmin/src/client.rs
                     then `just run`. Never commit that. `git checkout` on the file takes it back,
                     and with it every other change there that is not committed yet.
Keys:                whatever starts with "good" is accepted.
Change how it acts:  curl localhost:8099/mode/<modes joined with +>, until the next change:
                     ok, reject (401), 429, 500 (empty, as behind a VPN), nosleep (500 for sleep),
                     slow (8 s for each request), notuploaded (the watch last did yesterday at 17:00)
It prints every request without its key or token.
"""

import json
import time
from datetime import date, datetime, timedelta
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qsl, urlparse

FIRST_DAY = date(2023, 2, 1)
TOKEN = "made.up.token"
PAGE = 20
modes = {"ok"}


def daily(day):
    return {
        "calendarDate": str(day),
        "movement": {"steps": {"value": 5000 + day.toordinal() * 37 % 6000, "goal": 8000}},
        "heartRate": {"restingValue": 50 + day.day % 7},
        "stress": {"avgLevel": 25 + day.day % 9},
        "calories": {"burnedActive": 400, "burnedTotal": 2400},
    }


def sleep(day):
    return {"calendarDate": str(day), "sleepTimeSeconds": 25000 + day.day * 120}


def hrv(day):
    return {"calendarDate": str(day), "lastNightAvg": 60 + day.day % 9}


def activity(day):
    return {
        "activityId": day.toordinal(),
        "activityName": "Run",
        "activityType": {"typeKey": "running"},
        "startTimeLocal": f"{day} 18:00:00",
        "duration": 1800,
    }


def uploaded():
    """When the watch last uploaded."""
    now = datetime.now().replace(second=0, microsecond=0)
    return (now - timedelta(1)).replace(hour=17, minute=0) if "notuploaded" in modes else now


def chronology(day):
    """How far the record of a day goes."""
    end = min(datetime(day.year, day.month, day.day) + timedelta(1), uploaded())
    return {"wellnessChronology": {"endTimestampLocal": f"{end.isoformat()}.0"}}


def answer(path, query):
    """The body for a data request, or None for a path Garmin does not have."""
    if "/hrv/daily/" in path:
        first, last = path.split("/")[-2:]
    else:
        first, last = query["startDate"], query["endDate"]
    first, last = date.fromisoformat(first), date.fromisoformat(last)
    day = max(first, FIRST_DAY)
    last = min(last, uploaded().date())
    if "notuploaded" in modes and "/search/activities" in path:
        last = min(last, uploaded().date() - timedelta(1))  # They start at 18:00.
    days = [day + timedelta(n) for n in range((last - day).days + 1)]
    if "dailysummaries" in path:
        return {"data": [daily(d) | chronology(d) for d in days]}
    if "dailySleepSummariesByDate" in path:
        return {"data": [sleep(d) for d in days]}
    if "/hrv/daily/" in path:
        return {"hrvSummaries": [hrv(d) for d in days]}
    if "/search/activities" in path:
        wednesdays = [activity(d) for d in reversed(days) if d.weekday() == 2]
        start = int(query["start"])
        return wednesdays[start : start + PAGE]
    return None


class Garmin(BaseHTTPRequestHandler):
    def do_GET(self):
        url = urlparse(self.path)
        if url.path.startswith("/mode/"):
            modes.clear()
            modes.update(url.path.removeprefix("/mode/").split("+"))
            return self.reply(200)
        if "slow" in modes:
            time.sleep(8)
        if "429" in modes:
            return self.reply(429)
        if "500" in modes or ("nosleep" in modes and "/sleep/" in url.path):
            return self.reply(500)
        auth = self.headers.get("Authorization", "")
        if url.path.endswith("/personal-api-key/token"):
            accepted = auth.startswith("ApiKey good") and "reject" not in modes
            return self.reply(200, TOKEN) if accepted else self.reply(401)
        if auth != f"Bearer {TOKEN}" or "reject" in modes:
            return self.reply(401)
        body = answer(url.path, dict(parse_qsl(url.query)))
        return self.reply(404) if body is None else self.reply(200, json.dumps(body))

    do_POST = do_GET

    def reply(self, status, body=""):
        self.send_response(status)
        self.send_header("Content-Length", str(len(body.encode())))
        self.end_headers()
        self.wfile.write(body.encode())
        print(time.strftime("%T"), status, self.command, self.path, flush=True)

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    # The emulator reaches the host's loopback at 10.0.2.2.
    ThreadingHTTPServer(("127.0.0.1", 8099), Garmin).serve_forever()
