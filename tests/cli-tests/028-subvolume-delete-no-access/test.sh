#!/bin/bash
# Delete a subvolume that the user cannot open, as an unprivileged user. The
# command must fail with an error message, not silently.

source "$TEST_TOP/common" || exit

check_prereq mkfs.btrfs
check_prereq btrfs

setup_root_helper
prepare_test_dev

# Use the current user, or nobody if running as root
as_user=()
if [ "$UID" -eq 0 ]; then
	if ! type -p setpriv &> /dev/null; then
		_not_run "setpriv not found, needed to run as unprivileged user"
	fi
	as_user=(setpriv --reuid=65534 --regid=65534 --clear-groups)
	if ! "${as_user[@]}" test -x "$TOP/btrfs" ||
	   ! "${as_user[@]}" test -d "$TEST_MNT"; then
		_not_run "btrfs or mount point not accessible by uid 65534"
	fi
fi

run_check_mkfs_test_dev
run_check_mount_test_dev

run_check $SUDO_HELPER "$TOP/btrfs" subvolume create "$TEST_MNT/subv"
run_check $SUDO_HELPER chmod go-rwx "$TEST_MNT/subv"

out=$(run_mustfail_stdout "subvolume delete without access succeeded" \
	"${as_user[@]}" "$TOP/btrfs" subvolume delete "$TEST_MNT/subv")
if ! echo "$out" | grep -q "^ERROR: "; then
	_fail "no error message from failed subvolume delete"
fi

run_check $SUDO_HELPER "$TOP/btrfs" subvolume delete "$TEST_MNT/subv"
run_check_umount_test_dev
