#!/usr/bin/env bash
# Gives the packages `cargo packager` just made in `target/pacotes` the names the release, the
# updater manifest (`tools/update_manifest.py`) and the downloads page (`docs/site.js`) know:
# `zeebx-standalone-<interface>-<system>-<architecture>…`.
#
#     tools/ci/rename_packages.sh <qt|htpc> <system-architecture>
#
# Both interfaces package into the same folder, one after the other, so a file that already has
# its final name belongs to the one before and is left alone.
set -euo pipefail
interface=$1
nome=$2
cd target/pacotes
for arquivo in *; do
  case "$arquivo" in
    zeebx-standalone-*) continue ;;
    *-setup.exe) novo="zeebx-standalone-$interface-$nome-setup.exe" ;;
    *.AppImage)  novo="zeebx-standalone-$interface-$nome.AppImage" ;;
    *.dmg)       novo="zeebx-standalone-$interface-$nome.dmg" ;;
    *)           continue ;;
  esac
  mv -- "$arquivo" "$novo"
  echo "$arquivo -> $novo"
done
