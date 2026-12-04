#!/bin/bash
# Builds the three zip files that go on the GitHub release, into the folder "dist".
#
# It needs, on the machine that runs it (a Linux machine is what it is tried on):
#   - Rust, with these targets added through rustup:
#       aarch64-apple-darwin x86_64-apple-darwin
#       x86_64-unknown-linux-musl aarch64-unknown-linux-musl
#       x86_64-pc-windows-gnu
#   - cargo-zigbuild (cargo install cargo-zigbuild --locked) and zig on the PATH
#   - zip and sha256sum
#
# Run it from anywhere:  bash packaging/build-downloads.sh
set -e
cd "$(dirname "$0")/.."
ROOT="$(pwd)"
OUT="$ROOT/dist"
STAGE="$OUT/stage"
rm -rf "$OUT"
mkdir -p "$STAGE"

for target in universal2-apple-darwin x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-gnu; do
  echo "Building for $target ..."
  cargo zigbuild --release --target "$target"
done

common() {
  cp -r "$ROOT/apps" "$1/apps"
  cp "$ROOT/README.md" "$ROOT/LICENSE-MIT" "$ROOT/LICENSE-APACHE" "$1/"
}

# Windows: one program.
d="$STAGE/windows"; mkdir -p "$d"
cp "$ROOT/target/x86_64-pc-windows-gnu/release/setupcheck.exe" "$d/"
common "$d"
(cd "$d" && zip -qr "$OUT/setupcheck-windows.zip" .)

# Mac: one program that runs on both Apple and Intel chips.
d="$STAGE/mac"; mkdir -p "$d"
cp "$ROOT/target/universal2-apple-darwin/release/setupcheck" "$d/"
chmod +x "$d/setupcheck"
common "$d"
(cd "$d" && zip -qr "$OUT/setupcheck-mac.zip" .)

# Linux: a copy for ordinary PCs, a copy for ARM, and the starter that picks one.
d="$STAGE/linux"; mkdir -p "$d"
cp "$ROOT/target/x86_64-unknown-linux-musl/release/setupcheck" "$d/setupcheck-pc"
cp "$ROOT/target/aarch64-unknown-linux-musl/release/setupcheck" "$d/setupcheck-arm"
cp "$ROOT/packaging/linux-launcher.sh" "$d/setupcheck"
chmod +x "$d/setupcheck" "$d/setupcheck-pc" "$d/setupcheck-arm"
common "$d"
(cd "$d" && zip -qr "$OUT/setupcheck-linux.zip" .)

rm -rf "$STAGE"
(cd "$OUT" && sha256sum setupcheck-*.zip > SHA256SUMS.txt)
echo
echo "Done. The downloads are in $OUT:"
ls -1 "$OUT"
