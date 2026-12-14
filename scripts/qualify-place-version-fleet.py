#!/usr/bin/env python3
# Copyright 2026 Mark Alan Boykin
# SPDX-License-Identifier: MPL-2.0

"""Run the physical kept-version case using two existing SSH fleet aliases.

Build Turnstone's peers lib tests on the reader host, then pass the absolute
test executable path and a new local Code/testing/turnstone evidence folder.
Both hosts must be able to dial each other directly on their private LAN.
"""
import argparse
import ipaddress
from pathlib import Path, PurePosixPath
import shlex
import subprocess
import time


TEST = (
    "place::worker::tests::kept_version_physical::"
    "kept_version_exchange_on_explicit_lan"
)
SSH_FLAGS = [
    "-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=yes",
    "-o", "ConnectTimeout=8", "-o", "ServerAliveInterval=15",
]
READERS = ("survivor", "removed")


def private_lan_ip(value):
    address = ipaddress.IPv4Address(value)
    private_nets = ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")
    if not any(address in ipaddress.IPv4Network(cidr) for cidr in private_nets):
        raise argparse.ArgumentTypeError("use the host's private LAN IPv4 address")
    return str(address)


class Machine:
    def __init__(self, alias):
        self.alias = alias
        self.prefix = ["ssh", *SSH_FLAGS, alias]
        self.hostname = self.run("hostname").stdout.decode().strip()
        self.root = self.run(
            'umask 077; mkdir -p "$HOME/Code/testing/turnstone"; '
            'mktemp -d "$HOME/Code/testing/turnstone/d33-physical.XXXXXXXX"'
        ).stdout.decode().strip()
        path = PurePosixPath(self.root)
        if not path.is_absolute() or not path.name.startswith("d33-physical."):
            raise ValueError("unexpected remote scratch directory")
        self.run("mkdir -- " + self.path("in") + " " + self.path("out"))
        self.worker = None

    def path(self, *parts):
        return shlex.quote(str(PurePosixPath(self.root, *parts)))

    def run(self, command, *, data=None, check=True, timeout=20):
        result = subprocess.run(
            self.prefix + [command], input=data, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, timeout=timeout,
        )
        if check and result.returncode:
            raise RuntimeError(f"{self.hostname}: {result.stderr.decode(errors='replace').strip()}")
        return result

    def verify_link(self, here, peer):
        assigned = self.run(f"ip -o -4 addr show to {shlex.quote(here + '/32')}").stdout
        route = self.run(f"ip -o -4 route get {shlex.quote(peer)} from {shlex.quote(here)}").stdout
        if not assigned or b"via" in route.split() or b"dev" not in route.split():
            raise ValueError(f"{self.hostname} has no direct LAN route from {here} to {peer}")
        print(f"{self.hostname}: direct route from nominated LAN interface confirmed", flush=True)

    def start(self, executable, role, here, peer, log):
        command = (
            f"umask 077; cd {self.path()} && printf '%s\\n' \"$$\" > role.pid && "
            f"exec env TURNSTONE_PHYSICAL_VERSION_ROOT={self.path()} "
            f"TURNSTONE_PHYSICAL_VERSION_ROLE={shlex.quote(role)} "
            f"TURNSTONE_PHYSICAL_VERSION_LAN={shlex.quote(here)} "
            f"TURNSTONE_PHYSICAL_VERSION_PEER={shlex.quote(peer)} "
            f"timeout 420s {executable} --ignored --exact {shlex.quote(TEST)} --nocapture"
        )
        self.worker = subprocess.Popen(
            self.prefix + [command], stdout=log, stderr=subprocess.STDOUT,
        )

    def stop(self):
        if self.worker is None or self.worker.poll() is not None:
            return
        # Signal only this run's timeout wrapper, and only while its actual
        # process directory is this run's own fixture directory.
        try:
            self.run(
                f"set -eu; cd {self.path()}; read -r owned < role.pid; "
                'case "$owned" in ""|*[!0-9]*) exit 1;; esac; '
                'test "$(readlink /proc/$owned/cwd)" = "$PWD" && kill -TERM "$owned"',
                check=False,
            )
            self.worker.wait(timeout=8)
        except subprocess.TimeoutExpired:
            self.worker.terminate()


def move_file(source, destination, name):
    # The allowed names below are only fixture messages and artifact types.
    # Publish the received bytes under their final name only after all arrive.
    deadline = time.monotonic() + 100
    pending = source.path("out", name)
    while True:
        packet = source.run("test -f " + pending + " && cat -- " + pending, check=False)
        if not packet.returncode:
            break
        if (source.worker.poll() is not None
                or destination.worker.poll() is not None
                or time.monotonic() >= deadline):
            raise RuntimeError(f"{source.hostname} did not publish {name}; see the role logs")
        time.sleep(0.25)
    part = destination.path("in", name + ".part")
    complete = destination.path("in", name)
    destination.run(
        f"umask 077; set -C; cat > {part} && mv -- {part} {complete}",
        data=packet.stdout,
    )
    print(f"{source.hostname} → {destination.hostname}: {name} ({len(packet.stdout)} bytes)", flush=True)


