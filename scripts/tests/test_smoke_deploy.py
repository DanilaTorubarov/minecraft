"""Unit tests for scripts/smoke-deploy.sh using fake docker and curl commands."""
import gzip
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


class SmokeDeployTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.project = self.base / 'project'

        (self.project / '.env.docker').parent.mkdir(parents=True)
        (self.project / '.env.docker').write_text('SITE_ADDRESS=localhost\n')

        res_dir = self.project / 'plugin/src/main/resources'
        res_dir.mkdir(parents=True)
        (res_dir / 'plugin.yml').write_text("name: LinkBridge\nversion: '1.16.11'\n")

        plugins_dir = self.project / 'mc/purpur/plugins'
        plugins_dir.mkdir(parents=True)
        (plugins_dir / 'LinkBridge-1.16.11.jar').write_bytes(b'fake-jar-bytes')

        logs_dir = self.project / 'mc/purpur/logs'
        logs_dir.mkdir(parents=True)
        (logs_dir / 'latest.log').write_text(
            "[20:00:00 INFO]: Loading server plugins: AuthMe, BlueMap, GrimAC, SkinsRestorer, floodgate, ViaVersion, ViaBackwards\n"
            "[20:00:01 INFO]: [LinkBridge] Enabling LinkBridge v1.16.11\n"
        )

        (self.project / 'mc/purpur/purpur.yml').write_text(
            "world-settings:\n"
            "  default:\n"
            "    mobs:\n"
            "      villager:\n"
            "        lobotomize:\n"
            "          enabled: false\n"
            "          check-interval: 100\n"
        )
        (self.project / 'mc/purpur/spigot.yml').write_text(
            "world-settings:\n"
            "  default:\n"
            "    entity-activation-range:\n"
            "      villagers: 32\n"
            "      tick-inactive-villagers: true\n"
        )

        self.bin = self.base / 'bin'
        self.bin.mkdir()
        fake_docker = self.bin / 'docker'
        fake_docker.write_text(
            "#!/usr/bin/env python3\n"
            "import os, sys\n"
            "if 'ps' in sys.argv:\n"
            "    print('db Up 5 minutes (healthy)')\n"
            "    print(os.environ.get('FAKE_APP_LINE', 'app Up 1 minute (healthy)'))\n"
            "    print('proxy Up 1 minute')\n"
            "    print(os.environ.get('FAKE_PURPUR_LINE', 'purpur Up 1 minute (healthy)'))\n"
            "    print('velocity Up 5 minutes (healthy)')\n"
        )
        fake_docker.chmod(0o755)

        fake_curl = self.bin / 'curl'
        fake_curl.write_text(
            "#!/usr/bin/env python3\n"
            "import os, sys\n"
            "log = os.environ.get('CURL_ARGS_LOG')\n"
            "if log:\n"
            "    with open(log, 'a', encoding='utf-8') as f:\n"
            "        f.write(' '.join(sys.argv[1:]) + '\\n')\n"
            "url = sys.argv[-1]\n"
            "if url.endswith('/api/me'):\n"
            "    sys.stdout.write(os.environ.get('FAKE_ME_CODE', '401'))\n"
            "elif url.endswith('/api/economy') or url.endswith('/api/leaderboards') or url.endswith('/'):\n"
            "    sys.stdout.write('200')\n"
            "else:\n"
            "    sys.stdout.write('404')\n"
        )
        fake_curl.chmod(0o755)

    def run_smoke(self, **extra_env):
        env = dict(
            os.environ,
            PATH=f"{self.bin}:{os.environ['PATH']}",
            SMOKE_WAIT_SECONDS='2',
            SMOKE_SLEEP_SECONDS='1',
        )
        env.update(extra_env)
        return subprocess.run(
            ['bash', str(Path(__file__).parents[1] / 'smoke-deploy.sh'), str(self.project)],
            env=env,
            text=True,
            capture_output=True,
        )

    def test_happy_path_exits_zero(self):
        result = self.run_smoke()
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        self.assertIn('[OK] All post-deploy smoke checks passed.', result.stdout)

    def test_startup_is_found_in_a_rotated_log(self):
        logs = self.project / 'mc/purpur/logs'
        started = 'Starting minecraft server version 26.4.1\n' + (logs / 'latest.log').read_text()
        (logs / 'latest.log').write_text('a new day\n')
        with gzip.open(logs / '2026-12-25-1.log.gz', 'wt') as log:
            log.write(started)
        result = self.run_smoke()
        self.assertEqual(result.returncode, 0, result.stderr)
        # A later start without the plugin must not be excused by the older log.
        (logs / 'latest.log').write_text('Starting minecraft server version 26.4.1\n')
        self.assertNotEqual(self.run_smoke().returncode, 0)

    def test_wrong_api_me_status_fails(self):
        result = self.run_smoke(FAKE_ME_CODE='200')
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('expected 401', result.stderr)

    def test_lobotomized_villagers_in_purpur_yml_fails(self):
        (self.project / 'mc/purpur/purpur.yml').write_text(
            "world-settings:\n"
            "  default:\n"
            "    mobs:\n"
            "      villager:\n"
            "        lobotomize:\n"
            "          enabled: true\n"
        )
        result = self.run_smoke()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('lobotomize', result.stderr)

    def test_missing_plugin_jar_fails(self):
        (self.project / 'mc/purpur/plugins/LinkBridge-1.16.11.jar').unlink()
        result = self.run_smoke()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('Missing installed plugin jar', result.stderr)

    def test_unhealthy_purpur_times_out_and_fails(self):
        result = self.run_smoke(
            SMOKE_WAIT_SECONDS='1',
            SMOKE_SLEEP_SECONDS='1',
            FAKE_PURPUR_LINE='purpur Up 10 seconds (health: starting)',
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('health: starting', result.stderr)
        self.assertIn('Not all required Docker services are healthy/Up', result.stderr)

    def test_public_domain_resolves_to_loopback(self):
        (self.project / '.env.docker').write_text('SITE_ADDRESS=oasisaero.ru\n')
        args_log = self.base / 'curl_args.log'
        result = self.run_smoke(CURL_ARGS_LOG=str(args_log))
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        calls = args_log.read_text(encoding='utf-8').splitlines()
        self.assertEqual(len(calls), 4)
        for line in calls:
            self.assertIn('--resolve oasisaero.ru:443:127.0.0.1', line)


if __name__ == '__main__':
    unittest.main()
