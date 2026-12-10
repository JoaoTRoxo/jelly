#!/bin/sh
# Build Mote's Flatpak from this checkout in Flathub's builder image (with
# Docker, so nothing gets installed on this machine), and check it with
# Flathub's linter. The bundle lands in target/flatpak/mote.flatpak, for
# `flatpak install --user target/flatpak/mote.flatpak`. `docker volume rm
# mote-flatpak-runtimes` frees the space its runtimes take.
#
#   tools/flatpak.sh                 # build and lint
#   tools/flatpak.sh sources         # regenerate cargo-sources.json (uv)
#   tools/flatpak.sh flathub v0.8.1  # the Flathub repository's files for
#                                    # that release, in target/flathub
#
# packaging/flatpak/cargo-sources.json lists the crates in Cargo.lock for the
# offline build: regenerate it whenever Cargo.lock changes. Built here, the
# repo's lint reports appstream-external-screenshot-url and
# appstream-remote-icon-not-mirrored: its catalogue has the media as paths
# under media_baseurl, where the linter looks for whole dl.flathub.org URLs.
set -eu
cd "$(dirname "$0")/.."
id=io.github.joaotroxo.Mote
dir=packaging/flatpak
image=ghcr.io/flathub-infra/flatpak-github-actions:gnome-51
generator=https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/master/cargo/flatpak-cargo-generator.py

sources() {
    mkdir -p target/flatpak-tools
    curl -sSfL -o target/flatpak-tools/flatpak-cargo-generator.py "$generator"
    uv run --quiet --script target/flatpak-tools/flatpak-cargo-generator.py \
        Cargo.lock -o $dir/cargo-sources.json
}

# The release's manifest, building Mote from its tag instead of a checkout
flathub() {
    tag=$1
    commit=$(git rev-parse "$tag^{commit}")
    rm -rf target/flathub
    mkdir -p target/flathub
    git show "$tag:$dir/cargo-sources.json" > target/flathub/cargo-sources.json
    git show "$tag:$dir/$id.yml" | awk -v tag="$tag" -v commit="$commit" '
        NR == 1 {
            print "# Made from packaging/flatpak in https://github.com/JoaoTRoxo/mote"
            print "# by tools/flatpak.sh: change it there."
        }
        !body && /^#/ { next }
        { body = 1 }
        /# MOTE-SOURCE/ {
            print "      - type: git"
            print "        url: https://github.com/JoaoTRoxo/mote.git"
            print "        tag: " tag
            print "        commit: " commit
            skip = 1
            next
        }
        skip && /^      - cargo-sources.json$/ { skip = 0 }
        !skip
    ' > target/flathub/$id.yml
    echo target/flathub
}

build() {
    mkdir -p target/flatpak
    # As root in the container; the files are yours again afterwards. The
    # runtimes it installs stay in a Docker volume, for the next build
    docker run --rm --privileged -v "$PWD:/src" -w /src/target/flatpak \
        -v mote-flatpak-runtimes:/var/lib/flatpak \
        -e OWNER="$(id -u):$(id -g)" -e MANIFEST="/src/$dir/$id.yml" -e ID="$id" \
        "$image" sh -euc '
            trap "chown -R \"\$OWNER\" /src/target/flatpak" EXIT
            # The last build'"'"'s git mirrors are yours, not root'"'"'s
            git config --global --add safe.directory "*"
            # Screenshots mirrored as Flathub'"'"'s builders do, for the linter
            flatpak-builder --force-clean --disable-rofiles-fuse --ccache \
                --install-deps-from=flathub --state-dir=state --repo=repo \
                --mirror-screenshots-url=https://dl.flathub.org/media \
                build "$MANIFEST"
            flatpak build-bundle repo mote.flatpak "$ID"
            # It starts, with every library it needs in the sandbox
            flatpak install -y --noninteractive --reinstall --bundle mote.flatpak
            flatpak run --command=sh "$ID" -c "! ldd /app/bin/mote | grep \"not found\""
            flatpak run "$ID" --version
            flatpak-builder-lint manifest "$MANIFEST" || true
            flatpak-builder-lint repo repo || true
        '
    echo target/flatpak/mote.flatpak
}

case ${1:-build} in
    build) build ;;
    sources) sources ;;
    flathub) flathub "${2:?flathub needs a tag, like v0.8.1}" ;;
    *) echo "usage: tools/flatpak.sh [build | sources | flathub TAG]" >&2; exit 2 ;;
esac
