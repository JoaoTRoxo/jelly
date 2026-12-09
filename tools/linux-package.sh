#!/bin/sh
# Make the Linux release tarball, target/package/mote-VERSION-linux-ARCH.tar.gz:
# bin/mote, its launcher entry, icon, AppStream metadata and shell
# completions under share/,
# the documentation, and install.sh to install it all into ~/.local. It uses
# the system's GTK, libadwaita and libmpv (see the README for versions).
#
#   tools/linux-package.sh
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
name=mote-$version-linux-$(uname -m)
stage=target/package/$name
id=io.github.joaotroxo.Mote
rm -rf target/package
cargo build --release --locked
install -Dm755 target/release/mote "$stage/bin/mote"
install -Dm644 data/$id.desktop "$stage/share/applications/$id.desktop"
install -Dm644 data/$id.svg "$stage/share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 data/$id.metainfo.xml "$stage/share/metainfo/$id.metainfo.xml"
install -Dm644 data/completions/mote.bash "$stage/share/bash-completion/completions/mote"
install -Dm644 data/completions/_mote "$stage/share/zsh/site-functions/_mote"
install -Dm644 data/completions/mote.fish "$stage/share/fish/vendor_completions.d/mote.fish"
install -Dm644 -t "$stage/share/doc/mote" README.md CHANGELOG.md LICENSE
install -Dm755 install.sh "$stage/install.sh"
tar -C target/package -czf "target/package/$name.tar.gz" "$name"
echo "target/package/$name.tar.gz"
