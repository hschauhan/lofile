# LoFile

Send files to nearby phones and computers from FreeBSD. Works with
[LocalSend](https://localsend.org).

Install LocalSend on your phone or the other computer, start `lofile` here, and
both find each other in the same network. No account, no cloud: the files go
straight from one device to the other, encrypted.

- Drop files or folders on the window, then press Send beside a device.
- When somebody sends you something, LoFile asks first. Nothing is saved before
  you accept, and existing files are never replaced.
- Closing the window leaves LoFile in the tray, so that it can still receive.

"Lo" is Hindi for "here, take it".

## Install

    pkg install rust gtk3 dbus
    cargo build --release
    doas ./install.sh

If you use a firewall, let in port 53317, both TCP and UDP.

## What it does not do yet

Sending to a device that asks for a PIN, sending text messages, links for a
browser, and accepting without a question.

## LocalSend

LoFile is an independent program, not made or endorsed by the LocalSend team.
Finding devices, encryption and transfers are done by LocalSend's own engine
(`packages/core`, Apache-2.0), which is used unchanged. How LoFile drives it
follows LocalSend's command line program.

This is an early version.

MIT OR Apache-2.0
