#!/usr/bin/env bash
# Keep full local diagnostics; expose only a bounded tail by default.
set -u
if (( $# == 0 )); then printf 'Usage: %s COMMAND [ARG...]\n' "$0" >&2; exit 64; fi
log=$(mktemp "${TMPDIR:-/tmp}/bevy-check.XXXXXXXX") || exit 1
export CARGO_TERM_COLOR=never
"$@" >"$log" 2>&1
rc=$?
printf 'exit=%d log=%s\n' "$rc" "$log"
if (( rc == 0 )); then
  tail -n 8 -- "$log" | cut -c1-320
else
  tail -n 36 -- "$log" | cut -c1-320
fi
exit "$rc"
