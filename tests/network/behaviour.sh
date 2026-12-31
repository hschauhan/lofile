#!/bin/sh
# Copyright (C) 2026 Himanshu Chauhan
# SPDX-License-Identifier: MIT OR Apache-2.0
#
# Run this as root in a test VM, never on a computer in use: it makes jails
# and network connections.
#
# behaviour.sh PROBE LOCALSEND-CLI
# Favorites, PINs, devices that leave and return, a change of the network, and
# partners that do not have the same kinds of addresses. All at once, each in
# a network of its own. Takes about a minute.
P=$1 C=$2 W=/root/behaviour
kldload -nq if_epair if_bridge
rm -rf $W; mkdir -p $W
six='inet6 -ifdisabled auto_linklocal'

# network NAME: all systems made after this are in it.
network() { N=$1; B=$(ifconfig bridge create); ifconfig $B up; }

# system NAME SETTINGS: IF stands for its connection.
system() {
	j=$N$1; d=$W/$j; mkdir -p $d/dl
	jail -c name=$j host.hostname=$j path=/ vnet persist
	jexec $j sh -c 'ifconfig lo0 inet6 ::1/128 up; ifconfig lo0 inet 127.0.0.1/8'
	e=$(ifconfig epair create); f=${e%a}b
	ifconfig $B addm $e; ifconfig $e up; ifconfig $f vnet $j
	echo $f > $d/if
	jexec $j sh -c "$(echo "$2; ifconfig IF up" | sed "s/IF/$f/g")"
	head -c 2000000 /dev/urandom > $d/$1.bin
}
v4() { echo "ifconfig IF inet6 ifdisabled; ifconfig IF inet $1/16"; }
v6() { echo "ifconfig IF $six; ifconfig IF inet6 $1/64"; }
v46() { echo "ifconfig IF $six; ifconfig IF inet $1/16; ifconfig IF inet6 $2/64"; }

# start SYSTEM NAME [VARIABLES] [-- TO]: LoFile there, in the background.
start() {
	s=$1 name=$2; shift 2; vars= to=
	while [ $# -gt 0 ]; do
		case $1 in --) to=$2; shift ;; *) vars="$vars $1" ;; esac
		shift
	done
	d=$W/$N$s
	date +"%s  started $vars" >> $d.log
	jexec $N$s env $vars $P $name $d ${to:+$d/$s.bin $to} >> $d.log 2>&1 &
}
stop() { pkill -9 -j $N$1 -f . ; }
official() { # SYSTEM SECONDS KEY: the official program, and the key it gets
	d=$W/$N$1
	(for i in $(seq $2); do sleep 1; printf "$3"; done) |
		jexec $N$1 env HOME=$d timeout $2 script -q /dev/null $C \
		    --alias Official --destination $d/dl >> $d.log 2>&1 &
}

# want yes|no WHAT FROM TO [FOLDER]: whether the file of FROM is at TO.
want() {
	r=no
	! cmp -s $W/$N$3/$3.bin $W/$N$4/${5:-in}/$3.bin || r=yes
	[ $r = $1 ] && k=OK || k=WRONG
	echo "$k  $N: $2 (arrived: $r)"
}
says() { # WHAT SYSTEM PATTERN
	grep -qE "$3" $W/$N$2.log && k=OK || k=WRONG
	echo "$k  $N: $1"
}

