#!/usr/bin/env python3
"""Is the pointer of a headless sway: gives its seat the device, and moves it as told.

usage: look-pointer.py WIDTH HEIGHT, with one command a line on standard input
  move X Y   press BUTTON   release BUTTON   scroll up|down|left|right NOTCHES

Without a pointer device the seat announces none, and programs never listen for one. `swaymsg seat
... cursor` adds no device, and sway 1.12 reports its scroll as 1/120 of a notch. So this speaks the
Wayland wire protocol to `zwlr_virtual_pointer_v1`, on the display WAYLAND_DISPLAY names.
"""

import os
import socket
import struct
import sys
import threading
import time

DISPLAY, REGISTRY, SYNC, MANAGER, POINTER = 1, 2, 3, 4, 5
MANAGER_NAME = b"zwlr_virtual_pointer_manager_v1"
BUTTONS = {"left": 0x110, "right": 0x111, "middle": 0x112, "back": 0x113, "forward": 0x114}
SCROLLS = {"up": (0, -1), "down": (0, 1), "left": (1, -1), "right": (1, 1)}
NOTCH = 15 * 256


def request(target: int, opcode: int, body: bytes) -> bytes:
    return struct.pack("=II", target, (8 + len(body)) << 16 | opcode) + body


def text(value: bytes) -> bytes:
    value += b"\0"
    return struct.pack("=I", len(value)) + value + b"\0" * (-len(value) % 4)


def command(words: list[str], extent: tuple[int, int]) -> bytes:
    now = time.monotonic_ns() // 1_000_000 & 0xFFFFFFFF
    motion_absolute, button, frame, axis_source, axis_discrete = 1, 2, 4, 5, 7
    match words:
        case ["move", x, y]:
            body = request(
                POINTER, motion_absolute, struct.pack("=5I", now, int(x), int(y), *extent)
            )
        case ["press" | "release" as verb, name]:
            body = request(
                POINTER, button, struct.pack("=3I", now, BUTTONS[name], verb == "press")
            )
        case ["scroll", direction, notches]:
            axis, sign = SCROLLS[direction]
            wheel = request(POINTER, axis_source, struct.pack("=I", 0))
            turn = struct.pack("=IIii", now, axis, sign * NOTCH, sign)
            one = wheel + request(POINTER, axis_discrete, turn) + request(POINTER, frame, b"")
            return one * int(notches)
        case _:
            raise ValueError(f"no such command: {words}")
    return body + request(POINTER, frame, b"")


def main() -> int:
    extent = int(sys.argv[1]), int(sys.argv[2])
    path = os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"])
    connection = socket.socket(socket.AF_UNIX)
    connection.connect(path)
    stream = connection.makefile("rb")

    def event() -> tuple[int, int, bytes] | None:
        header = stream.read(8)
        if len(header) < 8:
            return None
        sender, size = struct.unpack("=II", header)
        return sender, size & 0xFFFF, stream.read((size >> 16) - 8)

    get_registry, sync = 1, 0
    connection.sendall(
        request(DISPLAY, get_registry, struct.pack("=I", REGISTRY))
        + request(DISPLAY, sync, struct.pack("=I", SYNC))
    )
    name = None
    while (received := event()) and received[0] != SYNC:
        sender, _, body = received
        if sender == REGISTRY and MANAGER_NAME in body:
            name = body[:4]
    if name is None:
        print(f"sway offers no {MANAGER_NAME.decode()}", file=sys.stderr)
        return 1

    bind, create, any_seat = 0, 0, 0
    connection.sendall(
        request(REGISTRY, bind, name + text(MANAGER_NAME) + struct.pack("=II", 1, MANAGER))
        + request(MANAGER, create, struct.pack("=II", any_seat, POINTER))
    )

    def obey() -> None:
        try:
            for line in sys.stdin:
                connection.sendall(command(line.split(), extent))
        except (KeyError, ValueError, OSError, struct.error) as error:
            print(f"the pointer stopped: {error!r}", file=sys.stderr, flush=True)
            os._exit(1)

    threading.Thread(target=obey, daemon=True).start()
    while received := event():
        if received[0] == DISPLAY and received[1] == 0:
            print(f"sway refused the pointer: {received[2]!r}", file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
