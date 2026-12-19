#!/usr/bin/env bash
set -euo pipefail

# NBS PostgreSQL migration and idempotent seed runner.
# Usage:
#   DATABASE_URL="postgres://..." ./scripts/db-migrate.sh [--all|--migrate-only|--seed-only|--status]
#   Or pass --docker-container <name> with PGUSER/PGDATABASE (and optional PGPASSWORD via env).
# Note: Never echoes DATABASE_URL or passwords.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
MIGRATIONS_DIR="${MIGRATIONS_DIR:-${REPO_ROOT}/database/migrations}"
SEED_DIR="${SEED_DIR:-${REPO_ROOT}/database/seed}"
MODE="all"
DOCKER_CONTAINER="${DOCKER_CONTAINER:-}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --all)
      MODE="all"
      shift
      ;;
    --migrate-only)
      MODE="migrate-only"
      shift
      ;;
    --seed-only)
      MODE="seed-only"
      shift
      ;;
    --status)
      MODE="status"
      shift
      ;;
    --migrations-dir)
      MIGRATIONS_DIR="$2"
      shift 2
      ;;
    --seed-dir)
      SEED_DIR="$2"
      shift 2
      ;;
    --docker-container)
      DOCKER_CONTAINER="$2"
      shift 2
      ;;
    -h|--help)
      sed -n '3,8p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "ERROR: Unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

sha256_file() {
  local file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{print $1}'
  else
    echo "ERROR: Neither sha256sum nor shasum is available." >&2
    exit 1
  fi
}

run_psql() {
  if [[ -n "$DOCKER_CONTAINER" ]]; then
    local pg_args=(-i)
    if [[ -n "${PGPASSWORD:-}" ]]; then
      pg_args+=(-e "PGPASSWORD")
    fi
    docker exec "${pg_args[@]}" "$DOCKER_CONTAINER" \
      psql --no-psqlrc -v ON_ERROR_STOP=1 \
      -U "${PGUSER:?PGUSER is required with --docker-container}" \
      -d "${PGDATABASE:?PGDATABASE is required with --docker-container}" \
      "$@"
  elif [[ -n "${DATABASE_URL:-}" ]]; then
    psql "$DATABASE_URL" --no-psqlrc -v ON_ERROR_STOP=1 "$@"
  else
    psql --no-psqlrc -v ON_ERROR_STOP=1 "$@"
  fi
}

sql_escape() {
  printf '%s' "$1" | sed "s/'/''/g"
}

ensure_schema_migrations() {
  run_psql -q <<'SQL'
CREATE TABLE IF NOT EXISTS schema_migrations (
  version VARCHAR(32) PRIMARY KEY,
  name VARCHAR(255) NOT NULL,
  checksum CHAR(64) NOT NULL,
  applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
COMMENT ON TABLE schema_migrations IS 'SQL migration tracking table (version, name, SHA-256 checksum, applied_at)';
SQL
}

show_status() {
  ensure_schema_migrations
  run_psql -c "SELECT version, name, checksum, applied_at FROM schema_migrations ORDER BY version ASC;"
}

apply_migrations() {
  if [[ ! -d "$MIGRATIONS_DIR" ]]; then
    echo "ERROR: Migrations directory not found: $MIGRATIONS_DIR" >&2
    exit 1
  fi

  ensure_schema_migrations

  shopt -s nullglob
  local files=("${MIGRATIONS_DIR}"/[0-9]*_*.sql)
  shopt -u nullglob

  if [[ ${#files[@]} -eq 0 ]]; then
    echo "[migrate] No migration files found in $MIGRATIONS_DIR"
    return 0
  fi

  IFS=$'\n' read -r -d '' -a sorted_files < <(printf '%s\n' "${files[@]}" | sort && printf '\0')

  local applied_count=0
  local skipped_count=0

  for file in "${sorted_files[@]}"; do
    local base name version checksum esc_version esc_name existing_checksum
    base="$(basename "$file")"
    name="$base"
    version="${base%%_*}"

    if [[ ! "$version" =~ ^[0-9]+$ ]]; then
      echo "ERROR: Invalid migration filename (expected NNNN_description.sql): $base" >&2
      exit 1
    fi

    checksum="$(sha256_file "$file")"
    esc_version="$(sql_escape "$version")"
    esc_name="$(sql_escape "$name")"

    existing_checksum="$(run_psql -At -c "SELECT checksum FROM schema_migrations WHERE version = '${esc_version}';")"

    if [[ -n "$existing_checksum" ]]; then
      if [[ "$existing_checksum" != "$checksum" ]]; then
        echo "ERROR: Checksum mismatch for migration ${version} (${name})." >&2
        echo "  recorded: ${existing_checksum}" >&2
        echo "  current : ${checksum}" >&2
        echo "  Refusing to continue; never edit an already-applied migration." >&2
        exit 1
      fi
      echo "[migrate] skip  ${name} (already applied)"
      skipped_count=$((skipped_count + 1))
      continue
    fi

    echo "[migrate] apply ${name} ..."
    {
      echo "BEGIN;"
      cat "$file"
      printf "\nINSERT INTO schema_migrations (version, name, checksum) VALUES ('%s', '%s', '%s');\n" \
        "$esc_version" "$esc_name" "$checksum"
      echo "COMMIT;"
    } | run_psql -q

    echo "[migrate] done  ${name}"
    applied_count=$((applied_count + 1))
  done

  echo "[migrate] summary: applied=${applied_count}, skipped=${skipped_count}"
}

apply_seeds() {
  if [[ ! -d "$SEED_DIR" ]]; then
    echo "ERROR: Seed directory not found: $SEED_DIR" >&2
    exit 1
  fi

  shopt -s nullglob
  local files=("${SEED_DIR}"/[0-9]*_*.sql)
  shopt -u nullglob

  if [[ ${#files[@]} -eq 0 ]]; then
    echo "[seed] No seed files found in $SEED_DIR"
    return 0
  fi

  IFS=$'\n' read -r -d '' -a sorted_files < <(printf '%s\n' "${files[@]}" | sort && printf '\0')

  local seed_count=0
  for file in "${sorted_files[@]}"; do
    local name
    name="$(basename "$file")"
    echo "[seed] apply ${name} ..."
    {
      echo "BEGIN;"
      cat "$file"
      echo ""
      echo "COMMIT;"
    } | run_psql -q
    echo "[seed] done  ${name}"
    seed_count=$((seed_count + 1))
  done

  echo "[seed] summary: executed=${seed_count}"
}

case "$MODE" in
  all)
    apply_migrations
    apply_seeds
    ;;
  migrate-only)
    apply_migrations
    ;;
  seed-only)
    apply_seeds
    ;;
  status)
    show_status
    ;;
esac
