#!/bin/bash
# The compression type of --compress is taken by its whole name. An empty name,
# a prefix of one or an unknown one is refused with an error, not taken as zlib,
# lzo or zstd.

source "$TEST_TOP/common" || exit

check_prereq mkfs.btrfs

setup_root_helper
prepare_test_dev

tmp=$(_mktemp_dir mkfs-compress-type)
run_check touch "$tmp/file"

for comp in "" ":3" z zl zs zst l lz "z:3" zlibx gzip; do
	out=$(run_mustfail_stdout "mkfs.btrfs --compress '$comp' accepted" \
		$SUDO_HELPER "$TOP/mkfs.btrfs" -f --rootdir "$tmp" \
		--compress "$comp" "$TEST_DEV")
	if ! echo "$out" | grep -q "unknown compression type"; then
		_fail "no expected error message for --compress '$comp'"
	fi
done

# The whole names are taken
for comp in no zlib lzo zstd zlib:9 zstd:15; do
	run_check_mkfs_test_dev --rootdir "$tmp" --compress "$comp"
done

run_check rm -rf -- "$tmp"
