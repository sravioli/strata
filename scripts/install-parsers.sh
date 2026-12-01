#!/usr/bin/env bash
# Installs the pinned PDF parsers of tech design 0161 (pins in .github/requirements/tools.env) into DEST:
#   DEST/jre     the Temurin JRE that runs PDFBox in the sandbox
#   DEST/jdk     the Temurin JDK that compiles java/PdfboxText.java (the build only)
#   DEST/pdfbox  pdfbox-app.jar
#   DEST/pdfium  libpdfium.so and its LICENSE
# The script checks the SHA-256 of all four downloads before it installs any of them. A download
# whose SHA-256 is not the pin stops the script (exit 1), and DEST does not change.
# Usage: scripts/install-parsers.sh DEST
# The tests set TOOLS_ENV (a pins file).
set -euo pipefail
dest=${1:?usage: install-parsers.sh DEST}
# shellcheck source=/dev/null
. "${TOOLS_ENV:-$(dirname "$0")/../.github/requirements/tools.env}"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for name in JRE JDK PDFBOX PDFIUM; do
  url_var=${name}_URL sha_var=${name}_SHA256
  url=${!url_var:-} sha=${!sha_var:-}
  if [ -z "$url" ] || [ -z "$sha" ]; then
    echo "fail: no pin for $name (need ${url_var} and ${sha_var})" >&2
    exit 2
  fi
  curl -fsSL --retry 2 -o "$tmp/$name" "$url"
  if ! (cd "$tmp" && echo "$sha  $name" | sha256sum -c --quiet -); then
    echo "fail: the SHA-256 of $url is not the pinned $sha" >&2
    exit 1
  fi
done

# Each archive of Temurin holds one top folder, for example jdk-21.0.13.1+2-jre.
for name in jre jdk; do
  mkdir "$tmp/$name"
  tar xzf "$tmp/${name^^}" -C "$tmp/$name" --strip-components 1
done
mkdir "$tmp/pdfbox" "$tmp/pdfium-x" "$tmp/pdfium"
install -m644 "$tmp/PDFBOX" "$tmp/pdfbox/pdfbox-app.jar"
tar xzf "$tmp/PDFIUM" -C "$tmp/pdfium-x"
install -m644 "$tmp/pdfium-x/lib/libpdfium.so" "$tmp/pdfium-x/LICENSE" "$tmp/pdfium/"

mkdir -p "$dest"
for name in jre jdk pdfbox pdfium; do
  rm -rf "${dest:?}/$name"
  mv "$tmp/$name" "$dest/$name"
done
echo "installed the JRE, the JDK, PDFBox and PDFium into $dest"
