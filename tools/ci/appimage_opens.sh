#!/usr/bin/env bash
# Opens an AppImage on a virtual screen, which catches what it is missing: a library, a plugin or
# a QML module. The window stays open until the `timeout`; exiting earlier, or QML complaining
# about a module, is a failure. ALSA and the rest of what every desktop has stay out of the
# AppImage on purpose.
#
#     tools/ci/appimage_opens.sh <file.AppImage>
set -euo pipefail
appimage=$1
export APPIMAGE_EXTRACT_AND_RUN=1
export QT_FORCE_STDERR_LOGGING=1
mkdir -p "$RUNNER_TEMP/cfg/zeebx"
# Without the `install-qt-action` Qt on the path: the AppImage has to find its own.
unset LD_LIBRARY_PATH QT_PLUGIN_PATH QML2_IMPORT_PATH
log="$RUNNER_TEMP/abre-$(basename "$appimage").log"
set +e
XDG_CONFIG_HOME="$RUNNER_TEMP/cfg" timeout 15 xvfb-run -a "$appimage" > "$log" 2>&1
saida=$?
set -e
cat "$log"
[ "$saida" = 124 ] || { echo "$appimage exited with $saida before the time was up"; exit 1; }
if grep -iE "is not installed|could not load|failed to load" "$log"; then exit 1; fi
