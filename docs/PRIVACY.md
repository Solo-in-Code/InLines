<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# InLines privacy policy

*Applies to every InLines app: Windows, Mac, iPhone and iPad, Android and
Linux, from GitHub or from an app store.*

**InLines collects no data.** It has no servers, no accounts, no analytics,
no advertising and no crash reporting. Nobody, including the people who make
InLines, receives anything from it.

## What stays on your devices

* **Your KeePass databases** (`.kdbx` files) are copied only between your own
  devices that you have paired with a one-time code. They travel directly from
  device to device, encrypted (TLS 1.3 with a post-quantum key exchange), and
  stay encrypted by KeePass as they always are: InLines never sees your
  master password or what the databases contain.
* **InLines' own data**: the device's keys, the names and IDs of your paired
  devices, your vaults' folders and earlier versions of your databases. It is
  kept on the device, protected by the system (Keychain, Android Keystore,
  Secret Service or Windows DPAPI).

## What goes over the network

* Connections to **your paired devices**, at addresses you or they provide.
* On your local network, InLines can announce itself so your paired devices
  find it. The announcement carries a tag that changes over time and that only
  your paired devices recognise; it does not contain the device's name or ID.
  You can turn this off (*Settings › Find paired devices on this network*).

Nothing is sent anywhere else.

## App stores

If you install InLines from an app store (Microsoft Store, App Store), the
store itself may collect data under its own policy, such as the download and
crash reports you allow in your system settings. InLines does not receive
that data.

## Questions

Ask on <https://github.com/Solo-in-Code/InLines/issues>. The source code, which
shows all of the above, is at <https://github.com/Solo-in-Code/InLines>.