def install_binary(readers, publisher, artifact):
    source = shlex.quote(artifact)
    tests = readers.run(f"{source} --list --ignored --exact {shlex.quote(TEST)}").stdout
    if f"{TEST}: test".encode() not in tests.splitlines():
        raise RuntimeError("binary does not contain the explicit LAN-only fixture")
    required = readers.run(
        f"readelf --version-info {source} | "
        "grep -oE 'GLIBC_[0-9]+(\\.[0-9]+)+' | sort -Vu | tail -1"
    ).stdout.decode().strip().removeprefix("GLIBC_")
    available = publisher.run("getconf GNU_LIBC_VERSION").stdout.decode().split()[-1]
    if required and tuple(map(int, available.split("."))) < tuple(map(int, required.split("."))):
        raise RuntimeError(f"{publisher.hostname} has glibc {available}, binary requires {required}")
    sha = readers.run("sha256sum -- " + source).stdout.split()[0]
    destination = publisher.path("peer-tests")
    with subprocess.Popen(
        readers.prefix + ["gzip -1c -- " + source], stdout=subprocess.PIPE,
    ) as read:
        subprocess.run(
            publisher.prefix + [
                f"umask 077; set -C; gzip -dc > {destination} && chmod 700 {destination}"
            ],
            stdin=read.stdout, check=True, timeout=240,
        )
        read.stdout.close()
        if read.wait(timeout=20):
            raise RuntimeError("could not read the exact test executable on the reader host")
    if publisher.run("sha256sum -- " + destination).stdout.split()[0] != sha:
        raise RuntimeError("test executable changed in transit")
    publisher.run(f"{destination} --list --ignored --exact {shlex.quote(TEST)}")
    print(f"same test executable on both hosts: {sha.decode()}", flush=True)
    return source, destination


def exchange(publisher, readers):
    move_file(publisher, readers, "binding.json")
    for name in READERS:
        move_file(readers, publisher, name + ".place-prekey")
    for name in READERS:
        move_file(publisher, readers, name + ".invite")
    move_file(publisher, readers, "tickets.json")
    move_file(readers, publisher, "readers.joined")
    for index in range(3):
        move_file(publisher, readers, f"grant-{index}.cut")
        move_file(readers, publisher, f"grant-{index}.observed")
    for name in READERS:
        move_file(publisher, readers, name + ".offer")
    for name in READERS:
        move_file(readers, publisher, name + ".version-prekey")
        move_file(publisher, readers, name + ".delivery")
    move_file(readers, publisher, "survivor.initial-receipt")
    move_file(readers, publisher, "readers.opened")
    move_file(publisher, readers, "survivor.replacement")
    move_file(readers, publisher, "survivor.replacement-receipt")
    move_file(publisher, readers, "publisher.complete")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publisher", required=True, help="SSH alias")
    parser.add_argument("--readers", required=True, help="SSH alias holding the built test executable")
    parser.add_argument("--publisher-lan", required=True, type=private_lan_ip)
    parser.add_argument("--readers-lan", required=True, type=private_lan_ip)
    parser.add_argument("--binary", required=True, help="absolute Linux path on --readers")
    parser.add_argument("--evidence", required=True, type=Path, help="new local evidence directory")
    args = parser.parse_args()
    if not PurePosixPath(args.binary).is_absolute():
        parser.error("--binary must be an absolute Linux path")
    if args.publisher == args.readers:
        parser.error("publisher and readers must be different hosts")
    if args.publisher_lan == args.readers_lan:
        parser.error("publisher and readers must have distinct LAN addresses")
    args.evidence.mkdir(parents=True)
    readers = Machine(args.readers)
    publisher = Machine(args.publisher)
    if readers.hostname == publisher.hostname:
        raise RuntimeError("the aliases resolve to the same host")
    print(f"publisher {publisher.hostname}: {publisher.root}", flush=True)
    print(f"readers {readers.hostname}: {readers.root}", flush=True)
    publisher.verify_link(args.publisher_lan, args.readers_lan)
    readers.verify_link(args.readers_lan, args.publisher_lan)
    try:
        reader_bin, publisher_bin = install_binary(readers, publisher, args.binary)
        with (args.evidence / "publisher.log").open("xb") as publisher_log, (
            args.evidence / "readers.log"
        ).open("xb") as readers_log:
            publisher.start(publisher_bin, "publisher", args.publisher_lan, args.readers_lan, publisher_log)
            readers.start(reader_bin, "readers", args.readers_lan, args.publisher_lan, readers_log)
            exchange(publisher, readers)
            statuses = [host.worker.wait(timeout=30) for host in (publisher, readers)]
            if statuses != [0, 0]:
                raise RuntimeError(f"role tests failed: {statuses}")
            print("both physical roles passed", flush=True)
    finally:
        publisher.stop()
        readers.stop()
        # Only unlink the executable copied into this run's own scratch.
        publisher.run("rm -f -- " + publisher.path("peer-tests"), check=False)


if __name__ == "__main__":
    main()
