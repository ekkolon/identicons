"""Unit tests for benchmark-report compatibility and timing comparison."""

import runpy
import unittest
from pathlib import Path

MODULE = runpy.run_path(str(Path(__file__).with_name("compare-benchmarks.py")))
timings, compare, comparable = (MODULE[name] for name in ("timings", "compare", "comparable"))


class Comparison(unittest.TestCase):
    def test_scoped_operations(self):
        text = (
            "Profile AvatarV1\nEdge 32 px\n RGB8 100.0 ns [90.0, 110.0]\n"
            "Edge 64 px\n RGB8 200.0 ns [190.0, 210.0]\n"
            "Profile DenseV1\nEdge 32 px\n RGB8 300.0 ns [290.0, 310.0]\n"
            "Standalone operations\n RGB8 400.0 ns [390.0, 410.0]\n"
        )
        parsed = timings(text)
        self.assertEqual(len(parsed), 4)
        self.assertEqual(parsed["Standalone operations / RGB8"], (400, 390, 410))

    def test_comparison(self):
        before = {"a": (100, 90, 110)}
        after = {"a": (125, 120, 130), "b": (1, 1, 1)}
        self.assertEqual(compare(before, after), [("a", 100, 125, 25)])
        with self.assertRaises(ValueError):
            compare(before, {"b": (1, 1, 1)})

    def test_invalid_timings(self):
        for text in ("", "a 0.0 ns [0.0, 0.0]", "a 5.0 ns [6.0, 7.0]",
                     "a 5.0 ns [4.0, 6.0]\na 5.0 ns [4.0, 6.0]"):
            with self.assertRaises(ValueError):
                timings(text)

    def test_environment(self):
        host = {
            "machine_id": "lab-host", "schema_version": 1, "rustc": "rustc",
            "cargo": "cargo", "system": "Linux", "logical_cpus": 4,
            "affinity": [0], "build_environment": {},
            "cpu": "Architecture: x86_64\nModel name: example",
        }
        comparable(host, {**host, "commit": "different"})
        for key, value in (("machine_id", None), ("rustc", "other"),
                           ("affinity", [1]), ("cpu", "Architecture: aarch64")):
            with self.assertRaises(ValueError):
                comparable(host, {**host, key: value})


if __name__ == "__main__":
    unittest.main()
