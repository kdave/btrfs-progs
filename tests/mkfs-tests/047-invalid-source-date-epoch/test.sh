#!/bin/bash
# An invalid SOURCE_DATE_EPOCH must leave the target untouched.

source "$TEST_TOP/common" || exit

check_prereq mkfs.btrfs
check_global_prereq cmp

check_invalid_epoch() {
	SOURCE_DATE_EPOCH=invalid run_mustfail_stdout \
		"mkfs accepted an invalid SOURCE_DATE_EPOCH" \
		"$TOP/mkfs.btrfs" -f "$@" > "$tmp/output"
	run_check grep -F "invalid SOURCE_DATE_EPOCH" "$tmp/output"
}

tmp=$(_mktemp_dir mkfs-invalid-epoch)
echo "keep this data" > "$tmp/image"
run_check truncate -s 256M "$tmp/image"
run_check cp --sparse=always "$tmp/image" "$tmp/original"

check_invalid_epoch "$tmp/image"
run_check cmp "$tmp/original" "$tmp/image"

# --rootdir can zero or create the output file before device preparation.
run_check mkdir "$tmp/source"
check_invalid_epoch --rootdir "$tmp/source" "$tmp/image"
run_check cmp "$tmp/original" "$tmp/image"
check_invalid_epoch --rootdir "$tmp/source" "$tmp/new-image"
run_check test ! -e "$tmp/new-image"

rm -rf -- "$tmp"
