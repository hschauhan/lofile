#!/bin/sh
# Copyright (C) 2026 Himanshu Chauhan
# SPDX-License-Identifier: MIT OR Apache-2.0
#
# Installs LoFile, or removes it again:
#   install.sh | install.sh --undo
set -eu
[ "$(id -u)" = 0 ] || { echo "Please run this as root."; exit 1; }
cd "$(dirname "$0")"
P=/usr/local
icons=$P/share/icons/hicolor

# Desktops look icons up in this list, and would not find a new one without it.
list_icons() {
	[ ! -x $P/bin/gtk-update-icon-cache ] ||
		$P/bin/gtk-update-icon-cache -q -t -f $icons || true
}

if [ "${1:-}" = --undo ]; then
	rm -f $P/bin/lofile $P/share/applications/lofile.desktop \
		$icons/scalable/apps/lofile.svg $P/share/doc/lofile/LICENCES.txt
	[ ! -d $P/share/doc/lofile ] || rmdir $P/share/doc/lofile || true
	list_icons
	echo "Removed. The settings stay in ~/.config/lofile."
	exit
fi

[ -x target/release/lofile ] || {
	echo "Build it first: cargo build --release"
	exit 1
}
mkdir -p $P/share/doc/lofile $P/share/applications $icons/scalable/apps
install -m 755 target/release/lofile $P/bin/lofile
install -m 644 etc/lofile.desktop $P/share/applications/lofile.desktop
install -m 644 assets/lofile.svg $icons/scalable/apps/lofile.svg
install -m 644 assets/LICENCES.txt $P/share/doc/lofile/LICENCES.txt
list_icons
echo "Installed. LoFile is in the menu."
echo "To remove it: $0 --undo"
