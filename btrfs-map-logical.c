/*
 * Copyright (C) 2009 Oracle.  All rights reserved.
 *
 * This program is free software; you can redistribute it and/or
 * modify it under the terms of the GNU General Public
 * License v2 as published by the Free Software Foundation.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
 * General Public License for more details.
 *
 * You should have received a copy of the GNU General Public
 * License along with this program; if not, write to the
 * Free Software Foundation, Inc., 59 Temple Place - Suite 330,
 * Boston, MA 021110-1307, USA.
 */

#include "kerncompat.h"
#include <stdio.h>
#include <stdlib.h>
#include <fcntl.h>
#include <unistd.h>
#include <getopt.h>
#include <errno.h>
#include <string.h>
#include "kernel-lib/sizes.h"
#include "kernel-lib/overflow.h"
#include "kernel-shared/accessors.h"
#include "kernel-shared/uapi/btrfs_tree.h"
#include "kernel-shared/ctree.h"
#include "kernel-shared/extent_io.h"
#include "kernel-shared/volumes.h"
#include "kernel-shared/disk-io.h"
#include "common/internal.h"
#include "common/messages.h"
#include "common/help.h"
#include "common/extent-cache.h"
#include "common/extent-tree-utils.h"
#include "common/string-utils.h"
#include "common/cpu-utils.h"
#include "crypto/hash.h"
#include "cmds/commands.h"

#define BUFFER_SIZE SZ_64K

/* we write the mirror info to stdout unless they are dumping the data
 * to stdout
 * */
static FILE *info_file;

static int __print_mapping_info(struct btrfs_fs_info *fs_info, u64 logical,
				u64 len, int mirror_num)
{
	struct btrfs_multi_bio *multi = NULL;
	u64 cur_offset = 0;
	u64 cur_len;
	int ret = 0;

	while (cur_offset < len) {
		struct btrfs_device *device;
		int i;

		cur_len = len - cur_offset;
		ret = btrfs_map_block(fs_info, READ, logical + cur_offset,
				      &cur_len, &multi, mirror_num, NULL);
		if (ret) {
			errno = -ret;
			fprintf(info_file,
				"Error: fails to map mirror%d logical %llu: %m\n",
				mirror_num, logical);
			return ret;
		}
		for (i = 0; i < multi->num_stripes; i++) {
			device = multi->stripes[i].dev;
			fprintf(info_file,
				"mirror %d logical %llu physical %llu device %s\n",
				mirror_num, logical + cur_offset,
				multi->stripes[0].physical,
				device->name);
		}
		free(multi);
		multi = NULL;
		cur_offset += cur_len;
	}
	return ret;
}

/*
 * Caller *MUST* ensure the range [logical,logical+len) is in one chunk.
 */
static int print_mapping_info(struct btrfs_fs_info *fs_info, u64 logical,
			      u64 len)
{
	int num_copies;
	int mirror_num;
	int ret = 0;

	num_copies = btrfs_num_copies(fs_info, logical, len);
	for (mirror_num = 1; mirror_num <= num_copies; mirror_num++) {
		ret = __print_mapping_info(fs_info, logical, len, mirror_num);
		if (ret < 0)
			return ret;
	}
	return ret;
}

/*
 * Return 0 if everything is fine.
 * Return <0 for error.
 */
static int write_extent_content(struct btrfs_fs_info *fs_info, int out_fd,
				u64 logical, u64 length, int mirror)
{
	char buffer[BUFFER_SIZE];
	u64 cur_offset = 0;
	u64 cur_len;
	int ret = 0;

	while (cur_offset < length) {
		cur_len = min_t(u64, length - cur_offset, BUFFER_SIZE);
		ret = read_data_from_disk(fs_info, buffer,
					  logical + cur_offset, &cur_len,
					  mirror);
		if (ret < 0) {
			errno = -ret;
			error("failed to read extent at [%llu, %llu]: %m",
				logical, logical + length);
			return ret;
		}
		ret = write(out_fd, buffer, cur_len);
		if (ret < 0 || ret != cur_len) {
			if (ret < 0)
				ret = -errno;
			else
				ret = -EINTR;
			errno = -ret;
			error("output file write failed: %m");
			return ret;
		}
		cur_offset += cur_len;
	}
	return 0;
}

