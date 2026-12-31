#!/bin/bash
# Resume a scrub of a single device on the whole filesystem. The other device
# was never scrubbed. It must be skipped and get no record in the status.

source "$TEST_TOP/common" || exit

check_prereq mkfs.btrfs
check_prereq btrfs

setup_root_helper
setup_loopdevs 2
prepare_loopdevs
TEST_DEV=${loopdevs[1]}

run_check $SUDO_HELPER "$TOP/mkfs.btrfs" -f -d raid1 -m raid1 "${loopdevs[@]}"
run_check_mount_test_dev
run_check $SUDO_HELPER dd if=/dev/zero of="$TEST_MNT/file" bs=1M count=64
run_check "$TOP/btrfs" filesystem sync "$TEST_MNT"

# Scrubbing 64M at 1MiB/s takes about a minute
run_mayfail $SUDO_HELPER "$TOP/btrfs" scrub start -B --limit 1m "$TEST_DEV" &
canceled=false
for i in $(seq 30); do
	if run_mayfail $SUDO_HELPER "$TOP/btrfs" scrub cancel "$TEST_MNT"; then
		canceled=true
		break
	fi
	sleep 0.2
done
wait
if ! $canceled; then
	run_check_umount_test_dev
	cleanup_loopdevs
	_not_run "cannot cancel the scrub, scrub limits may not be supported"
fi

resume=$(run_check_stdout $SUDO_HELPER "$TOP/btrfs" scrub resume -B "$TEST_MNT") ||
	_fail "resume failed"
if ! grep -q 'Status: *finished' <<< "$resume"; then
	_fail "resume did not report the status of the scrub"
fi
status=$(run_check_stdout $SUDO_HELPER "$TOP/btrfs" scrub status -d "$TEST_MNT") ||
	_fail "cannot read the scrub status"
if ! grep -q '(id 1) history' <<< "$status"; then
	_fail "no record of the resumed device"
fi
if grep -Eq '\(id 2\) (history|status)' <<< "$status"; then
	_fail "device that was never scrubbed has a scrub record"
fi

run_check_umount_test_dev
cleanup_loopdevs
