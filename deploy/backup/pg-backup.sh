#!/usr/bin/env bash
set -euo pipefail
umask 077

# NBS PostgreSQL automated backup script (custom archive format -Fc).
# Usage:
#   ./pg-backup.sh [--container <name>] [--db <name>] [--user <name>] [--out-dir <dir>] [--retain-days <n>]
#
# Defaults:
#   --container    nbs-postgres
#   --db           nbs_dev
#   --user         postgres
#   --out-dir      /opt/nbs-backups
#   --retain-days  30
#
# Optional environment variable:
#   PGPASSWORD     Passed into docker exec by variable name only (never echoed or logged).

CONTAINER="nbs-postgres"
DB_NAME="nbs_dev"
DB_USER="postgres"
OUT_DIR="/opt/nbs-backups"
RETAIN_DAYS="30"

usage() {
  sed -n '5,16p' "$0" | sed 's/^# \{0,1\}//'
}

require_arg() {
  local flag="$1"
  if [[ $# -lt 2 || -z "${2:-}" ]]; then
    echo "ERROR: Missing value for ${flag}" >&2
    exit 1
  fi
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --container)
      require_arg "$@"
      CONTAINER="$2"
      shift 2
      ;;
    --db)
      require_arg "$@"
      DB_NAME="$2"
      shift 2
      ;;
    --user)
      require_arg "$@"
      DB_USER="$2"
      shift 2
      ;;
    --out-dir)
      require_arg "$@"
      OUT_DIR="$2"
      shift 2
      ;;
    --retain-days)
      require_arg "$@"
      RETAIN_DAYS="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "ERROR: Unknown argument: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if [[ ! "$CONTAINER" =~ ^[a-zA-Z0-9][a-zA-Z0-9_.-]*$ ]]; then
  echo "ERROR: Invalid container name: ${CONTAINER}" >&2
  exit 1
fi
if [[ ! "$DB_NAME" =~ ^[a-zA-Z_][a-zA-Z0-9_-]*$ ]]; then
  echo "ERROR: Invalid database name: ${DB_NAME}" >&2
  exit 1
fi
if [[ ! "$DB_USER" =~ ^[a-zA-Z_][a-zA-Z0-9_-]*$ ]]; then
  echo "ERROR: Invalid user name: ${DB_USER}" >&2
  exit 1
fi
if [[ ! "$RETAIN_DAYS" =~ ^[0-9]+$ ]]; then
  echo "ERROR: --retain-days must be a non-negative integer: ${RETAIN_DAYS}" >&2
  exit 1
fi

for cmd in docker find date awk wc tr mv rm mkdir; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "ERROR: Required command not found: ${cmd}" >&2
    exit 1
  fi
done

compute_sha256() {
  local file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{print $1}'
  else
    echo "ERROR: Neither sha256sum nor shasum is available." >&2
    return 1
  fi
}

mkdir -p "$OUT_DIR"
LOG_FILE="${OUT_DIR}/backup.log"

START_EPOCH="$(date -u +%s)"
FILE_TS="$(date -u +"%Y%m%dT%H%M%SZ")"
FINAL_NAME="nbs_${DB_NAME}_${FILE_TS}.dump"
FINAL_DUMP="${OUT_DIR}/${FINAL_NAME}"
FINAL_SHA="${FINAL_DUMP}.sha256"
TMP_DUMP="${OUT_DIR}/.${FINAL_NAME}.tmp.$$"
TMP_SHA="${TMP_DUMP}.sha256"

SUCCEEDED=0
FAIL_REASON="unexpected error"
SIZE_BYTES=0
CHECKSUM=""
PRUNED_COUNT=0
TOC_ENTRIES=0

log_event() {
  local status="$1"
  local message="$2"
  local now_ts elapsed safe_msg
  now_ts="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"
  elapsed=$(( $(date -u +%s) - START_EPOCH ))
  safe_msg="$(printf '%s' "$message" | tr '\r\n"' '   ')"
  local line
  line="time=${now_ts} status=${status} file=${FINAL_NAME} size_bytes=${SIZE_BYTES} sha256=${CHECKSUM:-none} db=${DB_NAME} container=${CONTAINER} user=${DB_USER} retain_days=${RETAIN_DAYS} toc_entries=${TOC_ENTRIES} pruned=${PRUNED_COUNT} duration_s=${elapsed} message=\"${safe_msg}\""
  printf '%s\n' "$line" >> "$LOG_FILE"
  printf '%s\n' "$line"
}

