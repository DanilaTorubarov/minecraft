#!/usr/bin/env bash
#
# Automated incremental & deduplicated Minecraft world, plugin data and Postgres
# backup script
# powered by restic (local repository every 2h + Google Drive via rclone daily).
#
# Usage:
#   ./scripts/auto-backup.sh [local|gdrive]
#
set -euo pipefail

BACKUP_ENV_FILE="${BACKUP_ENV_FILE:-/etc/oasis-backup.env}"
if [[ -r "$BACKUP_ENV_FILE" ]]; then
  # shellcheck source=/dev/null
  source "$BACKUP_ENV_FILE"
fi

PROJECT_DIR="${PROJECT_DIR:-/home/cyclicoff/minecraft}"
BACKUP_ROOT="${BACKUP_ROOT:-/home/cyclicoff/backups}"
PURPUR_CONTAINER="${PURPUR_CONTAINER:-minecraft-purpur-1}"
DB_CONTAINER="${DB_CONTAINER:-minecraft-db-1}"
DB_NAME="${DB_NAME:-project_db}"
DB_USER="${DB_USER:-postgres}"

RESTIC_PASSWORD_FILE="${RESTIC_PASSWORD_FILE:-/home/cyclicoff/.config/oasis-restic.pass}"
RESTIC_LOCAL_REPO="${RESTIC_LOCAL_REPO:-$BACKUP_ROOT/restic-repo}"
RCLONE_REMOTE="${RCLONE_REMOTE:-gdrive}"
RESTIC_GDRIVE_REPO="${RESTIC_GDRIVE_REPO:-rclone:${RCLONE_REMOTE}:oasis-restic}"

WORLD_KEEP_WITHIN="${WORLD_KEEP_WITHIN:-48h}"
WORLD_KEEP_LAST="${WORLD_KEEP_LAST:-24}"
# Older than that, one world a day and one a week are kept, so damage noticed after
# two days can still be undone. restic stores only changed blocks.
WORLD_KEEP_DAILY="${WORLD_KEEP_DAILY:-14}"
WORLD_KEEP_WEEKLY="${WORLD_KEEP_WEEKLY:-4}"
GDRIVE_WORLD_KEEP_DAILY="${GDRIVE_WORLD_KEEP_DAILY:-7}"
GDRIVE_WORLD_KEEP_WEEKLY="${GDRIVE_WORLD_KEEP_WEEKLY:-2}"
DB_KEEP_WITHIN="${DB_KEEP_WITHIN:-72h}"
DB_KEEP_DAILY="${DB_KEEP_DAILY:-30}"
DB_KEEP_WEEKLY="${DB_KEEP_WEEKLY:-12}"
# A snapshot with this tag is never removed by the cleanup.
KEEP_TAG="${KEEP_TAG:-release-clean-25dec}"
DB_RETENTION_MINUTES="${DB_RETENTION_MINUTES:-4320}" # 72h (3 days)
SAVE_FLUSH_WAIT_SECONDS="${SAVE_FLUSH_WAIT_SECONDS:-3}"
UPLOAD_ON_2H="${UPLOAD_ON_2H:-0}"
# Plugin data (in-game passwords, graves, permissions, NPCs) is tiny, so keep it longer.
PLUGINS_KEEP_WITHIN="${PLUGINS_KEEP_WITHIN:-14d}"

export RESTIC_PASSWORD_FILE
export RCLONE_DRIVE_USE_TRASH=false

MODE="${1:-local}"
if [[ "$MODE" != "local" && "$MODE" != "gdrive" ]]; then
  echo "usage: $0 [local|gdrive]" >&2
  exit 1
fi

DB_DIR="$BACKUP_ROOT/db"
CONFIG_DIR="$BACKUP_ROOT/config"
LOG_DIR="$BACKUP_ROOT/logs"
mkdir -p "$DB_DIR" "$CONFIG_DIR" "$LOG_DIR"

exec 9>"$BACKUP_ROOT/.backup.lock"
if ! flock -n 9; then
  echo "[$(date -Is)] Another backup is already running; skipping."
  exit 0
fi

save_disabled=0
failed_parts=""
tmp_files=()
step="start"
completed=0

env_value() {
  sed -n "s/^$1=//p" "$PROJECT_DIR/.env.docker" 2>/dev/null | tail -n 1 | tr -d "\"'\r"
}

