#!/usr/bin/env bash
#
# Automated hot Minecraft world & Postgres backup script with local retention
# and optional Google Drive upload via rclone.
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

WORLD_RETENTION_MINUTES="${WORLD_RETENTION_MINUTES:-2880}" # 48h (2 days)
WORLD_MAX_COUNT="${WORLD_MAX_COUNT:-24}"                   # 24 two-hourly backups
DB_RETENTION_MINUTES="${DB_RETENTION_MINUTES:-4320}"       # 72h (3 days)
MIN_FREE_GB="${MIN_FREE_GB:-15}"
SAVE_FLUSH_WAIT_SECONDS="${SAVE_FLUSH_WAIT_SECONDS:-3}"

RCLONE_REMOTE="${RCLONE_REMOTE:-gdrive}"
RCLONE_BASE_PATH="${RCLONE_BASE_PATH:-oasis-backups}"
GDRIVE_WORLD_MAX_AGE="${GDRIVE_WORLD_MAX_AGE:-48h}"
GDRIVE_DB_MAX_AGE="${GDRIVE_DB_MAX_AGE:-72h}"
UPLOAD_ON_2H="${UPLOAD_ON_2H:-0}"

MODE="${1:-local}"
if [[ "$MODE" != "local" && "$MODE" != "gdrive" ]]; then
  echo "usage: $0 [local|gdrive]" >&2
  exit 1
fi

WORLD_DIR="$BACKUP_ROOT/world"
DB_DIR="$BACKUP_ROOT/db"
CONFIG_DIR="$BACKUP_ROOT/config"
LOG_DIR="$BACKUP_ROOT/logs"
mkdir -p "$WORLD_DIR" "$DB_DIR" "$CONFIG_DIR" "$LOG_DIR"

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

