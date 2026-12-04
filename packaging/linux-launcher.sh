#!/bin/sh
# Starts the right copy of setupcheck for this computer's chip.
# The Linux download holds two copies of the program: one for ordinary PCs and one
# for ARM computers. This file picks the one that fits, so nobody has to choose.
DIR="$(cd "$(dirname "$0")" && pwd)"
case "$(uname -m)" in
  x86_64|amd64)  BIN="$DIR/setupcheck-pc" ;;
  aarch64|arm64) BIN="$DIR/setupcheck-arm" ;;
  *)
    echo "setupcheck has no copy for this kind of chip ($(uname -m))."
    echo "Please say so on https://github.com/nicksoph2/setupcheck/issues"
    exit 1
    ;;
esac
chmod +x "$BIN" 2>/dev/null
exec "$BIN" "$@"
