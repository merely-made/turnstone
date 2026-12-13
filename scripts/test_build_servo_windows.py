# Copyright 2026 Mark Alan Boykin
# SPDX-License-Identifier: MPL-2.0

import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import build_servo_windows as servo


class WindowsServoBuild(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.source = self.root / "build" / "mozangle" / "precise" / "out"
        self.source.mkdir(parents=True)
        self.exe = self.root / "target" / "debug" / "turnstone.exe"
        self.exe.parent.mkdir(parents=True)
        self.exe.touch()
        self.angle = {"reason": "build-script-executed",
                      "package_id": "registry+https://example.test/index#mozangle@0.7.1",
                      "out_dir": str(self.source)}
        self.binary = {"reason": "compiler-artifact", "fresh": True,
                       "executable": str(self.exe), "features": ["servo", "weld"],
                       "target": {"name": "turnstone", "kind": ["bin"]}}
        for name in servo.DLLS:
            (self.source / name).write_bytes(name.encode())

    def test_split_cached_build_uses_only_the_reported_pair(self):
        other = dict(self.angle, package_id="registry+https://example.test/index#other@1",
                     out_dir=str(self.root))
        messages = [other, self.angle, self.binary, {"reason": "build-finished"}]
        stdout = b"\n".join(json.dumps(event).encode() for event in messages)
        with patch.object(subprocess, "run", return_value=subprocess.CompletedProcess([], 0, stdout)):
            servo.build([])
        for name in servo.DLLS:
            self.assertEqual(self.exe.with_name(name).read_bytes(), name.encode())
        with patch.object(os, "replace", side_effect=AssertionError("unneeded replacement")):
            servo.stage(self.source, self.exe)

    def test_ambiguous_or_incomplete_cargo_messages_fail(self):
        for messages in [[self.angle], [self.binary], [self.angle, self.binary,
                         dict(self.angle, out_dir=str(self.root))],
                         [self.angle, dict(self.binary, features=["weld"])]]:
            with self.subTest(messages=messages), self.assertRaises(ValueError):
                servo.outputs(map(json.dumps, messages))

    def test_failed_build_does_not_stage_anything(self):
        with patch.object(subprocess, "run", side_effect=subprocess.CalledProcessError(1, [])):
            with self.assertRaises(subprocess.CalledProcessError):
                servo.build([])
        self.assertFalse(any(self.exe.with_name(name).exists() for name in servo.DLLS))

    def test_incomplete_source_leaves_previous_files_alone(self):
        first, second = servo.DLLS
        self.exe.with_name(first).write_bytes(b"previous")
        for empty in (False, True):
            with self.subTest(empty=empty):
                (self.source / second).unlink(missing_ok=True)
                if empty:
                    (self.source / second).touch()
                with self.assertRaisesRegex(ValueError, "missing or empty ANGLE output"):
                    servo.stage(self.source, self.exe)
                self.assertEqual(self.exe.with_name(first).read_bytes(), b"previous")
                self.assertFalse(self.exe.with_name(second).exists())

    def test_locked_second_file_restores_first_and_can_retry(self):
        replace = os.replace
        for name in servo.DLLS:
            self.exe.with_name(name).write_bytes(b"previous")

        def locked(src, dest):
            if dest.name == servo.DLLS[1]:
                raise PermissionError("loaded")
            replace(src, dest)

        with patch.object(os, "replace", locked), self.assertRaises(PermissionError):
            servo.stage(self.source, self.exe)
        for name in servo.DLLS:
            self.assertEqual(self.exe.with_name(name).read_bytes(), b"previous")
        servo.stage(self.source, self.exe)
        for name in servo.DLLS:
            self.assertEqual(self.exe.with_name(name).read_bytes(), name.encode())

    def test_does_not_overwrite_a_different_cef_bundle(self):
        self.exe.with_name("libcef.dll").touch()
        self.exe.with_name(servo.DLLS[1]).write_bytes(b"bundled by CEF")
        with self.assertRaisesRegex(ValueError, "conflicting bundled file"):
            servo.stage(self.source, self.exe)
        self.assertFalse(self.exe.with_name(servo.DLLS[0]).exists())


if __name__ == "__main__":
    unittest.main()
