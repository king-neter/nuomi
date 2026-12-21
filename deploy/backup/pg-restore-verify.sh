#!/usr/bin/env bash
set -euo pipefail

# NBS PostgreSQL backup integrity and restore verification script.
# Usage:
#   ./pg-restore-verify.sh --backup <file.dump> [--container <name>] [--admin-user <name>] [--verify-db <name>]
#
# Defaults:
#   --container   nbs-postgres
#   --admin-user  postgres
#   --verify-db   nbs_restore_verify
#
# Safety:
#   Hard-blocks protected databases (nbs_dev, postgres, template0, template1).
#   Verifies .sha256 checksum BEFORE touching any database.
#   Always drops the temporary verification database on exit.
#
# Optional environment variable:
#   PGPASSWORD    Passed into docker exec by variable name only (never echoed or logged).

BACKUP_FILE=""
CONTAINER="nbs-postgres"
ADMIN_USER="postgres"
VERIFY_DB="nbs_restore_verify"
KEY_TABLES=("stores" "roles" "permissions" "menus" "users" "business_daily")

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
    --backup)
      require_arg "$@"
      BACKUP_FILE="$2"
      shift 2
      ;;
    --container)
      require_arg "$@"
      CONTAINER="$2"
      shift 2
      ;;
    --admin-user)
      require_arg "$@"
      ADMIN_USER="$2"
      shift 2
      ;;
    --verify-db)
      require_arg "$@"
      VERIFY_DB="$2"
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

if [[ -z "$BACKUP_FILE" ]]; then
  echo "ERROR: --backup <file.dump> is required." >&2
  usage >&2
  exit 1
fi

if [[ ! "$CONTAINER" =~ ^[a-zA-Z0-9][a-zA-Z0-9_.-]*$ ]]; then
  echo "ERROR: Invalid container name: ${CONTAINER}" >&2
  exit 1
fi
if [[ ! "$ADMIN_USER" =~ ^[a-zA-Z_][a-zA-Z0-9_-]*$ ]]; then
  echo "ERROR: Invalid admin user name: ${ADMIN_USER}" >&2
  exit 1
fi
if [[ ! "$VERIFY_DB" =~ ^[a-zA-Z_][a-zA-Z0-9_]*$ || "${#VERIFY_DB}" -gt 63 ]]; then
  echo "ERROR: Invalid verify database name: ${VERIFY_DB}" >&2
  exit 1
fi

# Hard safety guard: never allow overwriting protected/system databases.
VERIFY_DB_LOWER="$(printf '%s' "$VERIFY_DB" | tr '[:upper:]' '[:lower:]')"
case "$VERIFY_DB_LOWER" in
  nbs_dev|postgres|template0|template1)
    echo "RESULT=FAIL reason=\"Refusing to use protected database '${VERIFY_DB}' as --verify-db\"" >&2
    exit 2
    ;;
esac

for cmd in docker date awk tr dirname basename; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "RESULT=FAIL reason=\"Required command not found: ${cmd}\"" >&2
    exit 1
  fi
done

START_EPOCH="$(date -u +%s)"
CREATED_VERIFY_DB=0
CLEANUP_STATUS="NOT_NEEDED"
PASS=0
FAIL_REASON=""

DOCKER_EXEC_ENV=()
if [[ -n "${PGPASSWORD:-}" ]]; then
  DOCKER_EXEC_ENV+=(-e "PGPASSWORD")
fi

run_psql() {
  local target_db="$1"
  shift
  if [[ "${#DOCKER_EXEC_ENV[@]}" -gt 0 ]]; then
    docker exec "${DOCKER_EXEC_ENV[@]}" "$CONTAINER" \
      psql --no-psqlrc -v ON_ERROR_STOP=1 -U "$ADMIN_USER" -d "$target_db" "$@"
  else
    docker exec "$CONTAINER" \
      psql --no-psqlrc -v ON_ERROR_STOP=1 -U "$ADMIN_USER" -d "$target_db" "$@"
  fi
}

drop_verify_db() {
  run_psql postgres -q -c "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '${VERIFY_DB}' AND pid <> pg_backend_pid();" >/dev/null
  run_psql postgres -q -c "DROP DATABASE IF EXISTS \"${VERIFY_DB}\";" >/dev/null
}

on_exit() {
  local rc=$?
  if [[ "$CREATED_VERIFY_DB" -eq 1 ]]; then
    if drop_verify_db; then
      CLEANUP_STATUS="DROPPED"
    else
      CLEANUP_STATUS="DROP_FAILED"
      echo "ERROR: Failed to drop temporary verification database '${VERIFY_DB}'." >&2
      rc=1
      PASS=0
      FAIL_REASON="${FAIL_REASON:-failed to drop temporary verify db}"
    fi
  fi

  local elapsed now_ts
  elapsed=$(( $(date -u +%s) - START_EPOCH ))
  now_ts="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"
  if [[ "$PASS" -eq 1 && "$rc" -eq 0 ]]; then
    echo "RESULT=PASS time=${now_ts} backup=$(basename "$BACKUP_FILE") verify_db=${VERIFY_DB} cleanup=${CLEANUP_STATUS} duration_s=${elapsed}"
  else
    if [[ "$rc" -eq 0 ]]; then
      rc=1
    fi
    echo "RESULT=FAIL time=${now_ts} backup=$(basename "$BACKUP_FILE") verify_db=${VERIFY_DB} cleanup=${CLEANUP_STATUS} duration_s=${elapsed} reason=\"${FAIL_REASON:-verification failed}\"" >&2
  fi
  exit "$rc"
}
trap on_exit EXIT