on_exit() {
  local rc=$?
  rm -f "$TMP_DUMP" "$TMP_SHA"
  if [[ "$SUCCEEDED" -ne 1 ]]; then
    if [[ "$rc" -eq 0 ]]; then
      rc=1
    fi
    log_event "FAIL" "${FAIL_REASON} (exit_code=${rc})" >&2 || true
  fi
  exit "$rc"
}
trap on_exit EXIT

# Build docker exec arguments without ever exposing PGPASSWORD value.
DOCKER_EXEC_ENV=()
if [[ -n "${PGPASSWORD:-}" ]]; then
  DOCKER_EXEC_ENV+=(-e "PGPASSWORD")
fi

FAIL_REASON="container check failed: ${CONTAINER}"
RUNNING="$(docker inspect -f '{{.State.Running}}' "$CONTAINER" 2>/dev/null || echo "false")"
if [[ "$RUNNING" != "true" ]]; then
  echo "ERROR: Container is not running: ${CONTAINER}" >&2
  exit 1
fi

if [[ -e "$FINAL_DUMP" || -e "$FINAL_SHA" ]]; then
  FAIL_REASON="target backup file already exists: ${FINAL_NAME}"
  echo "ERROR: ${FAIL_REASON}" >&2
  exit 1
fi

echo "[backup] Dumping database '${DB_NAME}' from container '${CONTAINER}' to temp file ..."
FAIL_REASON="pg_dump failed"
if [[ "${#DOCKER_EXEC_ENV[@]}" -gt 0 ]]; then
  docker exec "${DOCKER_EXEC_ENV[@]}" "$CONTAINER" \
    pg_dump -Fc -U "$DB_USER" -d "$DB_NAME" > "$TMP_DUMP"
else
  docker exec "$CONTAINER" \
    pg_dump -Fc -U "$DB_USER" -d "$DB_NAME" > "$TMP_DUMP"
fi

FAIL_REASON="backup file is empty"
if [[ ! -s "$TMP_DUMP" ]]; then
  echo "ERROR: Temporary backup file is empty." >&2
  exit 1
fi

echo "[backup] Verifying archive catalog with pg_restore --list ..."
FAIL_REASON="pg_restore --list failed or archive is unreadable"
TOC_OUTPUT="$(docker exec -i "$CONTAINER" pg_restore --list < "$TMP_DUMP")"
TOC_ENTRIES="$(printf '%s\n' "$TOC_OUTPUT" | awk '/^[0-9]+;/{c++} END{print c+0}')"
if [[ "$TOC_ENTRIES" -le 0 ]]; then
  echo "ERROR: Archive contains no readable TOC entries." >&2
  exit 1
fi

FAIL_REASON="sha256 calculation failed"
CHECKSUM="$(compute_sha256 "$TMP_DUMP")"
if [[ ! "$CHECKSUM" =~ ^[0-9a-f]{64}$ ]]; then
  echo "ERROR: Invalid SHA-256 digest generated." >&2
  exit 1
fi
printf '%s  %s\n' "$CHECKSUM" "$FINAL_NAME" > "$TMP_SHA"

FAIL_REASON="atomic rename failed"
mv -f "$TMP_DUMP" "$FINAL_DUMP"
mv -f "$TMP_SHA" "$FINAL_SHA"

SIZE_BYTES="$(wc -c < "$FINAL_DUMP" | tr -d '[:space:]')"

echo "[backup] Pruning backups older than ${RETAIN_DAYS} days for db '${DB_NAME}' ..."
FAIL_REASON="retention cleanup failed"
while IFS= read -r -d '' old_file; do
  rm -f "$old_file"
  PRUNED_COUNT=$((PRUNED_COUNT + 1))
done < <(
  find "$OUT_DIR" -maxdepth 1 -type f \
    \( -name "nbs_${DB_NAME}_*.dump" -o -name "nbs_${DB_NAME}_*.dump.sha256" \) \
    -not -name "$FINAL_NAME" \
    -not -name "${FINAL_NAME}.sha256" \
    -mtime "+${RETAIN_DAYS}" \
    -print0
)

SUCCEEDED=1
log_event "OK" "backup completed and verified"
echo "[backup] dump=${FINAL_DUMP}"
echo "[backup] sha256=${FINAL_SHA}"
