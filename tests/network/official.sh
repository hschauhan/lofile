#!/bin/sh
# Copyright (C) 2026 Himanshu Chauhan
# SPDX-License-Identifier: MIT OR Apache-2.0
#
# Run this as root in a test VM, never on a computer in use: it makes jails
# and network connections.
#
# LoFile and the official program on an IPv6-only and an IPv4-only network.
# official.sh PROBE LOCALSEND-CLI
P=$1 C=$2
kldload -nq if_epair
mk() { # name confA confB
 for s in a b; do jail -c name=$1$s host.hostname=$1$s path=/ vnet persist; jexec $1$s ifconfig lo0 inet6 ::1/128 up; mkdir -p /root/c/$1$s/dl; head -c 3000000 /dev/urandom > /root/c/$1$s/f$s.bin; done
 e=$(ifconfig epair create); f=${e%a}b; ifconfig $e vnet $1a; ifconfig $f vnet $1b
 jexec $1a sh -c "ifconfig $e up; $(echo "$2" | sed "s/IF/$e/g")"; jexec $1b sh -c "ifconfig $f up; $(echo "$3" | sed "s/IF/$f/g")"; sleep 2; }
one() { n=$1; d=/root/c/$n
 # LoFile (a) sends to the official program (b), which presses y.
 jexec ${n}a timeout 40 $P LoFile $d"a" $d"a/fa.bin" Official > ${d}a.log 2>&1 &
 (sleep 1; for i in $(seq 14); do sleep 1; printf y; done; sleep 1) | jexec ${n}b env HOME=${d}b timeout 18 script -q /dev/null $C --alias Official --destination ${d}b/dl > ${d}b.log 2>&1
 sleep 1
 # The official program sends to LoFile.
 jexec ${n}b env HOME=${d}b timeout 15 $C --alias Official send --to LoFile ${d}b/fb.bin < /dev/null > ${d}s.log 2>&1
 sleep 1; cmp -s ${d}a/fa.bin ${d}b/dl/fa.bin && echo "$n LoFile->official: ARRIVED" || echo "$n LoFile->official: NOT ARRIVED"
 cmp -s ${d}b/fb.bin ${d}a/in/fb.bin && echo "$n official->LoFile: ARRIVED" || echo "$n official->LoFile: NOT ARRIVED"; }
ds='inet6 -ifdisabled auto_linklocal'
mk six "ifconfig IF $ds; ifconfig IF inet6 fd00:9::a/64" "ifconfig IF $ds; ifconfig IF inet6 fd00:9::b/64"
mk four "ifconfig IF inet6 ifdisabled; ifconfig IF inet 10.9.1.1/16" "ifconfig IF inet6 ifdisabled; ifconfig IF inet 10.9.2.1/16"
one six & one four & wait
for n in six four; do echo "-- $n"; cat /root/c/${n}a.log; tail -5 /root/c/${n}s.log; tail -c 500 /root/c/${n}b.log; done
