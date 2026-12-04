#!/usr/bin/env bash
# Finishes the `.app` `cargo packager` made and wraps it in a `.dmg`.
#
#     tools/ci/macos_image.sh "<product name>" <qml folder> <dmg>
#
# `macdeployqt` puts the frameworks, plugins and QML modules inside the `.app`. It alters the
# binaries, and on ARM an altered binary without a valid signature is killed on opening: the
# ad-hoc signature is redone afterwards. The `.dmg` comes from `hdiutil` because `cargo packager`'s
# `dmg` would rebuild the `.app` on top of what `macdeployqt` did; it carries the Applications
# shortcut, as `cargo packager`'s did.
set -euo pipefail
produto=$1
qml=$2
dmg=$3
app="target/pacotes/$produto.app"
macdeployqt "$app" -qmldir="$GITHUB_WORKSPACE/$qml"
codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"
raiz=$(mktemp -d)
cp -R "$app" "$raiz/"
ln -s /Applications "$raiz/Applications"
# On the runner `hdiutil` sometimes fails with "Resource busy": some system service is still
# holding the temporary volume. Trying again after a few seconds solves it.
for tentativa in 1 2 3 4 5; do
  hdiutil create -volname "$produto" -srcfolder "$raiz" -ov -format UDZO "$dmg" && break
  [[ $tentativa == 5 ]] && exit 1
  sleep $((tentativa * 5))
done
rm -rf "$raiz"
