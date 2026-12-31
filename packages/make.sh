#!/bin/sh
# Copyright (C) 2026 Himanshu Chauhan
# SPDX-License-Identifier: MIT OR Apache-2.0
#
# Makes the FreeBSD package. Build it first: cargo build --release
set -eu
cd "$(dirname "$0")/.."
built=${CARGO_TARGET_DIR:-target}/release/lofile
out=$PWD/target/packages

fail() {
	printf '%s\n' "$@" >&2
	exit 1
}

[ -x "$built" ] || fail "Build it first: cargo build --release"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
[ "$("$built" --version)" = "LoFile $version" ] ||
	fail "That is another version. Build it again: cargo build --release"

root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
p=$root/usr/local
l=$p/share/licenses/lofile
mkdir -p "$out" "$p/bin" "$l" "$p/share/applications" \
	"$p/share/icons/hicolor/scalable/apps"
install -m 755 "$built" "$p/bin/lofile"
strip "$p/bin/lofile"
install -m 644 LICENSE-MIT LICENSE-APACHE assets/LICENCES.txt "$l/"
install -m 644 etc/lofile.desktop "$p/share/applications/"
install -m 644 assets/lofile.svg "$p/share/icons/hicolor/scalable/apps/"

meta=$root/meta
mkdir "$meta"
{
	# 0.1.0-alpha.1 has to count as older than 0.1.0.
	v=$(echo "$version" | sed 's/-alpha\./.a/; s/-beta\./.b/')
	cat <<END
name: lofile
origin: net/lofile
version: "$v"
comment: "Sends files to nearby phones and computers"
desc: <<EOD
LoFile sends files to nearby phones and computers, and receives files from them.
It works with LocalSend: install that on the phone, start LoFile here, and both
find each other in the same network. No account and no cloud, and everything is
encrypted.

LoFile is an independent program, not made or endorsed by the LocalSend team.
EOD
maintainer: himanshu@thechauhan.dev
www: https://github.com/hschauhan/lofile
prefix: /usr/local
categories: [net]
licenselogic: or
licenses: [MIT, APACHE20]
deps: {
END
	# Most of these are loaded when the window opens. No tool finds them.
	for d in gtk3 glib libX11 libXcursor libXi libXrender libxkbcommon \
		libglvnd mesa-dri wayland dbus libnotify xdg-utils; do
		pkg query '  "%n": {origin: "%o", version: "%v"}' "$d" ||
			fail "Please install $d first."
	done
	cat <<'END'
}
scripts: {
  post-install: <<EOS
for c in "update-desktop-database -q /usr/local/share/applications" \
    "gtk-update-icon-cache -qtf /usr/local/share/icons/hicolor"; do
	command -v ${c%% *} >/dev/null 2>&1 && $c || true
done
EOS
  post-deinstall: <<EOS
for c in "update-desktop-database -q /usr/local/share/applications" \
    "gtk-update-icon-cache -qtf /usr/local/share/icons/hicolor"; do
	command -v ${c%% *} >/dev/null 2>&1 && $c || true
done
EOS
}
messages: [{
  type: install
  message: <<EOS
LoFile is in the menu, under Internet. Install LocalSend on your phone or the
other computer, and both find each other in the same network.

If you use a firewall, let in port 53317, both TCP and UDP.
EOS
}, {
  type: upgrade
  message: <<EOS
If LoFile is running, quit it from its tray icon and start it again. Until then
the old version goes on.
EOS
}]
END
} > "$meta/+MANIFEST"
(cd "$root" && find usr -type f | sed 's,^,/,') > "$root/plist"
pkg create -q -m "$meta" -r "$root" -p "$root/plist" -o "$out"
ls -l "$out"
