"""Unit tests for restic-based scripts/auto-backup.sh with fake tools; no live services touched."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


class AutoBackupTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.project = self.base / 'project'
        (self.project / 'mc/purpur/world').mkdir(parents=True)
        (self.project / '.env.docker').write_text('TEST=1\n')
        self.backup_root = self.base / 'backups'
        (self.backup_root / 'db').mkdir(parents=True)
        self.bin = self.base / 'bin'
        self.bin.mkdir()
        self.log = self.base / 'commands.jsonl'

        tool = '''#!/usr/bin/env python3
import json, os, sys
name = os.path.basename(sys.argv[0])
args = sys.argv[1:]
with open(os.environ['COMMAND_LOG'], 'a') as log:
    log.write(json.dumps([name] + args) + '\\n')
if name == 'docker':
    if args[:2] == ['inspect', '-f']:
        print('true')
    elif 'pg_dump' in args:
        sys.stdout.write('FAKE_PG_DUMP')
elif name == 'restic':
    if 'backup' in args and os.environ.get('FAIL_RESTIC'):
        sys.exit(1)
elif name == 'tar':
    if '-czf' in args:
        out = args[args.index('-czf') + 1]
        with open(out, 'wb') as f:
            f.write(b'FAKE_CFG_TAR')
elif name == 'rclone':
    if args[:1] == ['listremotes']:
        remotes = os.environ.get('FAKE_REMOTES', '')
        if remotes:
            print(remotes)
'''
        for name in ['docker', 'restic', 'tar', 'flock', 'rclone']:
            path = self.bin / name
            path.write_text(tool)
            path.chmod(0o755)

    def run_backup(self, mode='local', **settings):
        env = dict(
            os.environ,
            PATH=f'{self.bin}:{os.environ["PATH"]}',
            COMMAND_LOG=str(self.log),
            BACKUP_ENV_FILE=str(self.base / 'no-such.env'),
            PROJECT_DIR=str(self.project),
            BACKUP_ROOT=str(self.backup_root),
            SAVE_FLUSH_WAIT_SECONDS='0',
        )
        env.update(settings)
        script = Path(__file__).parents[1] / 'auto-backup.sh'
        result = subprocess.run(
            ['bash', str(script), mode],
            env=env,
            text=True,
            capture_output=True,
        )
        calls = (
            [json.loads(line) for line in self.log.read_text().splitlines()]
            if self.log.exists()
            else []
        )
        return result, calls

    def test_local_mode_runs_hot_restic_backup_and_prunes_to_24_and_48h(self):
        result, calls = self.run_backup('local')
        self.assertEqual(result.returncode, 0, result.stderr)

        docker_cmds = [c for c in calls if c[0] == 'docker']
        save_off_idx = next(i for i, c in enumerate(docker_cmds) if 'save-off' in c)
        save_flush_idx = next(i for i, c in enumerate(docker_cmds) if 'save-all flush' in c)
        save_on_idx = next(i for i, c in enumerate(docker_cmds) if 'save-on' in c)
        self.assertLess(save_off_idx, save_flush_idx)
        self.assertLess(save_flush_idx, save_on_idx)

        restic_cmds = [c for c in calls if c[0] == 'restic']
        self.assertTrue(any('backup' in c and '--tag' in c and 'world' in c for c in restic_cmds))
        self.assertTrue(any(
            'forget' in c and '--keep-last' in c and '24' in c and '--keep-within' in c and '48h' in c and '--prune' in c
            for c in restic_cmds
        ))
        self.assertTrue((self.backup_root / 'db/db-latest.dump').exists())
        self.assertTrue((self.backup_root / 'config/config-latest.tar.gz').exists())

    def test_save_on_runs_even_when_restic_fails(self):
        result, calls = self.run_backup('local', FAIL_RESTIC='1')
        self.assertNotEqual(result.returncode, 0)
        docker_cmds = [c for c in calls if c[0] == 'docker']
        self.assertTrue(any('save-off' in c for c in docker_cmds))
        self.assertTrue(any('save-on' in c for c in docker_cmds))

    def test_gdrive_skips_cleanly_when_remote_not_configured(self):
        result, calls = self.run_backup('gdrive', FAKE_REMOTES='')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('not configured', result.stdout)
        self.assertFalse(any(c[0] == 'restic' for c in calls))

    def test_gdrive_runs_incremental_restic_backup_and_prunes_world_48h_and_db_72h(self):
        (self.backup_root / 'db/db-latest.dump').write_bytes(b'd')

        result, calls = self.run_backup('gdrive', FAKE_REMOTES='gdrive:')
        self.assertEqual(result.returncode, 0, result.stderr)
        restic_cmds = [c for c in calls if c[0] == 'restic']

        self.assertTrue(any(
            'rclone:gdrive:oasis-restic' in c and 'backup' in c and 'db' in c
            for c in restic_cmds
        ))
        self.assertTrue(any(
            'rclone:gdrive:oasis-restic' in c and 'backup' in c and 'world' in c
            for c in restic_cmds
        ))
        self.assertTrue(any(
            'rclone:gdrive:oasis-restic' in c and 'forget' in c and 'world' in c and '48h' in c
            for c in restic_cmds
        ))
        self.assertTrue(any(
            'rclone:gdrive:oasis-restic' in c and 'forget' in c and 'db' in c and '72h' in c
            for c in restic_cmds
        ))
        self.assertTrue(any(
            'rclone:gdrive:oasis-restic' in c and 'prune' in c
            for c in restic_cmds
        ))


if __name__ == '__main__':
    unittest.main()
