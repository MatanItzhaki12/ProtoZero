#!/bin/sh
set -eu

HERE="$(cd "$(dirname "$0")" && pwd)"
SCRIPT="$HERE/System/card_repair.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT HUP INT TERM

# stand-ins for the system's commands, each noting it was run in $TMP/ran
stub() {
	printf '#!/bin/sh\necho "%s $*" >> "%s/ran"\n%s\n' "$1" "$TMP" "$2" > "$TMP/$1"
	chmod +x "$TMP/$1"
}
stub umount 'echo > "'"$TMP"'/mounts"'
stub mount ''
stub fuser ''
stub sync ''
stub reboot ''
stub sleep ''
stub splash 'echo "$3" >> "'"$TMP"'/said"'

repair() {
	: > "$TMP/ran"
	: > "$TMP/said"
	echo "/dev/mmcblk0p7 /mnt/sdcard vfat ro,noatime 0 0" > "$TMP/mounts"
	AGS_UMOUNT="$TMP/umount" AGS_MOUNT="$TMP/mount" AGS_FUSER="$TMP/fuser" \
		AGS_SYNC="$TMP/sync" AGS_REBOOT="$TMP/reboot" AGS_SLEEP="$TMP/sleep" \
		AGS_SPLASH="$TMP/splash" AGS_FSCK_FAT="$TMP/fsck" AGS_MOUNTS="$TMP/mounts" \
		AGS_REPAIR_LOG="$TMP/log" sh "$SCRIPT" "$@"
}

expect_said() {
	if ! grep -qx "$1" "$TMP/said"; then
		echo "$2: never said \"$1\", said:" >&2
		cat "$TMP/said" >&2
		exit 1
	fi
}

expect_ran() {
	if ! grep -q "^$1" "$TMP/ran"; then
		echo "$2: never ran $1, ran:" >&2
		cat "$TMP/ran" >&2
		exit 1
	fi
}

# a pass that fixes something, then one that finds nothing
echo 0 > "$TMP/fixes"
stub fsck 'n=$(cat "'"$TMP"'/fixes"); echo $((n + 1)) > "'"$TMP"'/fixes"; [ "$n" -ge 1 ] || exit 1'
repair /dev/mmcblk0p7 /mnt/sdcard vfat
expect_ran "umount /mnt/sdcard" "a repaired card"
expect_ran "fsck -a /dev/mmcblk0p7" "a repaired card"
expect_said "CARD REPAIRED: RESTARTING" "a repaired card"
expect_ran "reboot" "a repaired card"
[ "$(cat "$TMP/fixes")" = 2 ] || {
	echo "fsck ran $(cat "$TMP/fixes") times, not until a pass found nothing" >&2
	exit 1
}

# a card fsck cannot put right
stub fsck 'exit 4'
repair /dev/mmcblk0p7 /mnt/sdcard vfat
expect_said "REPAIR FAILED: CHECK THE CARD ON A COMPUTER" "a card past repair"
expect_ran "reboot" "a card past repair"

# a card held open that will not unmount is checked read-only in place
stub umount ''
stub fsck 'exit 0'
repair /dev/mmcblk0p7 /mnt/sdcard vfat
expect_ran "fuser -km /mnt/sdcard" "a held card"
expect_ran "mount -o remount,ro /mnt/sdcard" "a held card"
expect_said "CARD REPAIRED: RESTARTING" "a held card"

# a filesystem fsck.fat does not know is left alone
: > "$TMP/fixes"
stub fsck 'echo ran > "'"$TMP"'/fixes"'
repair /dev/mmcblk0p7 /mnt/sdcard exfat
expect_said "CARD IS exfat: CHECK IT ON A COMPUTER" "an exFAT card"
if [ -s "$TMP/fixes" ]; then
	echo "fsck.fat ran on an exFAT card" >&2
	exit 1
fi

echo "card_repair: ok"
