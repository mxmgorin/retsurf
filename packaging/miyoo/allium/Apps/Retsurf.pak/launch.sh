#!/bin/sh
# Allium (Miyoo Mini Plus / Flip) launcher.

firmware_libs=/mnt/SDCARD/miyoo/lib
# allium.log is written every session, so it tracks the device's last use.
last_use="/mnt/SDCARD/allium.log /mnt/SDCARD/.allium/state"
# Allium ignores a bare MENU, so it is the way out; MENU combos stay Allium's.
export RETSURF_MENU_QUIT=1

. "$(dirname "$0")/run.sh"
