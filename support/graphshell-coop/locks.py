#!/usr/bin/env python3

import hashlib
import os
from pathlib import Path
import subprocess

NOTES = 'refs/notes/resolved'
MARK = b'# ---- '


class NoLock(Exception):
    pass


def parse(shown):
    sections, path, body = {}, None, []
    for line in shown.splitlines(keepends=True):
        if line.startswith(MARK):
            if path is not None:
                sections[path] = b''.join(body)
            path, body = line[len(MARK):].decode().strip(), []
        elif path is not None:
            body.append(line)
    if path is not None:
        sections[path] = b''.join(body)
    return sections


def note(repo, commit):
    command = ['house', 'resolved', 'show', commit]
    shown = subprocess.run(command, cwd=repo, capture_output=True)
    if shown.returncode != 0:
        subprocess.run(['git', 'fetch', '--quiet', 'origin', NOTES + ':' + NOTES], cwd=repo,
                       capture_output=True)
        shown = subprocess.run(command, cwd=repo, capture_output=True)
    if shown.returncode != 0:
        raise NoLock((str(repo), commit, 'no resolved note: ' + shown.stderr.decode().strip()))
    return parse(shown.stdout)


def at_commit(repo, commit, relative):
    try:
        sections = note(repo, commit)
    except NoLock:
        sections = {}
    if relative in sections:
        return sections[relative]
    blob = subprocess.run(['git', 'show', commit + ':' + relative], cwd=repo, capture_output=True,
                          env={**os.environ, 'MSYS_NO_PATHCONV': '1'})
    if blob.returncode != 0:
        raise NoLock((str(repo), commit, relative + ' is in neither the resolved note nor the commit'))
    return blob.stdout


def current(repo, relative, commit='HEAD'):
    path = Path(repo) / relative
    return path.read_bytes() if path.exists() else at_commit(repo, commit, relative)


def ensure(repo, commit='HEAD'):
    try:
        sections = note(repo, commit)
    except NoLock:
        return []
    written = []
    for relative, body in sections.items():
        path = Path(repo) / relative
        if not path.exists() and path.parent.is_dir():
            path.write_bytes(body)
            written.append(relative)
    return written


def sha256(data):
    return hashlib.sha256(data).hexdigest()
