"""Unit tests for scripts/auto-backup.sh with fake tools; no live services touched."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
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
        (self.backup_root / 'world').mkdir(parents=True)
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
elif name == 'tar':
    if '-cf' in args and os.environ.get('FAIL_TAR'):
        sys.exit(2)
    if '-cf' in args:
        out = args[args.index('-cf') + 1]
        with open(out, 'wb') as f:
            f.write(b'FAKE_TAR')
    elif '-czf' in args:
        out = args[args.index('-czf') + 1]
        with open(out, 'wb') as f:
            f.write(b'FAKE_CFG_TAR')
elif name == 'df':
    print('Filesystem 1024-blocks Used Available Capacity Mounted on')
    print('/dev/sda1 100000000 10000000 90000000 10% /')
elif name == 'rclone':
    if args[:1] == ['listremotes']:
        remotes = os.environ.get('FAKE_REMOTES', '')
        if remotes:
            print(remotes)
    elif args[:1] == ['lsf']:
        print(os.environ.get('FAKE_REMOTE_FILES', ''))
'''
        for name in ['docker', 'tar', 'flock', 'df', 'rclone']:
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

    def test_local_mode_saves_world_and_db_and_prunes_beyond_24(self):
        # Seed 25 recent world backups (all within 48h) with strictly increasing mtimes
        world_dir = self.backup_root / 'world'
        now = time.time()
        for i in range(25):
            f = world_dir / f'world-20261201-{i:02d}0000.tar.zst'
            f.write_bytes(b'old')
            mtime = now - (25 - i) * 3600
            os.utime(f, (mtime, mtime))

        result, calls = self.run_backup('local')
        self.assertEqual(result.returncode, 0, result.stderr)

        docker_cmds = [c for c in calls if c[0] == 'docker']
        save_off_idx = next(i for i, c in enumerate(docker_cmds) if 'save-off' in c)
        save_flush_idx = next(i for i, c in enumerate(docker_cmds) if 'save-all flush' in c)
        save_on_idx = next(i for i, c in enumerate(docker_cmds) if 'save-on' in c)
        self.assertLess(save_off_idx, save_flush_idx)
        self.assertLess(save_flush_idx, save_on_idx)

        world_files = sorted(world_dir.glob('world-*.tar.zst'))
        self.assertEqual(len(world_files), 24)
        self.assertEqual(len(list((self.backup_root / 'db').glob('db-*.dump'))), 1)
        self.assertTrue((self.backup_root / 'config/config-latest.tar.gz').exists())

    def test_save_on_runs_even_when_tar_fails(self):
        result, calls = self.run_backup('local', FAIL_TAR='1')
        self.assertNotEqual(result.returncode, 0)
        docker_cmds = [c for c in calls if c[0] == 'docker']
        self.assertTrue(any('save-off' in c for c in docker_cmds))
        self.assertTrue(any('save-on' in c for c in docker_cmds))

    def test_gdrive_skips_cleanly_when_remote_not_configured(self):
        result, calls = self.run_backup('gdrive', FAKE_REMOTES='')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('not configured', result.stdout)
        self.assertFalse(any(c[0] == 'rclone' and c[1] == 'copy' for c in calls))

    def test_gdrive_uploads_latest_and_prunes_with_correct_retention(self):
        (self.backup_root / 'world/world-20261219-120000.tar.zst').write_bytes(b'w')
        (self.backup_root / 'db/db-20261219-120000.dump').write_bytes(b'd')

        result, calls = self.run_backup('gdrive', FAKE_REMOTES='gdrive:')
        self.assertEqual(result.returncode, 0, result.stderr)
        rclone_cmds = [c for c in calls if c[0] == 'rclone']

        self.assertTrue(any(
            c[1] == 'copy' and 'world-20261219-120000.tar.zst' in c[2]
            and c[3] == 'gdrive:oasis-backups/world/' and '--drive-use-trash=false' in c
            for c in rclone_cmds
        ))
        self.assertTrue(any(
            c[1] == 'copy' and 'db-20261219-120000.dump' in c[2]
            and c[3] == 'gdrive:oasis-backups/db/' and '--drive-use-trash=false' in c
            for c in rclone_cmds
        ))
        self.assertTrue(any(
            c[1] == 'delete' and c[2] == 'gdrive:oasis-backups/world'
            and '--min-age' in c and '48h' in c and '--drive-use-trash=false' in c
            for c in rclone_cmds
        ))
        self.assertTrue(any(
            c[1] == 'delete' and c[2] == 'gdrive:oasis-backups/db'
            and '--min-age' in c and '72h' in c and '--drive-use-trash=false' in c
            for c in rclone_cmds
        ))


if __name__ == '__main__':
    unittest.main()
