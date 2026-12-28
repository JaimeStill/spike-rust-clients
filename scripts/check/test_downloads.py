"""What CI downloads is held to a time and tried again, from another mirror or from the start, and fails if it never comes."""

import subprocess
import tempfile
import unittest
from pathlib import Path

TOP = Path(__file__).resolve().parents[2]
MIRRORS = "http://azure.archive.ubuntu.com/ubuntu/\tpriority:1\nhttps://archive.ubuntu.com/ubuntu/\tpriority:2\n"
# As the real one, but for the time it gives: one second.
TIMEOUT = 'shift 2; exec /usr/bin/timeout --kill-after=1 1 "$@"'


class Downloads(unittest.TestCase):
    def ran(self, tools, *command):
        """How a script ended with these in the place of the system's tools, and what they wrote down."""
        with tempfile.TemporaryDirectory() as name:
            top = Path(name)
            for tool, body in {"timeout": TIMEOUT, "sudo": 'exec "$@"', **tools}.items():
                path = top / "cmdline-tools/latest/bin" / tool if tool == "sdkmanager" else top / tool
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(f"#!/bin/bash\n{body}\n")
                path.chmod(0o755)
            (top / "mirrors").write_text(MIRRORS)
            (top / "did").write_text("")
            env = {"PATH": f"{top}:/usr/bin:/bin", "HERE": name, "APT_MIRRORS": f"{top}/mirrors", "ANDROID_HOME": name}
            done = subprocess.run(command, env=env, cwd=name, capture_output=True, text=True, timeout=30, check=False)
            return done.returncode, (top / "did").read_text().splitlines(), (top / "mirrors").read_text()

    def apt(self, body):
        tool = f'echo "${{@: -1}} $*" >>"$HERE/did"\ncase "$*" in *--download-only*) {body} ;; esac'
        return self.ran({"apt-get": tool}, TOP / "scripts/ci/apt.sh", "one", "two")

    def test_a_download_that_comes_is_installed_from_what_came(self):
        code, did, mirrors = self.apt("true")
        self.assertEqual((code, len(did), mirrors), (0, 3, MIRRORS))
        self.assertIn("--no-download one two", did[2])

    def test_a_mirror_that_crawls_is_left(self):
        code, did, mirrors = self.apt('grep -q azure "$HERE/mirrors" && sleep 20 || true')
        self.assertEqual((code, len(did)), (0, 5), did)
        self.assertNotIn("azure", mirrors)
        self.assertIn("archive.ubuntu.com", mirrors)

    def test_what_never_comes_is_not_installed(self):
        code, did, _ = self.apt("exit 1")
        self.assertNotEqual(code, 0)
        self.assertEqual([it for it in did if "--no-download" in it], [])

    def sdk(self, body):
        return self.ran({"sdkmanager": f'echo "$*" >>"$HERE/did"\n{body}'},
                        TOP / "bakeoff/egui-android/ci/sdk.sh", "log", "an image")

    def test_a_broken_archive_is_fetched_anew(self):
        # It is kept, and what is kept is unpacked again, as sdkmanager does.
        kept = '[ -e "$HERE/.downloadIntermediates/image" ] && exit 1\n[ "$(wc -l <"$HERE/did")" = 1 ] || exit 0\n'
        kept += 'mkdir "$HERE/.downloadIntermediates"; touch "$HERE/.downloadIntermediates/image"; exit 1'
        self.assertEqual(self.sdk(kept)[:2], (0, ["--install an image"] * 2))

    def test_an_image_that_hangs_is_ended_and_one_that_never_comes_fails(self):
        self.assertEqual(self.sdk('[ "$(wc -l <"$HERE/did")" != 1 ] || sleep 20')[:2], (0, ["--install an image"] * 2))
        self.assertEqual(self.sdk("exit 1")[:2], (1, ["--install an image"] * 3))


if __name__ == "__main__":
    unittest.main()
