#!/bin/sh
# Write the WinGet manifests for a published release (the Windows setup), in
# target/winget/manifests/j/JoaoTRoxo/Mote/VERSION, as microsoft/winget-pkgs
# lays them out. For the first submission: after that, the Release workflow
# sends each release's update with wingetcreate.
#
#   tools/winget.sh v0.8.0
set -eu
cd "$(dirname "$0")/.."
tag=${1:?which release? like v0.8.0}
version=${tag#v}
url=https://github.com/JoaoTRoxo/mote
id=JoaoTRoxo.Mote
schema=1.10.0
fail() {
    echo "winget: $*" >&2
    exit 1
}

sum=$(curl -sSfL "$url/releases/download/$tag/SHA256SUMS" \
    | awk '$2 == "mote-windows-setup.exe" { print toupper($1) }')
[ -n "$sum" ] || fail "$tag's SHA256SUMS has no mote-windows-setup.exe"
date=$(sed -n "s/^## \[$version\] - \([0-9-]*\)$/\1/p" CHANGELOG.md)
[ -n "$date" ] || fail "CHANGELOG.md has no $version"
out=target/winget/manifests/j/JoaoTRoxo/Mote/$version
rm -rf "$out"
mkdir -p "$out"

cat > "$out/$id.yaml" <<EOF
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.version.$schema.schema.json

PackageIdentifier: $id
PackageVersion: $version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: $schema
EOF

# The setup is Velopack's: it installs for the user alone, into
# %LOCALAPPDATA%\\io.github.joaotroxo.Mote, under that uninstall key, and
# Mote then updates itself
cat > "$out/$id.installer.yaml" <<EOF
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.installer.$schema.schema.json

PackageIdentifier: $id
PackageVersion: $version
InstallerLocale: en-US
InstallerType: exe
Scope: user
InstallModes:
- interactive
- silent
- silentWithProgress
InstallerSwitches:
  Silent: --silent
  SilentWithProgress: --silent
  Log: --log "<LOGPATH>"
  InstallLocation: --installto "<INSTALLPATH>"
UpgradeBehavior: install
ProductCode: io.github.joaotroxo.Mote
ReleaseDate: $date
AppsAndFeaturesEntries:
- DisplayName: Mote
  Publisher: Mote contributors
  ProductCode: io.github.joaotroxo.Mote
Installers:
- Architecture: x64
  InstallerUrl: $url/releases/download/$tag/mote-windows-setup.exe
  InstallerSha256: $sum
ManifestType: installer
ManifestVersion: $schema
EOF

cat > "$out/$id.locale.en-US.yaml" <<EOF
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.defaultLocale.$schema.schema.json

PackageIdentifier: $id
PackageVersion: $version
PackageLocale: en-US
Publisher: Joao Roxo
PublisherUrl: https://github.com/JoaoTRoxo
PublisherSupportUrl: $url/issues
Author: Joao Roxo
PackageName: Mote
PackageUrl: $url
License: GPL-3.0-or-later
LicenseUrl: $url/blob/main/LICENSE
ShortDescription: A native Jellyfin client that plays everything directly with mpv
Description: |-
  Mote is a client for Jellyfin media servers. It plays every file as it is with mpv, so the server never has to transcode: MKV, 10-bit HEVC, AV1, Opus, FLAC, styled ASS subtitles with their fonts and PGS subtitles all play directly, with hardware decoding.
  It resumes where you left off on any device, skips intros and credits, picks audio and subtitle tracks by your Jellyfin language settings, can show two subtitles at once, and requests what isn't in the library yet through Seerr.
Moniker: mote
Tags:
- jellyfin
- jellyseerr
- media-player
- mpv
- seerr
- video
- video-player
ReleaseNotesUrl: $url/releases/tag/$tag
ManifestType: defaultLocale
ManifestVersion: $schema
EOF
echo "$out"
