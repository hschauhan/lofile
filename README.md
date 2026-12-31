# LoFile

Send files to nearby phones and computers from FreeBSD. Works with
[LocalSend](https://localsend.org).

Install LocalSend on your phone or the other computer, start `lofile` here, and
both find each other in the same network. No account, no cloud: the files go
straight from one device to the other, encrypted.

- Drop files or folders on the window, then press Send beside a device.
- When somebody sends you something, LoFile asks first. Nothing is saved before
  you accept, and existing files are never replaced.
- The star beside a device makes it a favorite: its files are saved without
  asking. It is known by its certificate, so no other device can take its
  place.
- In Settings you can make others enter a PIN. Favorites need it too.
- Closing the window leaves LoFile in the tray, so that it can still receive.

"Lo" is Hindi for "here, take it".

## Install

    pkg install rust gtk3 dbus libnotify
    cargo build --release
    doas ./install.sh

If you use a firewall, let in port 53317, both TCP and UDP.

## What it does not do yet

Sending text messages, and links for a browser.

This is an early version.

## Licences

All libraries and fonts in LoFile, with their copyright notices and licences:
in the window under Settings, "About and licences", in a terminal with
`lofile --licenses`, and in [assets/LICENCES.txt](assets/LICENCES.txt).

LoFile itself:
MIT OR Apache-2.0

> [!NOTE]
> **LoFile uses the LocalSend protocol.** Finding devices, encryption and
> transfers are done by LocalSend's own engine (`packages/core`, Apache-2.0),
> which is used unchanged.
>
> Many thanks to the LocalSend team and everybody who contributes to it.
> Without their work, LoFile would not exist.
>
> Website: [localsend.org](https://localsend.org)<br>
> GitHub: [localsend/localsend](https://github.com/localsend/localsend)
>
> LoFile is an independent program, not made or endorsed by the LocalSend team.
