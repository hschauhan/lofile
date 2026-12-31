#!/bin/sh
# Copyright (C) 2026 Himanshu Chauhan
# SPDX-License-Identifier: MIT OR Apache-2.0
#
# Run this as root in a test VM, never on a computer in use: it makes jails
# and network connections.
#
# pairs.sh PROBE-A PROBE-B LABEL: pairs of separate network systems, all at once.
# Only 53317 multicast can find the other side: IPv4 partners are in different
# /24 parts, which the engine's address scan does not reach.
A=$1 B=$2 L=$3; W=/root/net/$L; mkdir -p $W; n=0
kldload -nq if_epair
j() { jexec $L$1 sh -c "$2"; }
pair() { # name; config of a; config of b; late?
	t=$1
	for s in a b; do
		jail -c name=$L$t$s host.hostname=$t$s path=/ vnet persist allow.raw_sockets
		j $t$s 'ifconfig lo0 inet6 ::1/128 up; ifconfig lo0 inet 127.0.0.1/8; sysctl -q net.inet6.ip6.dad_count=1' >/dev/null
		mkdir -p $W/$t$s; head -c 5000000 /dev/urandom > $W/$t$s/from-$s.bin
	done
	e=$(ifconfig epair create); f=${e%a}b
	[ "$4" = late ] || plug $t $e $f "$2" "$3"
	for s in a b; do
		o=b p=$A; [ $s = a ] || { o=a; p=$B; }
		(jexec $L$t$s env HOME=$W/$t$s timeout 50 $p $s $W/$t$s $W/$t$s/from-$s.bin $o > $W/$t$s.log 2>&1) &
	done
	[ "$4" != late ] || { sleep 9; plug $t $e $f "$2" "$3"; echo "   plugged in at 9 s" >> $W/$t.note; }
}
plug() {
	ifconfig $2 vnet $L$1a; ifconfig $3 vnet $L$1b
	j $1a "ifconfig $2 inet6 -ifdisabled auto_linklocal up; $(echo "$4" | sed "s/IF/$2/g")"
	j $1b "ifconfig $3 inet6 -ifdisabled auto_linklocal up; $(echo "$5" | sed "s/IF/$3/g")"
}
v4off='ifconfig IF inet6 ifdisabled'
pair v4    "$v4off; ifconfig IF inet 10.9.1.1/16" "$v4off; ifconfig IF inet 10.9.2.1/16" &
pair v6    "ifconfig IF inet6 fd00:1::a/64" "ifconfig IF inet6 fd00:1::b/64" &
pair link  true true &
pair both  "ifconfig IF inet 10.8.1.1/16; ifconfig IF inet6 fd00:2::a/64" "ifconfig IF inet 10.8.2.1/16; ifconfig IF inet6 fd00:2::b/64" &
pair late6 "ifconfig IF inet6 fd00:3::a/64" "ifconfig IF inet6 fd00:3::b/64" late &
pair late4 "$v4off; ifconfig IF inet 10.7.1.1/16" "$v4off; ifconfig IF inet 10.7.2.1/16" late &
# Time for the late networks and for all transfers.
sleep 25; wait
for t in v4 v6 link both late4 late6; do
	for d in "a b" "b a"; do set -- $d
		if cmp -s $W/$t$1/from-$1.bin $W/$t$2/in/from-$1.bin; then r=ARRIVED; else r="NOT ARRIVED"; fi
		echo "$L $t $1->$2: $r"
	done
	for s in a b; do jail -r $L$t$s; done
done
