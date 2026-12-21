#!/bin/bash
# Test "btrfs restore" on uncompressed file extents that reference only a part
# of their disk extent

source "$TEST_TOP/common" || exit

check_prereq mkfs.btrfs
check_prereq btrfs
check_global_prereq md5sum
check_global_prereq fallocate

setup_root_helper
prepare_test_dev

tmp=$(_mktemp_dir "restore-destination")
run_check_mkfs_test_dev
run_check_mount_test_dev

# Preallocated extent, 4K written at every 8K
run_check $SUDO_HELPER fallocate -l 512K "$TEST_MNT/prealloc"
for i in $(seq 0 2 127); do
	run_check $SUDO_HELPER dd if=/dev/urandom of="$TEST_MNT/prealloc" bs=4k \
		seek="$i" count=1 conv=notrunc status=noxfer
done

# One extent written at once, then 4K overwritten at every 8K
run_check $SUDO_HELPER dd if=/dev/urandom of="$TEST_MNT/overwrite" bs=512k \
	count=1 status=noxfer
run_check "$TOP/btrfs" filesystem sync "$TEST_MNT"
for i in $(seq 0 2 127); do
	run_check $SUDO_HELPER dd if=/dev/urandom of="$TEST_MNT/overwrite" bs=4k \
		seek="$i" count=1 conv=notrunc status=noxfer
done
run_check "$TOP/btrfs" filesystem sync "$TEST_MNT"

md5_prealloc=$(run_check_stdout md5sum "$TEST_MNT/prealloc" | cut -d ' ' -f 1)
md5_overwrite=$(run_check_stdout md5sum "$TEST_MNT/overwrite" | cut -d ' ' -f 1)
run_check_umount_test_dev

run_check $SUDO_HELPER "$TOP/btrfs" restore "$TEST_DEV" "$tmp"
md5_prealloc_after=$(run_check_stdout md5sum "$tmp/prealloc" | cut -d ' ' -f 1)
md5_overwrite_after=$(run_check_stdout md5sum "$tmp/overwrite" | cut -d ' ' -f 1)

rm -rf -- "$tmp"

if [ "$md5_prealloc" != "$md5_prealloc_after" ]; then
	_fail "md5 checksum mismatch for preallocated file"
fi
if [ "$md5_overwrite" != "$md5_overwrite_after" ]; then
	_fail "md5 checksum mismatch for overwritten file"
fi
