#!/usr/bin/env bash
# Builds mutool from the pinned MuPDF source archive (.github/requirements/tools.env) into DEST/mupdf/bin/mutool.
# An archive whose SHA-256 is not the pin stops the script (exit 1). Nothing is built or installed.
# The build links no host library except libc and libm: system libraries and libcrypto are off.
# Usage: scripts/install-mupdf.sh DEST
# The tests set TOOLS_ENV (a pins file) and MUPDF_ARCHIVE (a local archive, instead of the download).
set -euo pipefail
dest=${1:?usage: install-mupdf.sh DEST}
# shellcheck source=/dev/null
. "${TOOLS_ENV:-$(dirname "$0")/../.github/requirements/tools.env}"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
archive=${MUPDF_ARCHIVE:-$tmp/mupdf.tar.gz}
if [ -z "${MUPDF_ARCHIVE:-}" ]; then
  curl -fsSL -o "$archive" "$MUPDF_URL"
fi
actual=$(sha256sum "$archive" | cut -d' ' -f1)
if [ "$actual" != "$MUPDF_SHA256" ]; then
  echo "fail: archive $archive has SHA-256 $actual, not the pinned $MUPDF_SHA256" >&2
  exit 1
fi
tar -xzf "$archive" -C "$tmp"
src="$tmp/mupdf-$MUPDF_VERSION-source"
make -C "$src" build=release USE_SYSTEM_LIBS=no HAVE_LIBCRYPTO=no -j"$(nproc)" build/release/mutool
mkdir -p "$dest/mupdf/bin"
install -m755 "$src/build/release/mutool" "$dest/mupdf/bin/mutool"
echo "installed mutool $MUPDF_VERSION into $dest/mupdf/bin"
