#!/usr/bin/env python3
"""Holds a tested release until the time its commit message names.

    Deploy-At: 2026-12-26T03:00+03:00

Without that line the release goes out at once. A time that cannot be read, or that is
further away than a GitHub job may run, stops the release: it must never go out early.
"""
import os
import re
import sys
import time
from datetime import datetime, timedelta, timezone

LONGEST = timedelta(hours=5, minutes=30)


def seconds_to_wait(message: str, now: datetime) -> float:
    lines = re.findall(r"^[ \t]*Deploy-At:(.*)$", message, re.MULTILINE | re.IGNORECASE)
    if not lines:
        return 0.0
    if len(lines) > 1:
        raise ValueError("more than one Deploy-At line")
    at = datetime.fromisoformat(lines[0].strip())
    if at.tzinfo is None:
        raise ValueError("Deploy-At needs a UTC offset, for example +03:00")
    wait = at - now
    if wait > LONGEST:
        raise ValueError(f"Deploy-At is more than {LONGEST} away")
    return max(0.0, wait.total_seconds())


def main() -> int:
    try:
        wait = seconds_to_wait(os.environ.get("COMMIT_MESSAGE", ""), datetime.now(timezone.utc))
    except ValueError as error:
        print(f"Not deploying: {error}", file=sys.stderr)
        return 1
    until = datetime.now(timezone.utc) + timedelta(seconds=wait)
    print(f"Deploying at {until:%Y-%m-%d %H:%M} UTC", flush=True)
    while (left := (until - datetime.now(timezone.utc)).total_seconds()) > 0:
        print(f"{left / 60:.0f} minutes left", flush=True)
        time.sleep(min(left, 600))
    return 0


if __name__ == "__main__":
    sys.exit(main())
