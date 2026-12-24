#!/usr/bin/env bash
# Signs one interface's self-replacing packages for the emulator's updater.
#
#     tools/ci/sign_packages.sh <qt|htpc> <system-architecture> "<product name>"
#
# The updater only installs what matches the public key embedded in it (`PUBLIC_KEY` in
# `src/ui/updater.rs`). Each package that replaces itself gets a `.sig` next to it, and the
# release gathers them into `latest-<interface>.json` with `tools/update_manifest.py`. Without the
# secret — on a fork, or when called from `ci.yml` — the packages go out without `.sig`, and the
# release only notifies, with the page.
set -euo pipefail
interface=$1
nome=$2
produto=$3
if [ -z "${CARGO_PACKAGER_SIGN_PRIVATE_KEY:-}" ]; then
  echo "::warning::no ZEEBX_ATUALIZADOR_CHAVE secret: the $interface packages go out unsigned"
  exit 0
fi
cd target/pacotes
if [ "$RUNNER_OS" = "macOS" ]; then
  # The updater unwraps the `.tar.gz` skipping the first level: the root has to be the `.app`,
  # already with the `macdeployqt` Qt and the ad-hoc signature. Without `COPYFILE_DISABLE` macOS
  # tar stuffs AppleDouble `._*` files inside the bundle.
  COPYFILE_DISABLE=1 tar -czf "zeebx-standalone-$interface-$nome.app.tar.gz" "$produto.app"
fi
for pacote in "zeebx-standalone-$interface-$nome.AppImage" \
              "zeebx-standalone-$interface-$nome-setup.exe" \
              "zeebx-standalone-$interface-$nome.app.tar.gz"; do
  [ -f "$pacote" ] || continue
  cargo packager signer sign "$pacote"
done
