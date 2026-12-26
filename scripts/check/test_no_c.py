"""The stand-in for a C compiler leaves its files in the build script's folder, and nowhere else."""

import subprocess
import tempfile
import unittest
from pathlib import Path

ASKED = Path(__file__).resolve().parent / "no_c.sh"


class NoC(unittest.TestCase):
    def test_it_writes_in_the_build_scripts_folder_alone(self):
        for words in (["-c", "x.c", "-o", "{}/x.o"], ["-Fo{}/x.o"], ["-out:{}/x.lib"], ["crs", "{}/x.a"]):
            for folder, code in (("out", 0), ("out/../else", 1)):
                with self.subTest(words=words, folder=folder), tempfile.TemporaryDirectory() as top:
                    for name in ("out", "else"):
                        Path(top, name).mkdir()
                    asked = [word.format(f"{top}/{folder}") for word in words]
                    ran = subprocess.run([str(ASKED), *asked], env={"PATH": "/usr/bin:/bin", "OUT_DIR": f"{top}/out"},
                                         capture_output=True, timeout=10, check=False)
                    self.assertEqual(ran.returncode, code, ran.stderr)
                    left = [str(it.relative_to(top)) for it in Path(top).rglob("x.*")]
                    self.assertEqual([it.startswith("out/") for it in left], [True] if code == 0 else [])


if __name__ == "__main__":
    unittest.main()
