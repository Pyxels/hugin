"""A fake Garmin server with made-up records, to operate the sync without Garmin.

Run it:              nix run nixpkgs#python3 -- tools/fake-garmin.py [port]
Point the app at it: sed -i -e 's#https://personal.connectapi.garmin.com#http://10.0.2.2:8099#' \\
                         -e 's/https_only(true)/https_only(false)/' crates/garmin/src/client.rs
                     then `just run`. Never commit that. `git checkout` on the file takes it back,
                     and with it every other change there that is not committed yet.
                     `just fmt` and `just check` fail while it is in place.
Keys:                whatever starts with "good" is accepted.
Change how it acts:  curl localhost:8099/mode/<modes joined with +>, until the next change:
                     ok, reject (401), 429, 500 (empty, as behind a VPN), nosleep (500 for sleep),
                     nodaily (500 for the daily summaries),
                     slow (8 s for each request but the sign-in), notuploaded (the watch last did yesterday at 17:00),
                     corrected (1,000 steps on the last four days, their activities take 5 minutes),
                     deleted (no activities on the last four days),
                     short (the records begin two weeks ago)
After `just clock`:  curl localhost:8099/today/<YYYY-MM-DD>, to give it the same day
After a 500, opening the app does not sync for an hour: use the button.
The watch was not worn four days ago, and two days ago there was only a nap.
It prints every request without its key or token.
"""

import calendar
import json
import sys
import time
from datetime import date, datetime, timedelta
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qsl, urlparse

FIRST_DAY = date(2023, 2, 1)
TOKEN = "made.up.token"
PAGE = 20
modes = {"ok"}
clock_shift = timedelta(0)


def today():
    return (datetime.now() + clock_shift).date()


def missing(day, every):
    """Whether Garmin left a value out on this day, which happens to each of them."""
    return day.toordinal() % every == 0


def is_unworn(day):
    return day == today() - timedelta(4)


def steps(day):
    if "corrected" in modes and today() - timedelta(3) <= day <= today():
        return 1000
    return 5000 + day.toordinal() * 37 % 6000


def daily(day):
    n = day.toordinal()
    if is_unworn(day):
        return {
            "calendarDate": str(day),
            "movement": {"steps": {"value": 0, "goal": 8000}, "floorsAscended": {"value": 0}},
            "intensityMinutes": {"moderate": 0, "vigorous": 0, "goal": 150},
            "calories": {"burnedActive": 0, "burnedTotal": 1900},
        }
    record = {
        "calendarDate": str(day),
        "movement": {
            "steps": {"value": steps(day), "goal": 8000},
            "floorsAscended": {"value": 4 + n * 7 % 15},
        },
        "intensityMinutes": {"moderate": n * 11 % 40, "vigorous": n * 3 % 20, "goal": 150},
        "heartRate": {} if missing(day, 11) else {"restingValue": 50 + n * 5 % 7},
        "stress": {"avgLevel": -1 if missing(day, 13) else 25 + n % 9},
        "calories": {"burnedActive": 300 + n * 53 % 500, "burnedTotal": 2400},
    }
    if not missing(day, 17):
        record["bodyBattery"] = {"latestValue": 20 + n * 31 % 30, "maxValue": 45 + n * 31 % 50}
    return record


def sleep(day):
    n = day.toordinal()
    if day == today() - timedelta(2):
        return {"calendarDate": str(day), "sleepTimeSeconds": 0, "napTimeSeconds": 1500}
    deep, light, rem, awake = 4000 + n * 7 % 2000, 14000 + n * 131 % 3000, 5400, 900
    asleep = deep + light + rem
    # The wall clock written as if it were UTC.
    woke = calendar.timegm((day.year, day.month, day.day, 7, n % 60, 0))
    record = {
        "calendarDate": str(day),
        "sleepTimeSeconds": asleep,
        "napTimeSeconds": 1500 if missing(day, 5) else 0,
        "deepSleepSeconds": deep,
        "lightSleepSeconds": light,
        "remSleepSeconds": rem,
        "awakeSleepSeconds": awake,
        "sleepStartTimestampLocal": (woke - asleep - awake) * 1000,
        "sleepEndTimestampLocal": woke * 1000,
        "sleepScores": {} if missing(day, 19) else {"overall": {"value": 60 + n % 35}},
    }
    if not missing(day, 12):
        record["sleepNeed"] = {"actual": 440 + n % 5 * 15}
    return record


