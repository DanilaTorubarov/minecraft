#!/usr/bin/env bash
# Run by GitHub over SSH: bash -s -- /absolute/checkout/path <tested commit>
set -euo pipefail

if [[ $# != 2 || ! "$2" =~ ^[0-9a-f]{40}$ ]]; then
  echo 'usage: deploy.sh /absolute/checkout/path <40-character commit SHA>' >&2
  exit 1
fi
cd "$1"
commit="$2"

# Also serialize manual invocations. The lock is outside the tracked checkout.
exec 9>.git/oasis-deploy.lock
flock -n 9 || { echo 'Another deployment is running' >&2; exit 1; }

if [[ ! -f .env.docker ]]; then
  echo 'Configure the production .env.docker before deployment' >&2
  exit 1
fi
if [[ -n "$(git status --porcelain --untracked-files=no)" ]]; then
  echo 'Tracked files have local changes; commit or resolve them before deployment' >&2
  exit 1
fi

# Never deploy a moving branch head in place of the commit that passed CI.
git fetch origin main
git merge-base --is-ancestor "$commit" origin/main

# An untracked file that the tested commit begins to track would abort the
# fast-forward. Move exactly those collisions into .git (nothing else needs
# them, and .git is never deployed) instead of overwriting or deleting them.
conflicts=.git/oasis-untracked-conflicts
git ls-tree -r --name-only "$commit" | while IFS= read -r path; do
  if [[ -e "$path" && -z "$(git ls-files -- "$path")" ]]; then
    printf '%s\n' "$path"
  fi
done > "$conflicts"
if [[ -s "$conflicts" ]]; then
  backup=".git/deploy-untracked-$(date -u +%Y%m%dT%H%M%SZ)"
  while IFS= read -r path; do
    mkdir -p "$backup/$(dirname -- "$path")"
    mv -- "$path" "$backup/$path"
    printf 'Preserved untracked %s at %s\n' "$path" "$backup/$path"
  done < "$conflicts"
fi
rm -f "$conflicts"

# The commit the game server last started with. Noted before the checkout moves, so a
# deployment that fails halfway still restarts the game on the next try.
game_commit_file=.git/oasis-game-commit
[[ -s "$game_commit_file" ]] || git rev-parse HEAD > "$game_commit_file"

git switch main
git merge --ff-only "$commit"
if [[ "$(git rev-parse HEAD)" != "$commit" ]]; then
  echo 'Checkout is ahead of the tested commit; refusing to deploy another revision' >&2
  exit 1
fi

# Players stay online when a release does not touch the game. Anything git cannot
# answer counts as a change. Compose itself recreates purpur when compose.yaml or
# its variables change.
restart_game=1
if git diff --quiet "$(cat "$game_commit_file")" "$commit" -- \
  plugin proxy-plugin mc-config scripts/build-plugin.sh; then
  restart_game=0
fi

compose() { docker compose --env-file .env.docker "$@"; }

# Upgrade legacy 4G heap setting to 24G automatically on hosts with >= 28 GiB RAM.
if [[ -r /proc/meminfo ]]; then
  mem_kb="$(awk '/^MemTotal:/ { print $2; exit }' /proc/meminfo)"
  if [[ "${mem_kb:-0}" -ge 28000000 ]]; then
    if grep -Eq '^MC_MEMORY=4G$' .env.docker; then
      tmp_env="$(mktemp)"
      sed 's/^MC_MEMORY=4G$/MC_MEMORY=24G/' .env.docker > "$tmp_env"
      mv "$tmp_env" .env.docker
      printf 'Upgraded MC_MEMORY from 4G to 24G in .env.docker\n'
    elif ! grep -Eq '^MC_MEMORY=' .env.docker; then
      printf '\nMC_MEMORY=24G\n' >> .env.docker
      printf 'Set MC_MEMORY=24G in .env.docker\n'
    fi
  fi
fi

# Reclaim disk space from dangling images and builder cache before building
docker image prune -f || true
docker builder prune -f --keep-storage 2GB || true

# Build before replacing running services. Runtime data stays in mc/ and volumes.
compose build app
if grep -Eq '^DISCORD_BOT_TOKEN=.+' .env.docker; then
  compose --profile bot build bot
fi
if grep -Eq '^TELEGRAM_BOT_TOKEN=.+' .env.docker; then
  compose --profile tg-bot build tg-bot
fi
# Never replace the jar of a game server that keeps running.
if (( restart_game )); then
  ./scripts/build-plugin.sh
fi
compose up -d db app purpur velocity
# The Caddyfile is a single-file bind mount. Docker pins that mount to the
# file's inode, so a checkout that replaces the file (git merge, editors that
# write-then-rename) leaves the running proxy reading the old copy — and
# `compose up -d proxy` sees no config change to recreate. Force-recreate it so
# the committed routing table (e.g. /map/*) actually takes effect.
compose up -d --no-deps --force-recreate proxy
# Plugin jars are bind-mounted; Compose does not detect changes to their contents.
if (( restart_game )); then
  compose restart purpur
  # Everyone is disconnected now, so the proxy loads its plugin and settings too. Never
  # before the game stopped: losing the proxy looks like fleeing, and kills in a fight.
  compose restart velocity
else
  echo 'The plugin and game settings did not change: the game server was not restarted'
fi
printf '%s\n' "$commit" > "$game_commit_file"
if grep -Eq '^DISCORD_BOT_TOKEN=.+' .env.docker; then
  compose --profile bot up -d bot
fi
if grep -Eq '^TELEGRAM_BOT_TOKEN=.+' .env.docker; then
  compose --profile tg-bot up -d tg-bot
fi
compose ps
if [[ -x ./scripts/smoke-deploy.sh ]]; then
  ./scripts/smoke-deploy.sh "$1"
fi

# Clean up replaced images
docker image prune -f || true