mixed() {
	network m; system a "$(v46 10.1.1.1 fd00:1::a)"
	system b "$(v4 10.1.2.1)"; system c "$(v6 fd00:1::c)"
	start a a; start b b -- a; start c c -- a; sleep 14
	want yes "IPv4 only to both kinds" b a; want yes "IPv6 only to both kinds" c a
	stop a; stop b; stop c
	start b b; start c c; start a a -- b; sleep 12
	want yes "both kinds to IPv4 only" a b; stop a
	start a a -- c; sleep 12
	want yes "both kinds to IPv6 only" a c; stop a; stop b; stop c
	start b b -- c; start c c -- b; sleep 10
	want no "IPv4 only to IPv6 only cannot work" b c
}
favorite() {
	network f; for i in 1 2 3 4; do system $(echo $i | tr 1234 abcd) "$(v4 10.2.$i.1)"; done
	start a a ACCEPT=no FAVORITE=b; start b b; sleep 9
	says "b was made a favorite" a 'b is a favorite now'; stop a; stop b
	# Started again: it still knows b. d says that it is b, too.
	start a a ACCEPT=no; start b b -- a; sleep 5; start c c -- a; sleep 6
	want yes "a favorite is not asked about, also after a restart" b a
	says "it is marked as saved without a question" a 'b b.bin: Done, unasked'
	want no "another device is asked about, nothing is saved before" c a
	says "the question for it is there" a 'asks .*"c", "c.bin"'
	# One at a time: d comes when c has gone, without an answer.
	stop c; sleep 4; start d b -- a; sleep 9
	want no "a device that only has the name of the favorite" d a
	says "it is asked about like a stranger" a 'asks .*"b", "d.bin"'
}
pin() {
	network p; for i in 1 2 3 4 5; do system $(echo $i | tr 12345 abcde) "$(v4 10.3.$i.1)"; done
	start a a ACCEPT=no FAVORITE=e; start e e; sleep 9; stop a; stop e
	start a a PIN=4821
	start b b ENTER=1111,4821 -- a; start c c ENTER=1111 -- a
	start d d ENTER=1,2,3,4821 -- a; start e e -- a; sleep 16
	want yes "the right PIN after a wrong one" b a
	want no "only a wrong PIN" c a
	want no "the right PIN after three wrong ones is too late" d a
	want no "a favorite without the PIN" e a
	stop a; stop e; start a a PIN=4821 ACCEPT=no
	start e e ENTER=4821 -- a; sleep 12
	want yes "a favorite with the PIN, without a question" e a
}
returns() {
	network r; system a "$(v4 10.4.1.1)"; system b "$(v4 10.4.2.1)"
	go=$W/ra/go
	start a a GO=$go AGAIN=yes -- b; start b b; sleep 8; stop b
	touch $go; sleep 5
	says "sending to a closed device fails" a 'b.bin|a.bin: Stopped'
	want no "nothing arrived there" a b; start b b; sleep 12
	want yes "sending again after it returned" a b
	stop b; sleep 14
	tail -1 $W/ra.log | grep -q 'there \[\]' && k=OK || k=WRONG
	echo "$k  r: a closed device leaves the list"
	start b b; sleep 9
	tail -1 $W/ra.log | grep -q 'there \["b"\]' && k=OK || k=WRONG
	echo "$k  r: and is back when it was opened again"
}
moves() { # NAME OLD-A OLD-B NEW-A NEW-B FAMILY
	network $1; fam=$6; oa=$2 ob=$3 na=$4 nb=$5
	if [ $fam = inet ]; then system a "$(v4 $oa)"; system b "$(v4 $ob)"; l=16
	else system a "$(v6 $oa)"; system b "$(v6 $ob)"; l=64; fi
	start a a GO=$W/${N}a/go AGAIN=yes -- b; start b b; sleep 9
	for x in "a $oa $na" "b $ob $nb"; do
		set -- $x; i=$(cat $W/$N$1/if)
		jexec $N$1 ifconfig $i $fam $2 delete; jexec $N$1 ifconfig $i $fam $3/$l
	done
	sleep 10; touch $W/${N}a/go; sleep 14
	want yes "both moved to another network ($fam)" a b
}
phone() {
	network o; system a "$(v46 10.7.1.1 fd00:7::a)"; system b "$(v46 10.7.2.1 fd00:7::b)"
	start a a ACCEPT=no FAVORITE=Official; official b 9 ''; sleep 11
	says "the official program can be a favorite" a 'Official is a favorite'
	stop a; start a a ACCEPT=no; sleep 2
	send() { jexec ob env HOME=$W/ob timeout 9 $C --alias Official send --to a $W/ob/b.bin </dev/null >> $W/ob.log 2>&1; }
	send; sleep 1; want yes "its files are saved without a question" b a
	rm -f $W/oa/in/*; stop a; start a a PIN=4821; sleep 2; send; sleep 1
	want no "it cannot send without the PIN" b a
	says "and it says why" b 'PIN required'
	stop a; start a a GO=$W/oa/go AGAIN=yes -- Official; official b 7 ''; sleep 9
	touch $W/oa/go; sleep 4
	says "sending to it while it is closed fails" a 'a.bin: Stopped'
	official b 14 y; sleep 13
	want yes "sending again after it was opened" a b dl
}
mixed > $W/1 2>&1 & favorite > $W/2 2>&1 & pin > $W/3 2>&1 &
returns > $W/4 2>&1 & phone > $W/5 2>&1 &
moves w 10.5.1.1 10.5.2.1 10.6.1.1 10.6.2.1 inet > $W/6 2>&1 &
moves x fd00:5::a fd00:5::b fd00:6::a fd00:6::b inet6 > $W/7 2>&1 &
sleep 80
cat $W/[1-7]
for j in $(jls name); do
	case $j in [mfprowx][a-e]) jail -r $j ;; esac
done
echo "$(cat $W/[1-7] | grep -c '^OK') OK, $(cat $W/[1-7] | grep -c '^WRONG') WRONG"
