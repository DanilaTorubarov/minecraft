#!/usr/bin/env bash
#
# Automated incremental & deduplicated Minecraft world + Postgres backup script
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
DB_KEEP_WITHIN="${DB_KEEP_WITHIN:-72h}"
DB_RETENTION_MINUTES="${DB_RETENTION_MINUTES:-4320}" # 72h (3 days)
SAVE_FLUSH_WAIT_SECONDS="${SAVE_FLUSH_WAIT_SECONDS:-3}"
UPLOAD_ON_2H="${UPLOAD_ON_2H:-0}"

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
tmp_files=()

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

dump_db_local() {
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

run_local_backup() {
  echo "[$(date -Is)] Starting incremental local restic backup"

  # 1. Database dump (keeps 3 days locally)
  dump_db_local
  find "$DB_DIR" -maxdepth 1 -type f -name 'db-2*.dump' -mmin +"$DB_RETENTION_MINUTES" -delete || true

  # 2. Incremental hot world backup into local restic repository
  backup_world_to_repo "$RESTIC_LOCAL_REPO"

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

  # 4. Prune local restic repo (keep 2 days / up to 24 snapshots)
  restic -r "$RESTIC_LOCAL_REPO" forget \
    --tag world \
    --keep-last "$WORLD_KEEP_LAST" \
    --keep-within "$WORLD_KEEP_WITHIN" \
    --prune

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
  restic -r "$RESTIC_GDRIVE_REPO" backup --tag db "$DB_DIR/db-latest.dump"

  # 2. Incremental hot world backup directly to Google Drive (only changed blocks transferred)
  backup_world_to_repo "$RESTIC_GDRIVE_REPO"

  # 3. Prune Google Drive snapshots: world > 48h (cap 24), db > 72h
  restic -r "$RESTIC_GDRIVE_REPO" forget \
    --tag world \
    --keep-within "$WORLD_KEEP_WITHIN" \
    --keep-last "$WORLD_KEEP_LAST"
  restic -r "$RESTIC_GDRIVE_REPO" forget \
    --tag db \
    --keep-within "$DB_KEEP_WITHIN"
  restic -r "$RESTIC_GDRIVE_REPO" prune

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