run_local_backup() {
  local ts
  ts="$(date +%Y%m%d-%H%M%S)"
  echo "[$(date -Is)] Starting local backup ($ts)"

  # 1. Database backup
  local db_tmp="$DB_DIR/.db-$ts.dump.tmp"
  local db_out="$DB_DIR/db-$ts.dump"
  tmp_files+=("$db_tmp")
  docker exec "$DB_CONTAINER" pg_dump -U "$DB_USER" -Fc "$DB_NAME" > "$db_tmp"
  mv "$db_tmp" "$db_out"
  echo "[$(date -Is)] DB backup written: $db_out"

  # 2. Hot Minecraft world backup
  local purpur_data="$PROJECT_DIR/mc/purpur"
  local world_dirs=()
  if [[ -d "$purpur_data" ]]; then
    while IFS= read -r entry; do
      [[ -n "$entry" ]] && world_dirs+=("$entry")
    done < <(find "$purpur_data" -maxdepth 1 -mindepth 1 -type d -name 'world*' -exec basename {} \; | sort)
  fi

  if [[ "${#world_dirs[@]}" -gt 0 ]]; then
    if is_purpur_running; then
      timeout 10 docker exec "$PURPUR_CONTAINER" mc-send-to-console save-off >/dev/null 2>&1 || true
      save_disabled=1
      timeout 10 docker exec "$PURPUR_CONTAINER" mc-send-to-console "save-all flush" >/dev/null 2>&1 || true
      if [[ "$SAVE_FLUSH_WAIT_SECONDS" -gt 0 ]]; then
        sleep "$SAVE_FLUSH_WAIT_SECONDS"
      fi
    fi

    local world_tmp="$WORLD_DIR/.world-$ts.tar.zst.tmp"
    local world_out="$WORLD_DIR/world-$ts.tar.zst"
    tmp_files+=("$world_tmp")

    local tar_rc=0
    tar --warning=no-file-changed --ignore-failed-read \
      --exclude='*/session.lock' \
      -I 'zstd -T2 -3' \
      -cf "$world_tmp" \
      -C "$purpur_data" "${world_dirs[@]}" || tar_rc=$?

    if [[ "$save_disabled" -eq 1 ]]; then
      timeout 10 docker exec "$PURPUR_CONTAINER" mc-send-to-console save-on >/dev/null 2>&1 || true
      save_disabled=0
    fi

    if [[ "$tar_rc" -gt 1 ]]; then
      echo "[$(date -Is)] tar failed with exit code $tar_rc" >&2
      exit "$tar_rc"
    fi
    mv "$world_tmp" "$world_out"
    echo "[$(date -Is)] World backup written: $world_out"
  else
    echo "[$(date -Is)] No world* directories found in $purpur_data; skipping world archive."
  fi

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

  # 4. Local retention pruning
  find "$WORLD_DIR" -maxdepth 1 -type f -name 'world-*.tar.zst' -mmin +"$WORLD_RETENTION_MINUTES" -delete || true
  local count=0
  while IFS= read -r f; do
    [[ -z "$f" ]] && continue
    count=$((count + 1))
    if [[ "$count" -gt "$WORLD_MAX_COUNT" ]]; then
      rm -f "$f"
    fi
  done < <(ls -1t "$WORLD_DIR"/world-*.tar.zst 2>/dev/null || true)

  # Disk-space safety guard
  while true; do
    local avail_gb=0
    avail_gb="$(df -Pk "$BACKUP_ROOT" | awk 'NR==2 {print int($4/1024/1024)}')"
    if [[ "${avail_gb:-0}" -ge "$MIN_FREE_GB" ]]; then
      break
    fi
    local world_count=0
    world_count="$(ls -1 "$WORLD_DIR"/world-*.tar.zst 2>/dev/null | wc -l | tr -d ' ')"
    if [[ "${world_count:-0}" -le 2 ]]; then
      break
    fi
    local oldest=""
    oldest="$(ls -1tr "$WORLD_DIR"/world-*.tar.zst 2>/dev/null | head -n 1 || true)"
    [[ -z "$oldest" ]] && break
    echo "[$(date -Is)] Low disk (${avail_gb}G < ${MIN_FREE_GB}G); pruning oldest world backup: $oldest"
    rm -f "$oldest"
  done

  find "$DB_DIR" -maxdepth 1 -type f -name 'db-*.dump' -mmin +"$DB_RETENTION_MINUTES" -delete || true
  echo "[$(date -Is)] Local backup complete."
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

  local newest_world=""
  local newest_db=""
  newest_world="$(ls -1t "$WORLD_DIR"/world-*.tar.zst 2>/dev/null | head -n 1 || true)"
  newest_db="$(ls -1t "$DB_DIR"/db-*.dump 2>/dev/null | head -n 1 || true)"

  if [[ -z "$newest_world" && -z "$newest_db" ]]; then
    run_local_backup
    newest_world="$(ls -1t "$WORLD_DIR"/world-*.tar.zst 2>/dev/null | head -n 1 || true)"
    newest_db="$(ls -1t "$DB_DIR"/db-*.dump 2>/dev/null | head -n 1 || true)"
  fi

  if [[ -n "$newest_world" ]]; then
    rclone copy "$newest_world" "${RCLONE_REMOTE}:${RCLONE_BASE_PATH}/world/" --drive-use-trash=false
  fi
  if [[ -n "$newest_db" ]]; then
    rclone copy "$newest_db" "${RCLONE_REMOTE}:${RCLONE_BASE_PATH}/db/" --drive-use-trash=false
  fi

  # Remote retention cleanup without consuming Drive Trash quota
  rclone delete "${RCLONE_REMOTE}:${RCLONE_BASE_PATH}/world" --min-age "$GDRIVE_WORLD_MAX_AGE" --drive-use-trash=false
  rclone delete "${RCLONE_REMOTE}:${RCLONE_BASE_PATH}/db" --min-age "$GDRIVE_DB_MAX_AGE" --drive-use-trash=false

  local overflow_start=$((WORLD_MAX_COUNT + 1))
  while IFS= read -r old_remote; do
    [[ -z "$old_remote" ]] && continue
    rclone deletefile "${RCLONE_REMOTE}:${RCLONE_BASE_PATH}/world/${old_remote}" --drive-use-trash=false
  done < <(rclone lsf --files-only "${RCLONE_REMOTE}:${RCLONE_BASE_PATH}/world" 2>/dev/null | sort -r | tail -n +"$overflow_start" || true)

  echo "[$(date -Is)] Google Drive sync complete."
}

if [[ "$MODE" == "local" ]]; then
  run_local_backup
  if [[ "$UPLOAD_ON_2H" == "1" ]]; then
    run_gdrive_sync
  fi
else
  run_gdrive_sync
fi
