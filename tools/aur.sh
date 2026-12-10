#!/bin/sh
# Make the AUR's mote-jellyfin (built from source) and mote-jellyfin-bin (the
# release's tarball) for a release: packaging/aur's PKGBUILDs with its
# version and checksums, and their .SRCINFO, in target/aur/PACKAGE. Needs
# makepkg (Arch). With `publish`, they go to the AUR, which needs an AUR
# account with your SSH key (GIT_SSH_COMMAND picks another key).
#
#   tools/aur.sh v0.8.1           # then try one: cd target/aur/mote-jellyfin-bin && makepkg
#   tools/aur.sh v0.8.1 publish
#
# The AUR's "mote" is another program (a text editor), hence the names.
set -eu
cd "$(dirname "$0")/.."
tag=${1:?which release? like v0.8.1}
publish=${2:-}
version=${tag#v}
url=https://github.com/JoaoTRoxo/mote
fail() {
    echo "aur: $*" >&2
    exit 1
}

tarball=mote-$version-linux-x86_64.tar.gz
bin_sum=$(curl -sSfL "$url/releases/download/$tag/SHA256SUMS" | awk -v f="$tarball" '$2 == f { print $1 }')
[ -n "$bin_sum" ] || fail "$tag's SHA256SUMS has no $tarball"
src_sum=$(curl -sSfL "$url/archive/refs/tags/$tag.tar.gz" | sha256sum | cut -d' ' -f1)

for pkg in mote-jellyfin mote-jellyfin-bin; do
    case $pkg in
        *-bin) sum=$bin_sum ;;
        *) sum=$src_sum ;;
    esac
    out=target/aur/$pkg
    rm -rf "$out"
    if [ "$publish" = publish ]; then
        git clone -q "ssh://aur@aur.archlinux.org/$pkg.git" "$out"
    else
        mkdir -p "$out"
    fi
    sed -e "s/^pkgver=.*/pkgver=$version/" \
        -e "s/^sha256sums=.*/sha256sums=('$sum')/" \
        "packaging/aur/$pkg/PKGBUILD" > "$out/PKGBUILD"
    (cd "$out" && makepkg --printsrcinfo > .SRCINFO)
    if [ "$publish" = publish ]; then
        git -C "$out" add PKGBUILD .SRCINFO
        if git -C "$out" diff --cached --quiet; then
            echo "aur: $pkg is already at $version"
        else
            git -C "$out" commit -q -m "Update to $version"
            git -C "$out" push -q origin HEAD:master
            echo "aur: published $pkg $version"
        fi
    else
        echo "$out"
    fi
done
