#!/bin/bash
# Resume a scrub where one device had finished before the scrub was canceled.
# That device is not scrubbed again, but the status of the resumed scrub must
# still report the stats of its last scrub, not zeros.
#
# Issue: #1106

source "$TEST_TOP/common" || exit

check_prereq mkfs.btrfs
check_prereq btrfs

setup_root_helper
setup_loopdevs 2
prepare_loopdevs
TEST_DEV=${loopdevs[1]}

# Cancel the scrub and clean up before skipping the test
skip_test() {
	run_mayfail $SUDO_HELPER "$TOP/btrfs" scrub cancel "$TEST_MNT"
	wait
	run_check_umount_test_dev
	cleanup_loopdevs
	_not_run "$*"
}

# Wait up to 30 seconds for the per-device scrub status to match all the
# given patterns
wait_for_status() {
	local status
	local pattern
	local i

	for i in $(seq 30); do
		status=$(run_check_stdout $SUDO_HELPER "$TOP/btrfs" scrub status -d "$TEST_MNT")
		for pattern in "$@"; do
			if ! grep -q -- "$pattern" <<< "$status"; then
				sleep 1
				continue 2
			fi
		done
		return 0
	done
	return 1
}

# Print the raw stats of devid 1 without the status line
devid1_stats() {
	run_check_stdout $SUDO_HELPER "$TOP/btrfs" scrub status -d -R "$TEST_MNT" |
		sed -n '/(id 1) /,/last_physical/p' | grep -v '^Status:'
}

run_check $SUDO_HELPER "$TOP/mkfs.btrfs" -f -d raid1 -m raid1 "${loopdevs[@]}"
run_check_mount_test_dev
fsid=$(run_check_stdout $SUDO_HELPER "$TOP/btrfs" filesystem show "$TEST_MNT" |
	sed -n 's/.*uuid: \([0-9a-f-]*\).*/\1/p')
if [[ -z "$fsid" ]]; then
	_fail "cannot read the fsid of $TEST_MNT"
fi

if [[ ! -f "/sys/fs/btrfs/$fsid/devinfo/2/scrub_speed_max" ]]; then
	run_check_umount_test_dev
	cleanup_loopdevs
	_not_run "scrub limits not supported"
fi

run_check $SUDO_HELPER dd if=/dev/zero of="$TEST_MNT/file" bs=1M count=64
run_check "$TOP/btrfs" filesystem sync "$TEST_MNT"

# Scrubbing 64M at 1MiB/s takes about a minute. Remove the limit of devid 1
# once the scrub runs so it finishes first, then cancel the scrub of devid 2.
run_mayfail $SUDO_HELPER "$TOP/btrfs" scrub start -B --limit 1m "$TEST_MNT" &
if ! wait_for_status "Status: *running"; then
	skip_test "scrub did not start"
fi
run_check $SUDO_HELPER "$TOP/btrfs" scrub limit -d 1 -l 0 "$TEST_MNT"
if ! wait_for_status "(id 1) history" "(id 2) status"; then
	skip_test "devid 1 did not finish before devid 2"
fi
if ! run_mayfail $SUDO_HELPER "$TOP/btrfs" scrub cancel "$TEST_MNT"; then
	skip_test "scrub finished before it could be canceled"
fi
wait

before=$(devid1_stats)

# Only devid 2 is resumed
run_mayfail $SUDO_HELPER "$TOP/btrfs" scrub resume -B --limit 1m "$TEST_MNT" &
if ! wait_for_status "Status: *running"; then
	skip_test "resumed scrub is not running"
fi
during=$(devid1_stats)

run_mayfail $SUDO_HELPER "$TOP/btrfs" scrub cancel "$TEST_MNT"
wait

if [[ "$before" != "$during" ]]; then
	_fail "stats of devid 1 lost in the status of the resumed scrub"
fi

run_check_umount_test_dev
cleanup_loopdevs
