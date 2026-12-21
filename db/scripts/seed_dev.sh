#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SEED_FILE="${SCRIPT_DIR}/../seeds/dev_seed.sql"

if [[ -n "${DATABASE_URL:-}" ]]; then
  echo "Applying idempotent dev/demo seed via DATABASE_URL..."
  psql -v ON_ERROR_STOP=1 "${DATABASE_URL}" -f "${SEED_FILE}"
else
  CONTAINER_NAME="${POSTGRES_CONTAINER:-smartclinic-postgres}"
  DB_NAME="${POSTGRES_DB:-smart_clinic}"
  OWNER_USER="${POSTGRES_OWNER_USER:-app_owner}"
  echo "Applying idempotent dev/demo seed to Docker container ${CONTAINER_NAME} (${DB_NAME})..."
  docker exec -i "${CONTAINER_NAME}" psql -v ON_ERROR_STOP=1 -U "${OWNER_USER}" -d "${DB_NAME}" < "${SEED_FILE}"
fi

echo "Dev/demo seed applied cleanly (demo password: ClinicDemo!2026)."
