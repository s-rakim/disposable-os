# Disposable OS

A USB stick that turns any PC into a clean test machine. Start from it, pick **Orchard** or **Ubuntu**, test whatever you like, and shut down. Everything you did is gone, and Windows never knew.

![Orchard running from the stick](docs/live.jpg)

- **Two systems, one stick.** Orchard is a Mac-style desktop. Ubuntu is Canonical's own. Both stand on the same Ubuntu 26.04 base, so the second one takes up next to no room.
- **It cleans up after itself.** Each session runs in memory and disappears at shutdown. The stick itself is locked while it runs, so it never fills up and nothing can hide there for next time.
- **Your PC is safe.** Its own drives are locked while either system runs. You can open files on them, but not change them, and that goes for administrators too.
- **It starts up to date.** Building the ISO pulls in every Ubuntu update released so far, and a firewall is always on.

## Put it on a USB stick

You need `orchard-live.iso` and a USB stick of 8 GB or more. To get the ISO, see [Build the ISO](#build-the-iso).

**This erases everything on the stick.**

1. Download [Rufus](https://rufus.ie) on Windows and open it. There's nothing to install.
2. Plug in the stick. Under **Device**, make sure it's the one selected.
3. Next to **Boot selection**, click **Select** and choose `orchard-live.iso`.
4. Click **Start**. When Rufus asks how to write the image, choose **Write in DD Image mode** and click **OK**.
5. Wait for the bar to say **Ready**, then close Rufus.

Windows may now say the stick needs formatting. Click **Cancel**. It can't read what's on there, and that's fine.

To use the stick for ordinary files again some day, open Rufus, set **Boot selection** to **Non bootable**, and click **Start**.

<details>
<summary>On a Mac or Linux</summary>

Use [balenaEtcher](https://etcher.balena.io): choose the ISO, choose the stick, and click **Flash**.

</details>

## Start your PC from it

1. Leave the stick in and restart.
2. As soon as the screen lights up, tap your PC's boot menu key:

   | PC | Key |
   | --- | --- |
   | Dell, Lenovo, Toshiba | F12 |
   | HP | F9, or Esc then F9 |
   | Asus | F8, or Esc on laptops |
   | Acer | F12 (may need turning on in the BIOS) |
   | MSI | F11 |
   | Gigabyte | F12 |

   Or from Windows: hold **Shift** while you click **Restart**, then choose **Use a device**.
3. Pick the USB stick.
4. Choose **Orchard** or **Ubuntu**. Orchard starts by itself after eight seconds. Apps open full size, and the dock hides until you move the mouse to the bottom of the screen.

To go back to Windows, shut down, take the stick out, and turn the PC on.

**If something's off**

- **Black screen.** Restart and choose **Safe Graphics** in the menu.
- **The stick isn't listed.** Try another USB port, then turn off **Fast Boot** in the BIOS.
- **Secure Boot** can stay on.
- **BitLocker.** Have your [recovery key](https://aka.ms/myrecoverykey) ready before the first time. Some PCs ask for it after starting from a stick.

## Test an app

Double-click it in Finder, or choose **Install or Run an App** from the tree menu.

| Kind | What happens |
| --- | --- |
| `.exe`, `.msi` | Runs through [Wine](https://www.winehq.org), 32-bit and 64-bit |
| `.AppImage`, `.sh`, `.run` | Runs as it is |
| `.jar` | Runs with Java, which it offers to install the first time |
| `.deb` | Installs for this session |

**The password is `sandbox`**, on both systems. You'll only be asked for it when something wants full control, like installing a `.deb`.

Wine isn't Windows. Most ordinary programs work. Drivers, Microsoft Store apps, games with anti-cheat, and apps built on Microsoft's WebView2 (Orchard for Windows is one) often don't, so check those on Windows.

**Keep what matters.** Before you shut down, upload files from Firefox or copy them to another USB drive. Wi-Fi passwords, sign-ins and settings are cleared too.

**Memory is your disk.** A session can use most of the PC's memory for apps and files. 8 GB is comfortable. 4 GB is the least worth trying.

## How far the protection goes

An app you open in Orchard by double-clicking gets a home folder of its own. It can use the screen, sound, internet, and folders like Downloads and Documents, but it can't see your settings, Firefox's sign-ins or other drives, start other programs behind your back, or become administrator.

There are limits to that, so for anything you truly don't trust, don't sign in to anything in the same session:

- Apps can see each other's windows and what you type, and can press keys for you. That's how this kind of desktop works.
- A `.deb` installs with full control, and from then on it runs like any other app.
- Ubuntu's side has Ubuntu's own protections and doesn't add the limits above. The drive lock, firewall and password work the same.
- The drive lock stops ordinary writes from any program. It isn't built to hold off malware made to attack the system from the inside. If a file might be that, unplug the PC's own drives first, or don't run it.
- Updates released after you built the ISO aren't in it. Build it again every month or two. The kernel stays at the version Canonical signed for this release.

## Getting around Orchard

| Keys | What they do |
| --- | --- |
| **Alt Space** | Spotlight |
| **Super Space** | Launchpad |
| **Super Tab** | Mission Control, with your three desktops along the top |
| **Ctrl Alt ←** and **→** | Slide to the next desktop. Add **Shift** to bring the window along |

The font, text size and animations are under **System Settings → Appearance**. Turn animations off if the PC feels slow.

## Build the ISO

It's about 5 GB, too big to keep in a repository, so you build it. You need Ubuntu 24.04 or newer, [Rust](https://rustup.rs) and about 25 GB of free disk. WSL on Windows works.

```bash
git clone https://github.com/s-rakim/disposable-os
```

```bash
cd disposable-os
```

```bash
sudo --preserve-env=PATH python3 live/build.py
```

It downloads Canonical's ISO, checks it, adds updates and Orchard, and writes `dist/orchard-live.iso`. To try the result in a virtual PC before using a stick:

```bash
python3 live/try.py orchard
```

The ISO contains Ubuntu, which belongs to Canonical. Keep it for yourself: their [terms](https://canonical.com/legal/intellectual-property-policy) don't allow sharing a changed version under the Ubuntu name without asking them.

## What's where

| Folder | What's in it |
| --- | --- |
| `live` | Everything that makes the stick: build script, boot menu, drive lock, and what Orchard adds to Ubuntu |
| `ui` | Orchard's interface: plain HTML, CSS and JavaScript |
| `src-tauri` | Orchard's other half. `win` talks to Windows, `linux` to the stick |
| `core` | Settings, search, sums, color and icon logic, the same everywhere |
| `tools` | The app icon, and tests that drive Orchard on Windows |

Orchard also runs as an ordinary app on Windows 10 and 11. That's described in [docs/windows.md](docs/windows.md).
