"""A test-only loopback Iroh relay carried over the same trusted SSH host.

The forward has identical loopback addresses on the owner and guest. It
never binds the relay or an SSH port on a LAN or public interface.
"""
from contextlib import contextmanager
import json
from pathlib import PurePosixPath
from queue import Queue, Empty
import shlex
import socket
import subprocess
from threading import Thread
from time import monotonic, sleep
from urllib.parse import urlsplit


def event(queue, name, seconds=25):
    end = monotonic() + seconds
    try:
        while True:
            line = queue.get(timeout=max(0, end - monotonic()))
            if not line:
                raise RuntimeError("test relay stopped")
            value = json.loads(line)
            if value["event"] == name:
                return value
    except Empty as error:
        raise RuntimeError(f"timeout waiting for relay {name}") from error


@contextmanager
def private_relay(host, executable, result):
    if not host or host.startswith("-") or not PurePosixPath(executable).is_absolute():
        raise ValueError("expected an SSH guest and an absolute relay executable path")
    ssh = ["ssh", "-T", "-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=yes",
           "-o", "ForwardAgent=no", "-o", "ForwardX11=no", "-o", "ControlMaster=no",
           "-o", "ControlPath=none", "-o", "ExitOnForwardFailure=yes"]
    settings = subprocess.check_output([*ssh, "-G", host], text=True)
    if any(s.startswith(("localforward ", "remoteforward ", "dynamicforward ")) for s in settings.splitlines()):
        raise RuntimeError("use a guest alias without inherited forwarding rules")
    proc = subprocess.Popen([*ssh, "-o", "ClearAllForwardings=yes", host,
                             shlex.join([executable, "127.0.0.1:0"])],
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    tunnel = None
    queue = Queue()

    def capture():
        for line in proc.stdout:
            queue.put(line)
        queue.put(None)

    reader = Thread(target=capture, daemon=True)
    reader.start()
    try:
        url = urlsplit(event(queue, "ready")["url"])
        if url.hostname != "127.0.0.1" or url.scheme != "http" or not url.port:
            raise RuntimeError("not a loopback relay")
        port = url.port
        endpoint = ("127.0.0.1", port)
        # Only the single explicitly nominated loopback endpoint is forwarded.
        tunnel = subprocess.Popen([*ssh, "-N", "-L", f"127.0.0.1:{port}:127.0.0.1:{port}", host],
                                  stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        end = monotonic() + 10
        while True:
            if tunnel.poll() is not None:
                raise RuntimeError("private relay forwarding refused")
            try:
                with socket.create_connection(endpoint, timeout=0.5):
                    break
            except OSError:
                if monotonic() >= end:
                    raise RuntimeError("private relay is unavailable")
                sleep(0.1)
        yield str(port)
        proc.stdin.write("snapshot\n")
        proc.stdin.flush()
        metrics = event(queue, "snapshot")
        counts = ["accepts", "bytes_sent", "bytes_recv", "packets_sent", "packets_recv"]
        if metrics["accepts"] < 2 or not all(metrics[c] > 0 for c in counts):
            raise AssertionError("guest exchange did not use the private relay")
        result["ssh_loopback_relay"] = {k: metrics[k] for k in counts}
    finally:
        if tunnel and tunnel.poll() is None:
            tunnel.terminate()
            tunnel.wait(timeout=10)
        if proc.poll() is None:
            try:
                proc.stdin.write("stop\n")
                proc.stdin.flush()
                proc.wait(timeout=10)
            except (BrokenPipeError, subprocess.TimeoutExpired):
                proc.terminate()
                proc.wait(timeout=10)
        proc.stdin.close()
        reader.join(timeout=2)
        proc.stdout.close()
