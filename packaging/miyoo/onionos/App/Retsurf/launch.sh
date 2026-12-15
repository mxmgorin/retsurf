#!/bin/sh
# OnionOS (Miyoo Mini Plus / Flip) launcher.
sysdir=/mnt/SDCARD/.tmp_update

firmware_libs="$sysdir/lib/parasyte:$sysdir/lib:/mnt/SDCARD/miyoo/lib"
# keymon rewrites system.json on any volume or brightness change, so it tracks
# the device's last use.
last_use="/appconfigs/system.json /mnt/SDCARD/Saves/CurrentProfile"
# Onion brings 128 MB of its own.
firmware_swap=1
# MENU is the app's: `pressMenu2Kill` is a SIGKILL, and quitting writes the session.
export RETSURF_MENU_QUIT=1

. "$(dirname "$0")/run.sh"
