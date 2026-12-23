"""Stands between Hyprland and the headless sway it opens in, for look-files.sh: Hyprland 0.57.2's aquamarine binds
xdg_wm_base at version 6, whatever is offered, and sway 1.12 offers 5. This asks for 5. wayland-9 leads to wayland-1."""
import array
import os
import socket
import struct
import threading

run = os.environ["XDG_RUNTIME_DIR"]
ASKED, OFFERED = (b"xdg_wm_base\0" + struct.pack("=I", version) for version in (6, 5))


def pump(source, sink, mends):
    while True:
        data, extra, _, _ = source.recvmsg(1 << 16, socket.CMSG_SPACE(4 * 28))
        if not data:
            sink.shutdown(socket.SHUT_WR)
            return
        files = array.array("i")
        for _, _, some in extra:
            files.frombytes(some)
        if mends:
            data = data.replace(ASKED, OFFERED)
        rights = [(socket.SOL_SOCKET, socket.SCM_RIGHTS, files)] if files else []
        sent = sink.sendmsg([data], rights)
        sink.sendall(data[sent:])
        for file in files:
            os.close(file)


listener = socket.socket(socket.AF_UNIX)
listener.bind(run + "/wayland-9")
listener.listen()
while True:
    client, _ = listener.accept()
    server = socket.socket(socket.AF_UNIX)
    server.connect(run + "/wayland-1")
    threading.Thread(target=pump, args=(client, server, True), daemon=True).start()
    threading.Thread(target=pump, args=(server, client, False), daemon=True).start()
