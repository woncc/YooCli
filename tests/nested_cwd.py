"""Exercise the production auxiliary exec script on a disposable Linux PTY."""
import os
import pty
import select
import signal
import subprocess
import time
from pathlib import Path

script = Path("src/ssh/impls/nested_cwd.sh").read_text()
pid, fd = pty.fork()
if not pid:
    os.environ.update(TERM="xterm-256color", SHELL="/bin/bash", PS1="test> ")
    os.execl("/bin/bash", "bash", "--noprofile", "--norc", "-i")


def send(line):
    os.write(fd, line if isinstance(line, bytes) else (line + "\r").encode())
    time.sleep(0.35)
    while select.select([fd], [], [], 0)[0]:
        if not os.read(fd, 65536):
            break


def check(expected):
    for _ in range(12):
        out = subprocess.check_output(["sh", "-c", f"p={pid}\n{script}"], timeout=4)
        if out == (f"YC:{expected}\n".encode() if expected else b""):
            print("verified", expected or "outer prompt")
            return
        time.sleep(0.2)
    subprocess.run(["ps", "-u", str(os.getuid()), "-o", "pid,ppid,tty,tpgid,comm"])
    subprocess.run(["screen", "-ls"])
    raise AssertionError((expected, out))


def check_silent_screen(expected):
    check(expected)
    if select.select([fd], [], [], 0.15)[0]:
        raise AssertionError(("unexpected screen output", os.read(fd, 4096)))
    # Split the marker so command echo cannot satisfy the live-output check.
    os.write(fd, b"for i in 1 2 3 4 5 6; do printf '%s%s%s\\n' YC- LIVE $i; sleep .15; done\r")
    time.sleep(0.2)
    subprocess.check_output(["sh", "-c", f"p={pid}\n{script}"], timeout=2)
    deadline = time.monotonic() + 2
    data = b""
    while b"YC-LIVE6" not in data and time.monotonic() < deadline:
        if select.select([fd], [], [], 0.1)[0]:
            data += os.read(fd, 65536)
    assert b"YC-LIVE6" in data and b"0 (bash)" not in data, data
    send("")


try:
    send("cd /")
    check(None)
    for shell in ["bash --norc", "zsh -f"]:
        print(shell)
        send(shell)
        send("cd /tmp")
        check("/tmp")
        send("exit")
        check(None)
    for start, detach, resume in [
        ("screen -S yc-test bash --norc", b"\x01d", "screen -r yc-test"),
        ("tmux new-session -s yc-test", b"\x02d", "tmux attach -t yc-test"),
    ]:
        print(start)
        send(start)
        send("cd /tmp")
        probe = check_silent_screen if start.startswith("screen ") else check
        probe("/tmp")
        send(detach)
        check(None)
        send(resume)
        send("cd /var")
        probe("/var")
        if start.startswith("screen "):
            send(b"\x01c")
            send("cd /tmp")
            check(None)  # Cannot tell which of the two windows is active.
            send("exit")
            check("/var")
        send("exit")
        check(None)
finally:
    os.close(fd)
    try:
        os.kill(pid, signal.SIGHUP)
    except ProcessLookupError:
        pass
