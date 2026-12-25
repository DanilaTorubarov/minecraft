import importlib.util
import os
import subprocess
import sys
import unittest
from datetime import datetime, timezone
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "wait-for-deploy-time.py"
spec = importlib.util.spec_from_file_location("wait_for_deploy_time", SCRIPT)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

NOW = datetime(2026, 12, 25, 21, 0, tzinfo=timezone.utc)


class DeployTimeTest(unittest.TestCase):
    def test_waits_until_the_named_time(self):
        message = "Merge branch 'x'\n\nDeploy-At: 2026-12-26T03:00+03:00\nCo-Authored-By: A <a@example.test>"
        self.assertEqual(module.seconds_to_wait(message, NOW), 3 * 3600)

    def test_goes_out_at_once_without_a_time_or_after_it(self):
        self.assertEqual(module.seconds_to_wait("Merge branch 'x'", NOW), 0)
        self.assertEqual(module.seconds_to_wait("x\n\nDeploy-At: 2026-12-25T03:00+03:00", NOW), 0)

    def test_never_goes_out_early_by_mistake(self):
        for time in ("3 am", "", "2026-12-26T03:00", "2026-12-27T03:00+03:00",
                     "2026-12-26T03:00+03:00\nDeploy-At: 2026-12-26T01:00+03:00"):
            with self.assertRaises(ValueError, msg=time):
                module.seconds_to_wait(f"x\n\nDeploy-At: {time}", NOW)
        result = subprocess.run([sys.executable, str(SCRIPT)], capture_output=True, text=True,
                                env={**os.environ, "COMMIT_MESSAGE": "x\n\nDeploy-At: soon"})
        self.assertEqual(result.returncode, 1, result.stderr)


if __name__ == "__main__":
    unittest.main()
