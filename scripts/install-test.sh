#!/bin/sh
# Exercise the user install and the checksum failure path from a release tarball.
set -eu
installer=$(dirname "$0")/install.sh
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export HOME="$tmp/Glossa home" XDG_DATA_HOME="$tmp/menu" GLOSSA_HOME="$tmp/profile"
archive=$(basename "$1")
cp "$1" "$tmp/$archive"
(cd "$tmp" && sha256sum "$archive" > SHA256SUMS)
sh "$installer" "$tmp"
sh "$installer" "$tmp"
bin=$HOME/.local/bin
"$bin/glossa-cli" --version
test -x "$bin/glossa"
test ! -e "$HOME/.local/opt/glossa/current/portable.txt"
grep -Fx "Exec=\"$HOME/.local/opt/glossa/current/glossa\"" "$XDG_DATA_HOME/applications/io.github.bropines.Glossa.desktop"
test -s "$XDG_DATA_HOME/icons/hicolor/256x256/apps/io.github.bropines.Glossa.png"
echo invalid >> "$tmp/$archive"
if sh "$installer" "$tmp"; then
    echo "Damaged archive accepted" >&2
    exit 1
fi
"$bin/glossa-cli" --version