# The bot token goes to curl on stdin: arguments are visible to every user of the host.
alert_telegram() {
  local text="$1" token owner
  token="$(env_value TELEGRAM_BOT_TOKEN)"
  [[ -n "$token" ]] || return 0
  for owner in $(env_value TELEGRAM_OWNER_IDS | tr ',' ' '); do
    printf 'url = "https://api.telegram.org/bot%s/sendMessage"\n' "$token" |
      curl --config - --silent --show-error --fail --max-time 20 --output /dev/null \
        --data-urlencode "chat_id=$owner" --data-urlencode "text=$text" || true
  done
}

# Writes the result to the panel's log. From there it reaches the website, Discord and
# Telegram, and the panel raises its own alert when results stop coming.
record_result() {
  timeout 20 docker exec -i "$DB_CONTAINER" psql -X -q -v ON_ERROR_STOP=1 \
    -v event="$1" -v level="$2" -v detail="$3" -U "$DB_USER" "$DB_NAME" >/dev/null 2>&1 <<'SQL'
INSERT INTO audit_log (event, detail, category, level) VALUES (:'event', :'detail', 'server', :'level');
SQL
}

report_result() {
  local rc="$1" detail
  if [[ "$rc" -eq 0 ]]; then
    [[ "$completed" -eq 1 ]] || return 0
    # Only the local run counts as the regular backup the panel waits for.
    local event="backup_ok"
    [[ "$MODE" == "gdrive" ]] && event="backup_offsite_ok"
    record_result "$event" info "$MODE" || echo "[$(date -Is)] Could not record the result in the panel log." >&2
    return 0
  fi
  detail="$MODE backup failed at step: $step (exit code $rc)"
  record_result backup_failed error "$detail" || alert_telegram "Oasis Aero: $detail"
}