def hrv(day):
    return {
        "calendarDate": str(day),
        "lastNightAvg": None if missing(day, 9) else 60 + day.day % 9,
        "baseline": {"balancedLow": 62, "balancedUpper": 75},
    }


SPORTS = [
    ("trail_running", 8200, 2760),
    ("strength_training", None, 3120),
    ("lap_swimming", 850, 1500),
    ("road_biking", 42300, 5400),
    ("walking", 3100, 2400),
    ("yoga", 0, 1800),
    ("treadmill_running", 6000, 2400),
]


def activity(day):
    kind, metres, seconds = SPORTS[day.toordinal() // 2 % len(SPORTS)]
    if "corrected" in modes and day >= today() - timedelta(3):
        seconds = 300
    climb = None if kind in ("treadmill_running", "strength_training", "yoga", "lap_swimming") else metres / 40
    zones = {f"hrTimeInZone_{n + 1}": seconds * part for n, part in enumerate((0.3, 0.45, 0.15, 0.1, 0))}
    return zones | {
        "activityId": day.toordinal(),
        "activityName": "Made up",
        "activityType": {"typeKey": kind},
        "startTimeLocal": f"{day} 18:00:00",
        "duration": seconds,
        "movingDuration": seconds * 0.95,
        "elevationGain": climb,
        "activityTrainingLoad": seconds / 40,
        "distance": metres,
        "calories": None if missing(day, 21) else seconds / 6,
    }


def uploaded():
    """When the watch last uploaded."""
    now = (datetime.now() + clock_shift).replace(second=0, microsecond=0)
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
    day = max(first, today() - timedelta(13) if "short" in modes else FIRST_DAY)
    last = min(last, uploaded().date())
    if "notuploaded" in modes and "/search/activities" in path:
        last = min(last, uploaded().date() - timedelta(1))  # They start at 18:00.
    days = [day + timedelta(n) for n in range((last - day).days + 1)]
    if "dailysummaries" in path:
        return {"data": [daily(d) | chronology(d) for d in days]}
    if "dailySleepSummariesByDate" in path:
        return {"data": [sleep(d) for d in days if not is_unworn(d)]}
    if "/hrv/daily/" in path:
        return {"hrvSummaries": [hrv(d) for d in days if not is_unworn(d)]}
    if "/search/activities" in path:
        if "deleted" in modes:
            days = [d for d in days if d < today() - timedelta(3)]
        every_other = [activity(d) for d in reversed(days) if d.toordinal() % 2]
        start = int(query["start"])
        return every_other[start : start + PAGE]
    return None


class Garmin(BaseHTTPRequestHandler):
    def do_GET(self):
        url = urlparse(self.path)
        if url.path.startswith("/mode/"):
            modes.clear()
            modes.update(url.path.removeprefix("/mode/").split("+"))
            return self.reply(200)
        if url.path.startswith("/today/"):
            global clock_shift
            clock_shift = date.fromisoformat(url.path.removeprefix("/today/")) - date.today()
            return self.reply(200)
        if "slow" in modes and not url.path.endswith("/personal-api-key/token"):
            time.sleep(8)
        if "429" in modes:
            return self.reply(429)
        failing = ("nosleep" in modes and "/sleep/" in url.path) or ("nodaily" in modes and "dailysummaries" in url.path)
        if "500" in modes or failing:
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
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8099
    # The emulator reaches the host's loopback at 10.0.2.2.
    ThreadingHTTPServer(("127.0.0.1", port), Garmin).serve_forever()
