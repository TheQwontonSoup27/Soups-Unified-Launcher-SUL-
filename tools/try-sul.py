"""Opens SUL and keeps a log of what goes wrong until its window is closed. For the owner's PC:

    python tools/try-sul.py [program]

Without a program it opens the SUL that tools/run-sul.ps1 built last. While SUL is open, every line typed here goes into the log
as a note. The logs lie in the folder `logs` beside `tools`. They stay on this PC, and git leaves them out. They name games and
folders, so look through one before you show it to anybody.
"""

import json
import os
import re
import subprocess
import sys
import threading
from datetime import datetime, timezone
from pathlib import Path

PROJECT = Path(__file__).resolve().parent.parent
BROWSER = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"

# How SUL writes that something is wrong. Of what the page engine writes, only the messages of SUL's page (CONSOLE) are about SUL,
# and the page writes there only when something is wrong.
WRONG = re.compile(r" (WARN|ERROR) |panicked at|:CONSOLE[:(]")
ENOUGH = 20


def last_built():
    """Rust can be told to build somewhere else, so it is asked where."""
    told = subprocess.run(["cargo", "metadata", "--format-version", "1", "--no-deps"], cwd=PROJECT, capture_output=True, encoding="utf-8")
    folder = Path(json.loads(told.stdout)["target_directory"]) if told.returncode == 0 else PROJECT / "target"
    built = [program for profile in ("try", "release") if (program := folder / profile / "sul-tauri.exe").is_file()]
    return max(built, key=lambda program: program.stat().st_mtime, default=None)


def write(log, text):
    """One line, with the time as SUL writes it. SUL writes into the same file, so nothing is held back here."""
    log.write(f"{datetime.now(timezone.utc):%Y-%m-%dT%H:%M:%S.%fZ}  NOTE {text}\n".encode())


def follow(sul, log, path, page):
    """Waits until SUL is closed, and then says what went wrong."""
    code = sul.wait()
    ended = f"SUL stopped by itself, with code {hex(code) if code > 0xFFFF else code}" if code else "SUL was closed"
    write(log, ended)
    said = "\n".join(file.read_text("utf-8", "replace") for file in (path, page) if file.exists())
    print(f"\n{ended}.")
    if "SUL is already open" in said:
        print("Another SUL was open already, so this one only showed its window. Close SUL, then run this again.")
    elif wrong := [line for line in said.splitlines() if WRONG.search(line)]:
        print(f"Problems in the log: {len(wrong)}", *wrong[:ENOUGH], sep="\n  ")
    else:
        print("The log has no problems.")
    print(f"The log: {path}\nIf something looked wrong, type it here. Press Enter on an empty line to finish.")


def main():
    program = Path(sys.argv[1]) if sys.argv[1:] else last_built()
    if program is None or not program.is_file():
        print("There is no SUL to open. Build it first: tools\\run-sul.ps1")
        return
    logs = PROJECT / "logs"
    logs.mkdir(exist_ok=True)
    name = f"{datetime.now():%Y-%m-%d_%H-%M-%S}"
    path, page = logs / f"{name}.log", logs / f"{name}-page.log"
    speak = {"RUST_LOG": "info,sul_lib=debug,sul_launcher=debug", "RUST_BACKTRACE": "1", "NO_COLOR": "1"}
    speak[BROWSER] = f'{os.environ.get(BROWSER, "")} --enable-logging --log-level=0 --log-file="{page}"'.strip()
    with path.open("ab", buffering=0) as log:
        write(log, f"opens {program}, built {datetime.fromtimestamp(program.stat().st_mtime):%Y-%m-%d %H:%M}")
        sul = subprocess.Popen([program, *sys.argv[2:]], stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT, env={**os.environ, **speak})
        print(f"SUL is opening. Its log: {path}\nIf something looks wrong, type it here and press Enter. It goes into the log.")
        end = threading.Thread(target=follow, args=(sul, log, path, page), daemon=True)
        end.start()
        try:
            for line in sys.stdin:
                if line.strip():
                    write(log, line.strip())
                elif not end.is_alive():
                    break
            end.join()
        except KeyboardInterrupt:
            print("SUL stays open, and its log goes on.")


if __name__ == "__main__":
    main()
