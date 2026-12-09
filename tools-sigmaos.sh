#!/usr/bin/env bash
# SigmaOS interconnect hook for SigmaOS-apt-cacher.
set -euo pipefail
cmd="${1:-status}"
case "$cmd" in
  status) echo "apt-cacher: $(command -v apt-cacher || echo 'sigmaos build pending')" ;;
  *) echo "usage: tools-sigmaos.sh {status}" >&2; exit 2 ;;
esac
