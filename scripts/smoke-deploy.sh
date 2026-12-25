#!/usr/bin/env bash
# Post-deploy smoke verification for containers, HTTPS endpoints, plugins, logs, and villager AI configs.
set -euo pipefail

root="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$root"

SMOKE_WAIT_SECONDS="${SMOKE_WAIT_SECONDS:-120}"
SMOKE_SLEEP_SECONDS="${SMOKE_SLEEP_SECONDS:-5}"

compose() {
  docker compose --env-file .env.docker "$@"
}

pass() {
  printf '[OK] %s\n' "$1"
}

fail() {
  printf '[FAIL] %s\n' "$1" >&2
  exit 1
}

# 1. Determine base site URL
site_url="${SMOKE_SITE_URL:-}"
if [[ -z "$site_url" ]]; then
  site_addr=""
  if [[ -f .env.docker ]]; then
    site_addr="$(sed -n 's/^SITE_ADDRESS=//p' .env.docker | tail -n1 | tr -d '\r"' | xargs || true)"
  fi
  if [[ -z "$site_addr" ]]; then
    site_addr="localhost"
  fi
  if [[ "$site_addr" == http://* || "$site_addr" == https://* ]]; then
    site_url="${site_addr%/}"
  else
    site_url="https://${site_addr%/}"
  fi
fi

curl_tls_flags=()
if [[ "$site_url" =~ ^https://(localhost|127\.0\.0\.1)([:/]|$) ]]; then
  curl_tls_flags+=(-k)
elif [[ "$site_url" =~ ^https://([^/:]+)(:([0-9]+))?(/|$) ]]; then
  site_host="${BASH_REMATCH[1]}"
  site_port="${BASH_REMATCH[3]:-443}"
  # Resolve locally so hairpin NAT / missing loopback on the host does not break post-deploy smoke checks.
  # TLS certificate verification and SNI still use the real domain name; GitHub Actions checks public access separately.
  curl_tls_flags+=(--resolve "${site_host}:${site_port}:127.0.0.1")
fi

# 2. Wait for all core services to report Up / healthy
deadline=$((SECONDS + SMOKE_WAIT_SECONDS))
services_ready=0
last_ps=""
while true; do
  last_ps="$(compose ps --format '{{.Service}} {{.Status}}' 2>/dev/null || true)"
  if printf '%s\n' "$last_ps" | grep -Eq '^db .*\(healthy\)' \
    && printf '%s\n' "$last_ps" | grep -Eq '^purpur .*\(healthy\)' \
    && printf '%s\n' "$last_ps" | grep -Eq '^velocity .*\(healthy\)' \
    && printf '%s\n' "$last_ps" | grep -Eq '^app .*\(healthy\)' \
    && printf '%s\n' "$last_ps" | grep -Eq '^proxy Up'; then
    services_ready=1
    break
  fi
  if (( SECONDS >= deadline )); then
    break
  fi
  sleep "$SMOKE_SLEEP_SECONDS"
done

if (( services_ready != 1 )); then
  printf '%s\n' "$last_ps" >&2
  fail "Not all required Docker services are healthy/Up within ${SMOKE_WAIT_SECONDS}s"
fi
pass "All required containers are Up/healthy (db, app, proxy, purpur, velocity)"

# 3. HTTP smoke checks
check_http() {
  local path="$1"
  local expected="$2"
  local code
  code="$(curl -sS "${curl_tls_flags[@]}" --connect-timeout 10 --max-time 20 -o /dev/null -w '%{http_code}' "${site_url}${path}" || true)"
  if [[ "$code" != "$expected" ]]; then
    fail "GET ${site_url}${path} returned HTTP ${code:-err}, expected ${expected}"
  fi
  pass "GET ${path} -> HTTP ${code}"
}

check_http "/" "200"
check_http "/api/economy" "200"
check_http "/api/leaderboards" "200"
check_http "/api/me" "401"

# 4. LinkBridge jar version + plugin startup log checks
version="$(sed -n "s/^version:[[:space:]]*'\{0,1\}\([^']*\)'\{0,1\}[[:space:]]*$/\1/p" plugin/src/main/resources/plugin.yml | head -n1)"
if [[ -z "$version" ]]; then
  fail "Could not determine plugin version from plugin/src/main/resources/plugin.yml"
fi

plugin_jar="mc/purpur/plugins/LinkBridge-${version}.jar"
if [[ ! -s "$plugin_jar" ]]; then
  fail "Missing installed plugin jar: ${plugin_jar}"
fi
pass "Installed plugin jar present: ${plugin_jar}"

purpur_log="mc/purpur/logs/latest.log"
if [[ ! -f "$purpur_log" ]]; then
  fail "Missing Purpur log file: ${purpur_log}"
fi

# The log is rotated daily, and a website release leaves the game running, so its
# startup may be in an older file: take the newest one that contains a startup.
startup_log="$(mktemp)"
trap 'rm -f "$startup_log"' EXIT
while IFS= read -r file; do
  case "$file" in
    *.gz) gzip -dc "$file" > "$startup_log" ;;
    *) cat "$file" > "$startup_log" ;;
  esac
  if grep -Fq 'Starting minecraft server version' "$startup_log"; then
    purpur_log="$file"
    break
  fi
done < <(printf '%s\n' "$purpur_log"; ls -t mc/purpur/logs/*.log.gz 2>/dev/null || true)
if ! grep -Fq 'Starting minecraft server version' "$startup_log"; then
  cat "$purpur_log" > "$startup_log"
fi

if ! grep -Fq "Enabling LinkBridge v${version}" "$startup_log"; then
  fail "Purpur log does not confirm Enabling LinkBridge v${version}"
fi
pass "Purpur enabled LinkBridge v${version}"

for plug in AuthMe BlueMap GrimAC SkinsRestorer floodgate ViaVersion ViaBackwards; do
  if ! grep -Fq "$plug" "$startup_log"; then
    fail "Expected plugin '${plug}' not mentioned in ${purpur_log}"
  fi
done
pass "All required companion plugins found in Purpur log"

# 5. Purpur & Spigot villager config invariants
purpur_cfg="mc/purpur/purpur.yml"
spigot_cfg="mc/purpur/spigot.yml"
if [[ ! -f "$purpur_cfg" ]]; then
  fail "Missing runtime Purpur config: ${purpur_cfg}"
fi
if ! awk '
  /^[[:space:]]*lobotomize:[[:space:]]*$/ { in_lob=1; next }
  in_lob && /^[[:space:]]*enabled:[[:space:]]*false([[:space:]]|$)/ { found=1; exit }
  in_lob && !/^[[:space:]]*(enabled|check-interval|wait-until-trade-locked):/ { exit }
  END { exit(found ? 0 : 1) }
' "$purpur_cfg"; then
  fail "Villager lobotomize must be disabled (enabled: false) in ${purpur_cfg}"
fi
pass "Purpur config keeps villager lobotomize disabled"

if [[ ! -f "$spigot_cfg" ]]; then
  if [[ -f "mc-config/purpur/spigot.yml" ]]; then
    spigot_cfg="mc-config/purpur/spigot.yml"
  else
    pass "Legacy runtime spigot.yml absent (Purpur 26.4+); skipped"
    spigot_cfg=""
  fi
fi
if [[ -n "$spigot_cfg" ]]; then
  if ! grep -Eq '^[[:space:]]*tick-inactive-villagers:[[:space:]]*true([[:space:]]|$)' "$spigot_cfg"; then
    fail "Spigot config must have tick-inactive-villagers: true in ${spigot_cfg}"
  fi
  pass "Spigot config keeps tick-inactive-villagers enabled (${spigot_cfg})"
fi

printf '[OK] All post-deploy smoke checks passed.\n'
