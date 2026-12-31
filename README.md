# LoFile

**Send files to nearby phones and computers, from FreeBSD.** Free software,
works with [LocalSend](https://localsend.org) on Android, iPhone, Windows, macOS
and Linux.

![LoFile with two devices nearby and three transfers](docs/pictures/window.png)

Install LocalSend on your phone or the other computer, start LoFile here, and
both find each other in the same network. No account and no cloud: the files go
straight from one device to the other, encrypted.

- **Drop files or folders** on the window, then press Send beside a device.
- **LoFile asks first** when somebody sends you something. Nothing is saved
  before you accept, and existing files are never replaced.
- **Favorites:** the star beside a device lets its files in without a question.
  It is known by its certificate, so no other device can take its place.
- **A PIN,** if you like: others must enter it first. Favorites need it too.
- **Works in the background:** with the window closed, LoFile stays in the tray
  and can still receive.
- **Also with IPv6 only,** and in networks without a router.

"Lo" is Hindi for "here, take it".

**This is an early version (0.1 alpha).** Hardly anybody has tried it yet, so
please [report](https://github.com/hschauhan/lofile/issues) what goes wrong.

The newest version is 0.1.0-alpha.1. `main` is the coming **0.1.0-alpha.2**,
which is not released yet. What's new and what's fixed in each version is in the
[changelog](CHANGELOG.md).

## Install it

Download the package from the
[release page](https://github.com/hschauhan/lofile/releases), then run this as
root in the folder where it is:

    pkg install ./lofile-0*.pkg

It installs everything LoFile needs. LoFile is then in the menu, under
**Internet**. The package is for FreeBSD 15 on 64-bit Intel and AMD computers.

If you use a firewall, let in port 53317, both TCP and UDP.

## Build it yourself

LoFile needs Rust 1.95 or later.

    pkg install git rust pkgconf gtk3 dbus libnotify xdg-utils
    git clone https://github.com/hschauhan/lofile.git
    cd lofile
    cargo build --release
    doas ./install.sh

`install.sh --undo` removes it again. If you have installed the package, remove
that first.

## They don't find each other?

- Both must be in the same network. A guest Wi-Fi often keeps devices apart.
- Both need IPv4, or both need IPv6. LoFile uses all that this computer has.
- Only one of LocalSend and LoFile can run on this computer at a time.
- LoFile sends only encrypted. If it says "Encryption is off there", switch
  encryption on in the settings of LocalSend on the other device.
- Press the round arrow beside "Nearby" to look again.
- A network with only IPv6 needs multicast. Some routers block that in Wi-Fi.

## What it does not do yet

- Sending text messages, and links for a browser.
- Several transfers from others at once: while LoFile receives files, or a
  question waits for your answer, everybody else is told that it is busy. That
  goes for favorites too.

## Pictures

| | |
|---|---|
| ![LoFile asks before it accepts files](docs/pictures/question.png) | ![The settings](docs/pictures/settings.png) |
| ![LoFile in dark colours](docs/pictures/dark.png) | |

## No warranty, and licences

LoFile is under the MIT license or the Apache License 2.0, as you like:
[LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE). There is no
warranty.

All libraries and fonts in LoFile, with their copyright notices and licences:
in the window under Settings, "About and licences", in a terminal with
`lofile --licenses`, and in [assets/LICENCES.txt](assets/LICENCES.txt).

Do you want to help? See [CONTRIBUTING.md](CONTRIBUTING.md).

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
