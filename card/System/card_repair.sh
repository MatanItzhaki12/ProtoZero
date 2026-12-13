#!/bin/sh
# Repairs the card omega-zero runs from once the kernel has turned it read-only, as it does on a
# damaged FAT: closes what has the card open, unmounts it, checks it with fsck.fat and restarts
# the handheld, saying each step on the screen. omega-zero runs it from a copy in /tmp, for it
# closes omega-zero, and a shell reading the script off the card, as it unmounts the card.
#
#   card_repair.sh <device> <mount point> <filesystem>
set -u

UMOUNT="${AGS_UMOUNT:-umount}"
MOUNT="${AGS_MOUNT:-mount}"
FUSER="${AGS_FUSER:-fuser}"
SYNC="${AGS_SYNC:-sync}"
REBOOT="${AGS_REBOOT:-reboot}"
SLEEP="${AGS_SLEEP:-sleep}"
SPLASH="${AGS_SPLASH:-/usr/bin/baseos-splash}"
FSCK_FAT="${AGS_FSCK_FAT:-/usr/sbin/fsck.fat}"
MOUNTS="${AGS_MOUNTS:-/proc/mounts}"
LOG="${AGS_REPAIR_LOG:-/tmp/omega-card-repair.log}"
# fsck.fat fixes what it can a pass at a time: it is run until a pass finds nothing
PASSES=4

log() {
	echo "$(date '+%F %T') $*" >> "$LOG"
}

say() {
	"$SPLASH" --important -1 "$1" 2>/dev/null
	log "$1"
}

options() {
	awk -v m="$1" '$2 == m { o = $4 } END { print o }' "$MOUNTS"
}

restart() {
	say "$1"
	$SLEEP 2
	$SYNC
	$REBOOT || $REBOOT -f
	exit 0
}

if [ $# -ne 3 ]; then
	log "expected the device, the mount point and the filesystem, got: $*"
	exit 2
fi
dev="$1"
dir="$2"
fs="$3"
case "$fs" in
vfat | msdos) ;;
*) restart "CARD IS $fs: CHECK IT ON A COMPUTER" ;;
esac

say "UNMOUNTING CARD"
$SYNC
$UMOUNT "$dir" 2>/dev/null
if [ -n "$(options "$dir")" ]; then
	$FUSER -km "$dir" 2>/dev/null
	$SLEEP 1
	$UMOUNT "$dir" 2>/dev/null
fi
if [ -n "$(options "$dir")" ]; then
	# still held: checked read-only in place, then a forced restart, as nothing writes it now
	$MOUNT -o remount,ro "$dir" 2>/dev/null
	case ",$(options "$dir")," in
	*,ro,*) log "could not unmount $dir, checking it read-only" ;;
	*) restart "REPAIR FAILED: CHECK THE CARD ON A COMPUTER" ;;
	esac
fi

say "REPAIRING CARD"
pass=0
while [ "$pass" -lt "$PASSES" ]; do
	pass=$((pass + 1))
	"$FSCK_FAT" -a "$dev" >> "$LOG" 2>&1
	check=$?
	log "fsck.fat -a $dev pass $pass exit $check"
	[ "$check" -eq 1 ] || break
done
case "$check" in
0 | 1) restart "CARD REPAIRED: RESTARTING" ;;
*) restart "REPAIR FAILED: CHECK THE CARD ON A COMPUTER" ;;
esac
