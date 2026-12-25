"""Operates the app on the emulator, many steps in one run and with one dump of the screen for each.

Run it:  nix develop -c nix run nixpkgs#python3 -- tools/drive.py < target/steps.py
Steps:   start(); tap("Food"); write("Search foods", "apple"); show(); shot("food")
States:  save() after seeding, enter the keys, then restore("2027-02-18 07:40:00", "DELETE FROM checkin") for each

The steps are Python and use the functions below. A step that finds nothing ends the run.
"""

import html
import re
import subprocess
import sys
import time
from pathlib import Path

ACTIVITY = "de.hugin.app.debug/de.hugin.app.MainActivity"
FILES = "/data/data/de.hugin.app.debug/files"


def adb(*args, text=None):
    command = ["adb", "-s", "emulator-5554", *args]
    done = subprocess.run(command, input=text, stdout=subprocess.PIPE)
    return done.stdout if done.returncode == 0 else sys.exit(f"Failed: {' '.join(args)}")


def just(*args):
    subprocess.run(["just", *args], check=True, stdout=subprocess.DEVNULL)


def shell(command, text=None):
    return adb("shell", command, text=text and text.encode()).decode()


def elements():
    """The text or description of all that is on screen, and its middle."""
    for _ in range(5):
        dump = adb("exec-out", "uiautomator dump /dev/tty").decode()
        if "<node" in dump:
            break
        time.sleep(0.5)
    for node in re.findall(r"<node[^>]*>", dump):
        value = {key: html.unescape(text) for key, text in re.findall(r' ([\w-]+)="([^"]*)"', node)}
        left, top, right, bottom = map(int, re.findall(r"\d+", value["bounds"]))
        for text in filter(None, (value["text"], value["content-desc"])):
            yield re.sub(r"\s", " ", text), ((left + right) // 2, (top + bottom) // 2)


def show():
    """Prints all texts on screen."""
    print(" | ".join(text for text, _ in elements()))


def find(text, n=0):
    """The middle of the nth element with exactly this text, None without one."""
    found = [middle for other, middle in elements() if other == text]
    return found[n] if -len(found) <= n < len(found) else None


def like(start, n=0):
    """The nth text that begins like this, such as a day of the calendar: `tap(like("Friday, 19 February"))`."""
    found = [text for text, _ in elements() if text.startswith(start)]
    return found[n] if n < len(found) else sys.exit(f"Not on screen: {start}")


def tap(target, n=0, times=1, wait=0.8):
    """Taps a text or a place (x, y), `times=2` is a double tap. Scrolls down, then up to find a text, but
    not with a dialog or sheet open: that is a second window, which a swipe would close or miss."""
    place = target if isinstance(target, tuple) else find(target, n)
    for up in [False] * 5 + [True] * 10:
        if place or len(re.findall(r"Window #.* de\.hugin\.app.*MainActivity}", shell("dumpsys window windows"))) > 1:
            break
        swipe(*((700, 1700) if up else (1500, 900)))
        place = find(target, n)
    if not place:
        show()
        sys.exit(f"Not found: {target}")
    shell("; ".join(["input tap {} {}".format(*place)] * times))
    time.sleep(wait)


def is_typing():
    return "mInputShown=true" in shell("dumpsys input_method")


def write(field, text, n=0):
    """Taps a field, types ASCII into it and hides the keyboard. A label can have the name of its field:
    then the field is another `n`."""
    tap(field, n, wait=1.5)
    if not is_typing():
        sys.exit(f"Not a field: {field}")
    shell("input text '{}'".format(text.replace(" ", "%s")))
    time.sleep(0.6)
    if is_typing():
        back()


def back():
    shell("input keyevent BACK")
    time.sleep(0.8)


def swipe(start, end):
    """Scrolls from one height to the other, and waits until a tap no longer only stops it."""
    shell(f"input swipe 540 {start} 540 {end} 400")
    time.sleep(2)


def shot(name):
    """Saves target/screenshots/<name>.png."""
    path = Path(__file__).parent.parent / "target/screenshots" / f"{name}.png"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(adb("exec-out", "screencap", "-p"))


def start():
    """Opens the app, or brings it back on the screen it was on."""
    shell(f"am start -W -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n {ACTIVITY}")
    time.sleep(1.5)


def restart():
    """Opens the app anew, at Today."""
    back()  # as in restore()
    shell("am force-stop de.hugin.app.debug")
    start()


def kill():
    """Ends the app in the background as the system does, and opens it on the screen it was on."""
    just("kill")
    time.sleep(1.5)


def tab(name):
    """Opens a tab, such as Food. `tap("Food")` can hit a button in a card."""
    places = (place for text, place in elements() if text == name)
    tap(max(places, key=lambda place: place[1], default=name))


def size(dp=None, font=1):
    """Sets the width of the screen and the font, such as `size(360, 2)`. `size()` is normal again."""
    just("density", str(1080 * 160 // dp) if dp else "reset")
    just("font", str(font))
    time.sleep(3)


def save():
    """Keeps the data for restore(), in the app's folder on the emulator, until `just reset`."""
    just("sql", "SELECT 1")  # as root
    copy = "sqlite3 hugin.db 'PRAGMA wal_checkpoint(TRUNCATE)' && cp -p hugin.db saved.db"
    shell(f"am force-stop de.hugin.app.debug; cd {FILES} && {copy}")
    start()


def restore(clock, sql=""):
    """Sets the clock, brings back what save() kept as if just synced, runs `sql` on it and opens the app
    at Today. Its keys stay as they are now."""
    back()  # a permission dialog left open would stay over the app
    just("clock", clock)
    shell(f"am force-stop de.hugin.app.debug; cd {FILES} && cp -p saved.db hugin.db && rm -f hugin.db-*")
    synced = "UPDATE garmin_sync SET synced_at = strftime('%s', 'now') * 1000;"
    shell(f"sqlite3 -bail {FILES}/hugin.db", f"PRAGMA foreign_keys = ON; {synced} {sql}")
    start()


if __name__ == "__main__":
    exec(compile(sys.stdin.read(), "steps", "exec"))
