#!/usr/bin/env bash
# .koi/sensors/91-golden-file-oracle.sh — command stdout must match a committed golden file.
set -euo pipefail

CMD="${KOI_ORACLE_CMD:-}"
GOLDEN="${KOI_ORACLE_GOLDEN:-}"

if [[ -z "${CMD}" || -z "${GOLDEN}" ]]; then
  echo "Set KOI_ORACLE_CMD and KOI_ORACLE_GOLDEN." >&2
  exit 1
fi

if [[ ! -f "${GOLDEN}" ]]; then
  echo "Golden file not found: ${GOLDEN}" >&2
  exit 1
fi

actual="$(mktemp)"
trap 'rm -f "${actual}"' EXIT

bash -c "${CMD}" >"${actual}"
diff -u "${GOLDEN}" "${actual}"
