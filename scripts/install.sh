#!/bin/sh
# Install the current public Linux release for this user. Pass a directory
# containing SHA256SUMS and the release archive to install offline.
set -eu
fail() { echo "Glossa: $*" >&2; exit 1; }
[ "$#" -le 1 ] || fail "usage: sh install.sh [release-directory]"
[ "$(uname -s)" = Linux ] || fail "this installer is for Linux"
case $(uname -m) in
    x86_64) arch=x86_64 ;;
    arm64|aarch64) arch=arm64 ;;
    *) fail "expected an x86_64 or arm64 processor" ;;
esac
source_dir=${1:-}
base=https://github.com/bropines/glossa/releases
root=$HOME/.local/opt/glossa
bin=$HOME/.local/bin
mkdir -p "$bin" "$root"
tmp=$(mktemp -d "$root/.install.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
trap 'exit 1' HUP INT TERM
fetch() {
    if [ -n "$source_dir" ]; then
        cp "$source_dir/$1" "$tmp/$1"
    else
        curl -fsSL "$base/$2/$1" -o "$tmp/$1"
    fi
}
fetch SHA256SUMS latest/download
# Pin the asset URL to the release named in the checksums, even if a new
# release becomes latest while the installer is running.
archive=$(awk -v arch="$arch" '$2 ~ ("^glossa-[0-9]+[.][0-9]+[.][0-9]+-" arch "-linux-portable[.]tar[.]gz$") {print $2}' "$tmp/SHA256SUMS")
if [ -z "$archive" ] || [ "$(printf '%s\n' "$archive" | wc -l)" -ne 1 ]; then
    fail "expected one $arch Linux archive in SHA256SUMS"
fi
name=${archive%-portable.tar.gz}
version=${name#glossa-}
version=${version%-"$arch"-linux}
fetch "$archive" "download/v$version"
hash=$(awk -v f="$archive" '$2 == f {print $1}' "$tmp/SHA256SUMS")
(cd "$tmp" && printf '%s  %s\n' "$hash" "$archive" | sha256sum -c -)
tar -xzf "$tmp/$archive" -C "$tmp"
app=$tmp/$name
for f in glossa glossa-cli install.sh glossa.png io.github.bropines.Glossa.desktop; do
    [ -s "$app/$f" ] || fail "missing $f in $archive"
done
# The installed copy keeps settings in XDG directories across upgrades.
rm -f "$app/portable.txt"
"$app/glossa-cli" --version || fail "this release needs Debian 12, Ubuntu 22.04 or compatible libraries"
for f in glossa glossa-cli; do
    if [ -e "$bin/$f" ] || [ -L "$bin/$f" ]; then
        [ "$(readlink "$bin/$f")" = "$root/current/$f" ] || fail "$bin/$f already belongs to another installation"
    fi
done
dest=$root/$version-$hash
if [ ! -d "$dest" ]; then mv -T "$app" "$dest"; fi
ln -s "$dest" "$tmp/current"
mv -Tf "$tmp/current" "$root/current"
for f in glossa glossa-cli; do
    ln -sfnT "$root/current/$f" "$bin/$f"
done
# Releases up to 0.1.3 shipped the menu helper without its executable bit.
sh "$root/current/install.sh" "$root/current"
echo "Start Glossa from the application menu or $bin/glossa"
case :$PATH: in *:"$bin":*) ;; *) echo "Add $bin to PATH to use glossa-cli by name." ;; esac
