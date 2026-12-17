#!/usr/bin/env bash
# Shared CLI helper library for scripts/keeper.sh, scripts/export-state.sh,
# and scripts/deploy-testnet.sh (#755). Avoids fragile `sed` self-extraction on $0.

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

usage() {
  local summary="${1:-Usage: $(basename "$0") [options]}"
  printf '%s\n' "$summary"
  exit 0
}
