#!/usr/bin/env bash
# .koi/sensors/90-differential-oracle.sh — legacy vs new command outputs must match (diff oracle).
set -euo pipefail

LEGACY_CMD="${KOI_ORACLE_LEGACY:-}"
NEW_CMD="${KOI_ORACLE_NEW:-}"

if [[ -z "${LEGACY_CMD}" || -z "${NEW_CMD}" ]]; then
  echo "Set KOI_ORACLE_LEGACY and KOI_ORACLE_NEW to the two commands to compare." >&2
  exit 1
fi

legacy_out="$(mktemp)"
new_out="$(mktemp)"
trap 'rm -f "${legacy_out}" "${new_out}"' EXIT

bash -c "${LEGACY_CMD}" >"${legacy_out}"
bash -c "${NEW_CMD}" >"${new_out}"

diff -u "${legacy_out}" "${new_out}"