echo "[verify] Step 1/5: Checking backup file and SHA-256 checksum ..."
if [[ ! -s "$BACKUP_FILE" ]]; then
  FAIL_REASON="backup file missing or empty: ${BACKUP_FILE}"
  exit 1
fi

SHA_FILE="${BACKUP_FILE}.sha256"
if [[ ! -s "$SHA_FILE" ]]; then
  FAIL_REASON="checksum file missing or empty: ${SHA_FILE}"
  exit 1
fi

BACKUP_DIR="$(cd "$(dirname "$BACKUP_FILE")" && pwd)"
BACKUP_BASE="$(basename "$BACKUP_FILE")"
SHA_BASE="$(basename "$SHA_FILE")"

RECORDED_TARGET="$(awk 'NF>=2 {print $2; exit}' "$SHA_FILE" | sed 's/^\*//')"
if [[ "$(basename "$RECORDED_TARGET")" != "$BACKUP_BASE" ]]; then
  FAIL_REASON="checksum file target mismatch: expected ${BACKUP_BASE}, got ${RECORDED_TARGET}"
  exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
  if ! (cd "$BACKUP_DIR" && sha256sum -c "$SHA_BASE"); then
    FAIL_REASON="SHA-256 checksum verification failed"
    exit 1
  fi
elif command -v shasum >/dev/null 2>&1; then
  if ! (cd "$BACKUP_DIR" && shasum -a 256 -c "$SHA_BASE"); then
    FAIL_REASON="SHA-256 checksum verification failed"
    exit 1
  fi
else
  FAIL_REASON="neither sha256sum nor shasum is available"
  exit 1
fi

echo "[verify] Step 2/5: Checking container '${CONTAINER}' ..."
RUNNING="$(docker inspect -f '{{.State.Running}}' "$CONTAINER" 2>/dev/null || echo "false")"
if [[ "$RUNNING" != "true" ]]; then
  FAIL_REASON="container is not running: ${CONTAINER}"
  exit 1
fi

echo "[verify] Step 3/5: Recreating temporary verification database '${VERIFY_DB}' ..."
CREATED_VERIFY_DB=1
drop_verify_db || {
  FAIL_REASON="failed to drop existing temporary database: ${VERIFY_DB}"
  exit 1
}
run_psql postgres -q -c "CREATE DATABASE \"${VERIFY_DB}\" TEMPLATE template0 ENCODING 'UTF8';" >/dev/null || {
  FAIL_REASON="failed to create temporary database: ${VERIFY_DB}"
  exit 1
}

echo "[verify] Step 4/5: Restoring backup with pg_restore --no-owner --no-privileges ..."
if [[ "${#DOCKER_EXEC_ENV[@]}" -gt 0 ]]; then
  docker exec -i "${DOCKER_EXEC_ENV[@]}" "$CONTAINER" \
    pg_restore --no-owner --no-privileges --exit-on-error \
    -U "$ADMIN_USER" -d "$VERIFY_DB" < "$BACKUP_FILE" || {
      FAIL_REASON="pg_restore failed"
      exit 1
    }
else
  docker exec -i "$CONTAINER" \
    pg_restore --no-owner --no-privileges --exit-on-error \
    -U "$ADMIN_USER" -d "$VERIFY_DB" < "$BACKUP_FILE" || {
      FAIL_REASON="pg_restore failed"
      exit 1
    }
fi

echo "[verify] Step 5/5: Validating schema table count and key table row counts ..."
TABLE_COUNT="$(run_psql "$VERIFY_DB" -At -c "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public' AND table_type = 'BASE TABLE';")"
echo "[verify] public_table_count=${TABLE_COUNT}"
if [[ ! "$TABLE_COUNT" =~ ^[0-9]+$ || "$TABLE_COUNT" -le 0 ]]; then
  FAIL_REASON="restored database has no base tables in public schema"
  exit 1
fi

MISSING_TABLES=0
for tbl in "${KEY_TABLES[@]}"; do
  EXISTS="$(run_psql "$VERIFY_DB" -At -c "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public' AND table_type = 'BASE TABLE' AND table_name = '${tbl}';")"
  if [[ "$EXISTS" != "1" ]]; then
    echo "[verify] key_table ${tbl}: MISSING" >&2
    MISSING_TABLES=$((MISSING_TABLES + 1))
  else
    CNT="$(run_psql "$VERIFY_DB" -At -c "SELECT count(*) FROM public.\"${tbl}\";")"
    echo "[verify] key_table ${tbl}=${CNT}"
  fi
done

if [[ "$MISSING_TABLES" -gt 0 ]]; then
  FAIL_REASON="${MISSING_TABLES} required key table(s) missing in restored database"
  exit 1
fi

echo "[verify] All public table row counts:"
run_psql "$VERIFY_DB" -At -c "SELECT t.tablename, (xpath('/row/cnt/text()', query_to_xml(format('SELECT count(*) AS cnt FROM %I.%I', t.schemaname, t.tablename), false, true, '')))[1]::text::int AS row_count FROM pg_tables t WHERE t.schemaname = 'public' ORDER BY t.tablename;"

echo "[verify] Dropping temporary verification database '${VERIFY_DB}' ..."
drop_verify_db || {
  FAIL_REASON="failed to drop temporary verification database: ${VERIFY_DB}"
  exit 1
}
CREATED_VERIFY_DB=0
CLEANUP_STATUS="DROPPED"

PASS=1
