#!/bin/sh
# spruceOS (Miyoo Mini Plus / Mini Flip) launcher.

# Reading a page presses no buttons; spruce restarts these on exit.
killall -q idlemon 2>/dev/null
killall -q idle_watchdog.sh 2>/dev/null

firmware_libs=/mnt/SDCARD/spruce/miyoomini/lib:/mnt/SDCARD/miyoo/lib
# spruce.log is written every boot, so it tracks the device's last use.
last_use="/mnt/SDCARD/Saves/spruce/spruce.log /mnt/SDCARD/Saves/mini-flip-system.json"
# spruce's optional swapfile, when on.
firmware_swap=1
# MENU is the app's: quitting through it writes the session.
export RETSURF_MENU_QUIT=1

. "$(dirname "$0")/run.sh"