static const char * const map_logical_usage[] = {
	"btrfs-map-logical [options] device",
	"Map logical address on a device",
	"",
	OPTLINE("-l OFFSET", "logical extent to map"),
	OPTLINE("-c COPY", "copy of the extent to read (usually 1 or 2)"),
	OPTLINE("-o FILE", "output file to hold the extent"),
	OPTLINE("-b BYTES", "number of bytes to read"),
	NULL
};

static const struct cmd_struct map_logical_cmd = {
	.usagestr = map_logical_usage
};

int main(int argc, char **argv)
{
	struct cache_tree root_cache;
	struct btrfs_root *root;
	char *dev;
	char *output_file = NULL;
	u64 copy = 0;
	u64 logical = 0;
	u64 bytes = 0;
	u64 cur_logical = 0;
	u64 end;
	int out_fd = -1;
	int ret = 0;

	while(1) {
		int c;
		static const struct option long_options[] = {
			/* { "byte-count", 1, NULL, 'b' }, */
			{ "logical", required_argument, NULL, 'l' },
			{ "copy", required_argument, NULL, 'c' },
			{ "output", required_argument, NULL, 'o' },
			{ "bytes", required_argument, NULL, 'b' },
			{ NULL, 0, NULL, 0}
		};

		c = getopt_long(argc, argv, "l:c:o:b:", long_options, NULL);
		if (c < 0)
			break;
		switch(c) {
			case 'l':
				logical = arg_strtou64(optarg);
				break;
			case 'c':
				copy = arg_strtou64(optarg);
				break;
			case 'b':
				bytes = arg_strtou64(optarg);
				break;
			case 'o':
				free(output_file);
				output_file = strdup(optarg);
				if (!output_file) {
					error_mem(NULL);
					return 1;
				}
				break;
			default:
				usage(&map_logical_cmd, 1);
		}
	}
	set_argv0(argv);
	cpu_detect_flags();
	hash_init_accel();
	if (check_argc_min(argc - optind, 1))
		return 1;
	if (logical == 0)
		usage(&map_logical_cmd, 1);

	dev = argv[optind];

	cache_tree_init(&root_cache);

	root = open_ctree(dev, 0, 0);
	if (!root) {
		error("open ctree failed");
		free(output_file);
		exit(1);
	}

	info_file = stdout;
	if (output_file) {
		if (strcmp(output_file, "-") == 0) {
			out_fd = 1;
			info_file = stderr;
		} else {
			out_fd = open(output_file, O_RDWR | O_CREAT, 0600);
			if (out_fd < 0) {
				ret = -errno;
				error("failed to open output file at %s",
				      output_file);
				goto close;
			}
			ret = ftruncate(out_fd, 0);
			if (ret) {
				ret = 1;
				close(out_fd);
				goto close;
			}
			info_file = stdout;
		}
	}

	if (bytes == 0)
		bytes = root->fs_info->sectorsize;

	cur_logical = logical;
	if (check_add_overflow(logical, bytes, &end)) {
		error("logical %llu and length %llu overflow",
		      logical, bytes);
		ret = -EINVAL;
		goto out_close_fd;
	}
	if (!IS_ALIGNED(logical, root->fs_info->sectorsize) ||
	    !IS_ALIGNED(bytes, root->fs_info->sectorsize)) {
		error("logical %llu and length %llu are not aligned to %u",
		      logical, bytes, root->fs_info->sectorsize);
		ret = -EINVAL;
		goto out_close_fd;
	}
	while (cur_logical < end) {
		struct btrfs_mapping_tree *map_tree = &root->fs_info->mapping_tree;
		struct cache_extent *ce;
		u64 cur_len;

		ce = search_cache_extent(&map_tree->cache_tree, cur_logical);
		if (!ce || cur_logical < ce->start) {
			error("no chunk found for logical %llu", cur_logical);
			ret = -EINVAL;
			break;
		}
		cur_len = min(ce->start + ce->size, end) - cur_logical;

		ret = print_mapping_info(root->fs_info, cur_logical, cur_len);
		if (ret < 0)
			break;
		if (output_file && out_fd != -1) {
			ret = write_extent_content(root->fs_info, out_fd,
						   cur_logical, cur_len, copy);
			if (ret < 0)
				break;
		}

		cur_logical += cur_len;
	}

out_close_fd:
	if (output_file && out_fd != 1)
		close(out_fd);
close:
	free(output_file);
	close_ctree(root);
	if (ret < 0)
		ret = 1;
	btrfs_close_all_devices();
	return ret;
}