cleanup() {
  local rc=$?
  trap - EXIT
  if [[ "$save_disabled" -eq 1 ]]; then
    timeout 10 docker exec "$PURPUR_CONTAINER" mc-send-to-console save-on >/dev/null 2>&1 || true
    save_disabled=0
  fi
  for f in "${tmp_files[@]:-}"; do
    [[ -n "$f" && -f "$f" ]] && rm -f "$f" || true
  done
  report_result "$rc" || true
  exit "$rc"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

is_purpur_running() {
  local running=""
  running="$(docker inspect -f '{{.State.Running}}' "$PURPUR_CONTAINER" 2>/dev/null || true)"
  [[ "$running" == "true" ]]
}

collect_world_paths() {
  local purpur_data="$PROJECT_DIR/mc/purpur"
  world_paths=()
  if [[ -d "$purpur_data" ]]; then
    while IFS= read -r entry; do
      [[ -n "$entry" ]] && world_paths+=("$entry")
    done < <(find "$purpur_data" -maxdepth 1 -mindepth 1 -type d -name 'world*' | sort)
  fi
}

backup_world_to_repo() {
  local repo="$1"
  step="world"
  collect_world_paths
  if [[ "${#world_paths[@]}" -eq 0 ]]; then
    echo "[$(date -Is)] No world* directories found in $PROJECT_DIR/mc/purpur; skipping world backup."
    return 0
  fi

  if is_purpur_running; then
    timeout 10 docker exec "$PURPUR_CONTAINER" mc-send-to-console save-off >/dev/null 2>&1 || true
    save_disabled=1
    timeout 10 docker exec "$PURPUR_CONTAINER" mc-send-to-console "save-all flush" >/dev/null 2>&1 || true
    if [[ "$SAVE_FLUSH_WAIT_SECONDS" -gt 0 ]]; then
      sleep "$SAVE_FLUSH_WAIT_SECONDS"
    fi
  fi

  local rc=0
  restic -r "$repo" backup \
    --tag world \
    --exclude '*/session.lock' \
    "${world_paths[@]}" || rc=$?

  if [[ "$save_disabled" -eq 1 ]]; then
    timeout 10 docker exec "$PURPUR_CONTAINER" mc-send-to-console save-on >/dev/null 2>&1 || true
    save_disabled=0
  fi

  # restic exit code 3 = completed with warning (e.g. a file vanished during hot read)
  if [[ "$rc" -ne 0 && "$rc" -ne 3 ]]; then
    echo "[$(date -Is)] restic world backup failed with exit code $rc" >&2
    exit "$rc"
  fi
}

# AuthMe and GravesSystem keep SQLite files open and write to them at any moment,
# so a plain file copy can be torn. SQLite's own backup API gives a clean copy.
snapshot_plugin_databases() {
  local plugins="$1" stage="$2"
  python3 - "$plugins" "$stage" <<'PY'
import pathlib, shutil, sqlite3, sys

plugins, stage = map(pathlib.Path, sys.argv[1:])
failed = False
if stage.exists():
    shutil.rmtree(stage)
stage.mkdir(mode=0o700, parents=True)
for source in sorted(plugins.glob('*/**/*.db')):
    with open(source, 'rb') as handle:
        if handle.read(16) != b'SQLite format 3\0':
            continue  # e.g. LuckPerms' H2 store, copied as a file
    target = stage / source.relative_to(plugins)
    target.parent.mkdir(parents=True, exist_ok=True)
    try:
        live = sqlite3.connect(f'{source.resolve().as_uri()}?mode=ro', uri=True, timeout=20)
        copy = sqlite3.connect(target)
        live.backup(copy)
        ok = copy.execute('PRAGMA integrity_check').fetchone()[0]
        copy.close()
        live.close()
        if ok != 'ok':
            raise sqlite3.DatabaseError(ok)
    except sqlite3.Error as error:
        print(f'could not copy {source}: {error}', file=sys.stderr)
        failed = True
sys.exit(failed)
PY
}

# A problem here is reported by the exit code but never stops the world, database
# or off-site backup. Restore the *.db files from the plugin-db copy, not the raw ones.
backup_plugins_to_repo() {
  local repo="$1" data="$PROJECT_DIR/mc/purpur"
  step="plugins"
  [[ -d "$data/plugins" ]] || return 0
  local stage="$BACKUP_ROOT/plugin-db"
  if ! snapshot_plugin_databases "$data/plugins" "$stage"; then
    echo "[$(date -Is)] WARNING: a plugin database could not be copied cleanly" >&2
    failed_parts+=" plugins"
  fi

  local paths=("$data/plugins" "$stage") item
  for item in ops.json whitelist.json banned-players.json banned-ips.json; do
    [[ -f "$data/$item" ]] && paths+=("$data/$item")
  done
  # Jars and libraries are downloaded again; the two secrets come from .env.docker
  # and mc-init.sh and stay out of the off-site copy.
  local rc=0
  restic -r "$repo" backup \
    --tag plugins \
    --exclude '*.jar' \
    --exclude '*.jar.disabled' \
    --exclude "$data/plugins/*/libs" \
    --exclude "$data/plugins/.paper-remapped" \
    --exclude "$data/plugins/AuthMe/authme.log" \
    --exclude "$data/plugins/LinkBridge/config.yml" \
    --exclude "$data/plugins/floodgate/key.pem" \
    "${paths[@]}" || rc=$?
  if [[ "$rc" -ne 0 && "$rc" -ne 3 ]]; then
    echo "[$(date -Is)] WARNING: restic plugin backup failed with exit code $rc" >&2
    failed_parts+=" plugins"
    return 0
  fi
  # Group by tag only: the path list changes when a file such as ops.json appears.
  restic -r "$repo" forget --tag plugins --group-by host,tags \
    --keep-within "$PLUGINS_KEEP_WITHIN" || failed_parts+=" plugins"
}

dump_db_local() {
  step="database dump"
  local ts
  ts="$(date +%Y%m%d-%H%M%S)"
  local db_tmp="$DB_DIR/.db-$ts.dump.tmp"
  local db_out="$DB_DIR/db-$ts.dump"
  tmp_files+=("$db_tmp")
  docker exec "$DB_CONTAINER" pg_dump -U "$DB_USER" -Fc "$DB_NAME" > "$db_tmp"
  mv "$db_tmp" "$db_out"
  cp -f "$db_out" "$DB_DIR/db-latest.dump"
  echo "[$(date -Is)] DB backup written: $db_out"
}

forget_old_databases() {
  restic -r "$1" forget \
    --tag db \
    --keep-tag "$KEEP_TAG" \
    --keep-within "$DB_KEEP_WITHIN" \
    --keep-daily "$DB_KEEP_DAILY" \
    --keep-weekly "$DB_KEEP_WEEKLY"
}

run_local_backup() {
  echo "[$(date -Is)] Starting incremental local restic backup"

  # 1. Database dump (files for 3 days, older ones in the restic repository)
  dump_db_local
  # The dump file itself is already safe; a problem here must not stop the world backup.
  if ! restic -r "$RESTIC_LOCAL_REPO" backup --tag db "$DB_DIR/db-latest.dump" ||
    ! forget_old_databases "$RESTIC_LOCAL_REPO"; then
    echo "[$(date -Is)] WARNING: the database history was not updated" >&2
    failed_parts+=" database-history"
  fi
  find "$DB_DIR" -maxdepth 1 -type f -name 'db-2*.dump' -mmin +"$DB_RETENTION_MINUTES" -delete || true

  # 2. Incremental hot world backup into local restic repository
  backup_world_to_repo "$RESTIC_LOCAL_REPO"
  backup_plugins_to_repo "$RESTIC_LOCAL_REPO"

  step="config"
  # 3. Local config snapshot (secrets stay local-only)
  local cfg_items=()
  for item in .env.docker compose.override.yaml caddy-local; do
    [[ -e "$PROJECT_DIR/$item" ]] && cfg_items+=("$item")
  done
  if [[ "${#cfg_items[@]}" -gt 0 ]]; then
    local cfg_tmp="$CONFIG_DIR/.config-latest.tar.gz.tmp"
    local cfg_out="$CONFIG_DIR/config-latest.tar.gz"
    tmp_files+=("$cfg_tmp")
    tar -czf "$cfg_tmp" -C "$PROJECT_DIR" "${cfg_items[@]}"
    chmod 600 "$cfg_tmp"
    mv "$cfg_tmp" "$cfg_out"
  fi

  # 4. Prune local restic repo
  step="cleanup"
  restic -r "$RESTIC_LOCAL_REPO" forget \
    --tag world \
    --keep-tag "$KEEP_TAG" \
    --keep-daily "$WORLD_KEEP_DAILY" \
    --keep-weekly "$WORLD_KEEP_WEEKLY" \
    --keep-last "$WORLD_KEEP_LAST" \
    --keep-within "$WORLD_KEEP_WITHIN" \
    --prune

  completed=1
  echo "[$(date -Is)] Local incremental backup complete."
}

run_gdrive_sync() {
  if ! command -v rclone >/dev/null 2>&1; then
    echo "[$(date -Is)] rclone is not installed; skipping Google Drive sync."
    exit 0
  fi
  if ! rclone listremotes 2>/dev/null | grep -Fxq "${RCLONE_REMOTE}:"; then
    echo "rclone remote '${RCLONE_REMOTE}' is not configured yet; skipping Google Drive sync."
    exit 0
  fi

  echo "[$(date -Is)] Starting incremental Google Drive restic backup ($RESTIC_GDRIVE_REPO)"

  # 1. Ensure fresh DB dump exists and upload incrementally
  if [[ ! -f "$DB_DIR/db-latest.dump" ]]; then
    dump_db_local
  fi
  step="Google Drive database"
  restic -r "$RESTIC_GDRIVE_REPO" backup --tag db "$DB_DIR/db-latest.dump"

  # 2. Incremental hot world backup directly to Google Drive (only changed blocks transferred)
  backup_world_to_repo "$RESTIC_GDRIVE_REPO"
  backup_plugins_to_repo "$RESTIC_GDRIVE_REPO"

  # 3. Prune Google Drive snapshots
  step="Google Drive cleanup"
  restic -r "$RESTIC_GDRIVE_REPO" forget \
    --tag world \
    --keep-tag "$KEEP_TAG" \
    --keep-daily "$GDRIVE_WORLD_KEEP_DAILY" \
    --keep-weekly "$GDRIVE_WORLD_KEEP_WEEKLY" \
    --keep-within "$WORLD_KEEP_WITHIN" \
    --keep-last "$WORLD_KEEP_LAST"
  forget_old_databases "$RESTIC_GDRIVE_REPO"
  restic -r "$RESTIC_GDRIVE_REPO" prune

  completed=1
  echo "[$(date -Is)] Google Drive incremental backup complete."
}

if [[ "$MODE" == "local" ]]; then
  run_local_backup
  if [[ "$UPLOAD_ON_2H" == "1" ]]; then
    run_gdrive_sync
  fi
else
  run_gdrive_sync
fi

if [[ -n "$failed_parts" ]]; then
  step="incomplete:$failed_parts"
  echo "[$(date -Is)] Finished, but the backup is incomplete:$failed_parts" >&2
  exit 1
fi
