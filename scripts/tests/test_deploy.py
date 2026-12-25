"""Deployment failure checks with fake tools; no live services are touched."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


class DeployTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.project = self.base / 'project'
        (self.project / '.git').mkdir(parents=True)
        (self.project / 'scripts').mkdir()
        (self.project / '.env.docker').write_text('TEST_ONLY=1')
        self.bin = self.base / 'bin'
        self.bin.mkdir()
        self.log = self.base / 'commands.jsonl'
        self.sha = 'a' * 40
        tool = '''#!/usr/bin/env python3
import json, os, sys
name = os.path.basename(sys.argv[0])
args = sys.argv[1:]
with open(os.environ['COMMAND_LOG'], 'a') as log:
    log.write(json.dumps([name] + args) + '\\n')
if name == 'git':
    if args[0] == 'status': print(os.environ.get('DIRTY', ''))
    if args[0] == 'rev-parse': print(os.environ['CHECKOUT_SHA'])
    if args[0] == 'ls-tree' and os.environ.get('UNTRACKED_CONFLICT'):
        print(os.environ['UNTRACKED_CONFLICT'])
    if args[0] == 'ls-files' and os.environ.get('TRACKED_PATH'):
        print(os.environ['TRACKED_PATH'])
    if args[0] == 'diff': sys.exit(int(os.environ.get('GAME_DIFF', '1')))
    if args[0] == 'merge-base' and os.environ.get('UNTRUSTED'): sys.exit(1)
if name == 'docker' and 'build' in args and os.environ.get('FAIL_BUILD'):
    sys.exit(17)
'''
        for name in ['git', 'docker', 'flock']:
            path = self.bin / name
            path.write_text(tool)
            path.chmod(0o755)
        plugin = self.project / 'scripts/build-plugin.sh'
        plugin.write_text(tool)
        plugin.chmod(0o755)

    def deploy(self, sha=None, **settings):
        env = dict(os.environ, PATH=f'{self.bin}:{os.environ["PATH"]}',
                   COMMAND_LOG=str(self.log), CHECKOUT_SHA=self.sha)
        env.update(settings)
        result = subprocess.run(
            ['bash', str(Path(__file__).parents[1] / 'deploy.sh'),
             str(self.project), sha if sha is not None else self.sha],
            env=env, text=True, capture_output=True)
        calls = ([json.loads(line) for line in self.log.read_text().splitlines()]
                 if self.log.exists() else [])
        return result, calls

    def test_deploys_tested_commit_and_builds_before_restarting(self):
        result, calls = self.deploy()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(['git', 'merge', '--ff-only', self.sha], calls)
        plugin = next(i for i, call in enumerate(calls) if call[0] == 'build-plugin.sh')
        build = next(i for i, call in enumerate(calls) if call[-2:] == ['build', 'app'])
        up = next(i for i, call in enumerate(calls) if 'up' in call)
        proxy = next(i for i, call in enumerate(calls)
                     if '--force-recreate' in call and call[-1] == 'proxy')
        restart = next(i for i, call in enumerate(calls) if call[-2:] == ['restart', 'purpur'])
        self.assertLess(build, up)
        self.assertLess(plugin, up)
        self.assertLess(up, proxy)
        self.assertLess(proxy, restart)
        velocity = next(i for i, call in enumerate(calls) if call[-2:] == ['restart', 'velocity'])
        self.assertLess(restart, velocity)

    def test_website_release_leaves_the_game_running(self):
        result, calls = self.deploy(GAME_DIFF='0')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(any('restart' in call or call[0] == 'build-plugin.sh' for call in calls))
        self.assertTrue(any(call[-6:] == ['up', '-d', 'db', 'app', 'purpur', 'velocity'] for call in calls))
        diff = next(call for call in calls if call[1] == 'diff')
        self.assertEqual(diff[-4:], ['plugin', 'proxy-plugin', 'mc-config', 'scripts/build-plugin.sh'])
        self.assertEqual((self.project / '.git/oasis-game-commit').read_text().strip(), self.sha)

    def test_unanswered_diff_restarts_the_game(self):
        result, calls = self.deploy(GAME_DIFF='128')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(any(call[-2:] == ['restart', 'purpur'] for call in calls))

    def test_failed_release_is_compared_with_what_the_game_runs(self):
        marker = self.project / '.git/oasis-game-commit'
        marker.write_text('c' * 40)
        result, _ = self.deploy(FAIL_BUILD='1')
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(marker.read_text(), 'c' * 40)
        _, calls = self.deploy()
        diff = next(call for call in calls if call[1] == 'diff')
        self.assertIn('c' * 40, diff)

    def test_proxy_is_force_recreated_so_bind_mounted_caddyfile_changes_apply(self):
        result, calls = self.deploy()
        self.assertEqual(result.returncode, 0, result.stderr)
        proxy = next(call for call in calls if '--force-recreate' in call)
        self.assertEqual(proxy[-3:], ['--no-deps', '--force-recreate', 'proxy'])
        self.assertEqual(
            [call for call in calls if '--force-recreate' in call], [proxy])

    def test_build_failure_leaves_running_services_alone(self):
        result, calls = self.deploy(FAIL_BUILD='1')
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(any('up' in call or 'restart' in call for call in calls))

    def test_dirty_checkout_is_rejected_before_git_mutation(self):
        result, calls = self.deploy(DIRTY=' M compose.yaml')
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(any('fetch' in call or call[0] == 'docker' for call in calls))

    def test_checkout_ahead_of_requested_commit_is_not_deployed(self):
        result, calls = self.deploy(CHECKOUT_SHA='b' * 40)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(any(call[0] == 'docker' for call in calls))

    def test_commit_outside_main_is_rejected(self):
        result, calls = self.deploy(UNTRUSTED='1')
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(any('switch' in call or call[0] == 'docker' for call in calls))

    def test_untracked_file_now_tracked_is_preserved_before_merge(self):
        conflict = 'scripts/new-tool.sh'
        (self.project / conflict).write_text('local copy')
        result, calls = self.deploy(UNTRACKED_CONFLICT=conflict)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(['git', 'merge', '--ff-only', self.sha], calls)
        self.assertFalse((self.project / conflict).exists())
        backups = list((self.project / '.git').glob(
            f'deploy-untracked-*/{conflict}'))
        self.assertEqual([path.read_text() for path in backups], ['local copy'])

    def test_tracked_file_is_never_moved_aside(self):
        conflict = 'scripts/new-tool.sh'
        (self.project / conflict).write_text('committed copy')
        result, _ = self.deploy(UNTRACKED_CONFLICT=conflict,
                                TRACKED_PATH=conflict)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.project / conflict).read_text(), 'committed copy')
        self.assertEqual(
            list((self.project / '.git').glob('deploy-untracked-*')), [])

    def test_invalid_commit_argument_is_rejected_before_commands(self):
        result, calls = self.deploy(sha='main; echo invalid')
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(calls, [])

    def test_deploys_bot_when_token_configured(self):
        result_without, calls_without = self.deploy()
        self.assertEqual(result_without.returncode, 0, result_without.stderr)
        self.assertFalse(any('--profile' in call and 'bot' in call for call in calls_without))

        (self.project / '.env.docker').write_text('TEST_ONLY=1\nDISCORD_BOT_TOKEN=fake-token\n')
        result, calls = self.deploy()
        self.assertEqual(result.returncode, 0, result.stderr)
        bot_build = next(
            i for i, call in enumerate(calls) if call[-4:] == ['--profile', 'bot', 'build', 'bot']
        )
        bot_up = next(
            i for i, call in enumerate(calls) if call[-5:] == ['--profile', 'bot', 'up', '-d', 'bot']
        )
        self.assertLess(bot_build, bot_up)

    def test_deploys_tg_bot_when_token_configured(self):
        (self.project / '.env.docker').write_text('TEST_ONLY=1\nTELEGRAM_BOT_TOKEN=fake-tg-token\n')
        result, calls = self.deploy()
        self.assertEqual(result.returncode, 0, result.stderr)
        tg_build = next(
            i for i, call in enumerate(calls) if call[-4:] == ['--profile', 'tg-bot', 'build', 'tg-bot']
        )
        tg_up = next(
            i for i, call in enumerate(calls) if call[-5:] == ['--profile', 'tg-bot', 'up', '-d', 'tg-bot']
        )
        self.assertLess(tg_build, tg_up)


if __name__ == '__main__':
    unittest.main()
