"""Exercise the native Co-op part protocol on loopback or explicit SSH peers.

Only JSON control, public contacts, invitations and counts cross stdio.
The approved readings, grants, edits and point events go over Iroh.
This checks native protocol behavior, not the desktop captures in run.py.

Build in graphshell/host with:
    cargo build -p graphshell-host --features coop,test-signer --example coop_document_peer
Then run with --peer /path/to/coop_document_peer to exercise three independent
processes on loopback. For a physical host, explicitly pass --guest-host and
--guest-peer /absolute/path/to/the/matching/binary or --owner-host and
--owner-peer to run the owner remotely instead. Nothing is deployed and
the remote peer is never given a profile or a real user's contact.

For a same-device browser check build the example with webrtc-session too.
Run one peer in loopback-owner mode. Send {"do":"browser","editor":true}
on stdin. Append the private "ok" fragment to the local Turnstone HTML URL
without printing it in logs. After the guest joins, {"do":"grant-browser"}
grants that one subject permission and deposits a synthetic reading.
{"do":"view"} reports counts. {"do":"quit"} ends the volatile owner.
These two browser verbs are unavailable in network-owner mode.

"""

import argparse
from contextlib import ExitStack
import json
import os
from pathlib import Path
from queue import Queue, Empty
import shlex
import subprocess
from threading import Thread
from time import monotonic, sleep


def ssh_command(host, executable, role):
    if host.startswith('-') or not host.strip():
        raise ValueError("expected an explicit SSH destination")
    return ["ssh", "-T", "-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=yes",
            "-o", "ForwardAgent=no", "-o", "ForwardX11=no", "-o", "ClearAllForwardings=yes",
            host, shlex.join([executable, role])]


class Peer:
    def __init__(self, command):
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        encoding="utf-8", text=True, bufsize=1)
        self.messages = Queue()

        def receive():
            for line in self.process.stdout:
                self.messages.put(line)
            self.messages.put(None)

        self.reader = Thread(target=receive, daemon=True)
        self.reader.start()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        if self.process.poll() is None:
            try:
                self.send("quit")
                self.process.wait(timeout=10)
            except (BrokenPipeError, subprocess.TimeoutExpired):
                self.process.terminate()
                self.process.wait(timeout=10)
        self.process.stdin.close()
        self.reader.join(timeout=2)
        self.process.stdout.close()

    def send(self, operation, **kwargs):
        self.process.stdin.write(json.dumps({"do": operation, **kwargs}) + "\n")
        self.process.stdin.flush()

    def call(self, operation, refused=False, **kwargs):
        self.send(operation, **kwargs)
        try:
            line = self.messages.get(timeout=40)
        except Empty as error:
            raise RuntimeError(f"timeout during {operation}") from error
        if line is None:
            raise RuntimeError(f"qualification peer stopped during {operation}")
        response = json.loads(line)
        if refused:
            if "error" not in response:
                raise AssertionError(f"{operation} unexpectedly authorized")
            return response["error"]
        if "error" in response:
            raise RuntimeError(f"{operation}: {response['error']}")
        return response["ok"]

    def wait(self, **expected):
        end = monotonic() + 15
        while True:
            state = self.call("view")
            if all(state[key] == value for key, value in expected.items()):
                return state
            if monotonic() > end:
                raise AssertionError(f"missing expected state: {expected}")
            sleep(0.2)


def exercise(owner, author, reader, other=None):
    def join(peer, editor):
        offer = owner.call("invite", contact=peer.call("contact"), editor=editor)
        return peer.call("join", handoff=offer)

    author_state = join(author, True)
    assert author_state["items"] == 0
    author.call("publish", live=False)
    author.call("publish", live=True)
    author.call("note")
    owner.wait(items=2, available=2, notes=1, nodes=0, points=0)
    if other:
        contributor = join(other, True)
        assert contributor["actor"] != author_state["actor"]
        assert contributor["items"] == 0
        other.call("publish", live=False)
        other.call("publish", live=True)
        owner.wait(items=4, available=4, notes=1, nodes=0, points=0)
    late = join(reader, False)
    assert late["graph"] == author_state["graph"]
    assert late["items"] == late["notes"] == late["points"] == 0
    reader.call("read", refused=True)
    author.call("approve", person=late["actor"])
    reader.wait(items=2, available=2, notes=1)
    reader.call("read")
    assert "terms" in reader.call("export", refused=True)
    assert "granted" in reader.call("note", refused=True)
    reader.call("point")
    author.wait(points=1)
    owner.wait(points=1)
    if other:
        other.wait(items=2, available=2, notes=0, points=0)
        author.wait(items=2, available=2, notes=1, points=1)
    author.call("disconnect")
    reader.wait(items=2, available=1, notes=1)
    reader.call("read")
    if other:
        other.call("approve", person=late["actor"])
        reader.wait(items=4, available=3, notes=1)
        reader.call("read")
    owner.call("revoke", person=late["actor"])
    reader.call("read", refused=True)
    if other:
        other.wait(items=2, available=2, notes=0, points=0)
        other.call("read")
    count = 2 if other else 1
    owner.wait(points=0, items=count*2, available=count*2-1, nodes=0)
    return {"contributors": count, "guests": count+1, "deposits": count, "live_unavailable": 1,
            "guest_read_denied_after_revocation": True}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--peer", type=Path, required=True, help="native coop_document_peer binary")
    parser.add_argument("--guest-host", help="explicit SSH destination for the two guest processes")
    parser.add_argument("--guest-peer", help="absolute path of matching binary on the guest")
    parser.add_argument("--owner-host", help="explicit SSH destination for the owner process")
    parser.add_argument("--owner-peer", help="absolute path of matching binary on the owner")
    parser.add_argument("--private-relay", help="absolute path to the test Iroh relay on the SSH guest")
    parser.add_argument("--several-contributors", action="store_true",
                        help="add a second independent author, withhold then approve for the late guest")
    options = parser.parse_args()
    if options.private_relay and not options.guest_host:
        parser.error("the private relay requires --guest-host")
    if options.owner_host and options.guest_host:
        parser.error("choose which role runs remotely")
    if bool(options.owner_host) != bool(options.owner_peer):
        parser.error("provide both --owner-host and --owner-peer")
    if bool(options.guest_host) != bool(options.guest_peer):
        parser.error("provide both --guest-host and --guest-peer, or neither for local loopback")
    binary = os.fspath(options.peer.resolve(strict=True))
    host = "network-owner" if options.owner_host or options.guest_host else "loopback-owner"
    owner = ssh_command(options.owner_host, options.owner_peer, host) if options.owner_host else [binary, host]
    guest = ssh_command(options.guest_host, options.guest_peer, "guest") if options.guest_host else [binary, "guest"]
    evidence = {}
    with ExitStack() as stack:
        if options.private_relay:
            from document_relay import private_relay
            port = stack.enter_context(private_relay(options.guest_host, options.private_relay, evidence))
            owner.append(port)
        result = exercise(stack.enter_context(Peer(owner)),
                          stack.enter_context(Peer(guest)), stack.enter_context(Peer(guest)),
                          stack.enter_context(Peer(guest)) if options.several_contributors else None)
    print(json.dumps({"transport": host, **result, **evidence}))


if __name__ == "__main__":
    main()
