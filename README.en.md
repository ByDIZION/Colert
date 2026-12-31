<p align="center">
  <img src="src/assets/colert.png" width="112" alt="Colert">
</p>

<h1 align="center">Colert</h1>

<p align="center">
  <b>Plugins and utilities for Windows in one app</b><br>
  Free and open source
</p>

<p align="center"><a href="README.md">Русский</a> · <b>English</b></p>

<p align="center">
  <a href="https://github.com/ByDIZION/Colert/releases/latest"><img src="https://img.shields.io/badge/Download-Colert-F4A63C?style=for-the-badge&logo=github&logoColor=white" alt="Download"></a>
  <a href="https://discord.gg/6fXSvrYB5m"><img src="https://img.shields.io/badge/Discord-join-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord"></a>
</p>

<p align="center">
  <img src="https://img.shields.io/github/v/release/ByDIZION/Colert?label=version&color=2A3037" alt="Version">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-2A3037" alt="Windows 10, 11">
  <img src="https://img.shields.io/badge/license-GPL--3.0-2A3037" alt="GPL-3.0">
</p>

![The main window of Colert](docs/images/en-main.png)

## What it is

Colert brings together what Windows is missing. **Plugins** change the system itself: the look of the taskbar, the Start menu,
File Explorer. **Utilities** are separate tools: your phone on the PC screen, a Recycle Bin by the clock, keyboard layout fixing.

Pick something from the list, press “Install” and set it up right there. Not for you? Press “Remove” and Windows is back to the
way it was.

## Features

- **A catalog** with screenshots, descriptions and a list of changes.
- **Settings right in the window**, no extra windows.
- **Desktop shortcuts** for utilities.
- **One-click updates** for the app, plugins and utilities.
- **Complete uninstall** that leaves no traces.
- **English and Russian**, light and dark themes.
- **Workshop**: write your own plugin or utility in C++.

## Screenshots

| Utilities | Plugin settings |
|---|---|
| ![A utility page](docs/images/en-page.png) | ![Taskbar settings](docs/images/en-tune.png) |

The taskbar in the Glow style:

![The taskbar in the Glow style](docs/images/taskbar.png)

## In the catalog

| [Plugins](https://github.com/ByDIZION/colert-plugins) | |
|---|---|
| Windows 11 Taskbar Styles | A glass, coloured or floating island taskbar |
| Windows 11 Start Menu Styles | Styles for the Start menu and search |
| Windows 11 Notification Center Styles | Styles for notifications, calendar and quick settings |
| Windows 11 File Explorer Styles | Styles for folder windows and Notepad |
| Battery Live | Battery level of wireless devices on the taskbar |
| Mouse Selection Colours | Your own selection colour instead of blue |

| [Utilities](https://github.com/ByDIZION/colert-utilities) | |
|---|---|
| Phone Screen on PC (Android) | Your phone screen on the PC, controlled with mouse and keyboard |
| Auto Layout | Fixes words typed in the wrong keyboard layout (Russian and English) |
| Mini Recycle Bin | A Recycle Bin by the clock: double-click to empty |
| Cat Cursor | A kitten instead of the mouse pointer |
| Filee | Converts files by dragging them |

## Install

1. Open the [latest release](https://github.com/ByDIZION/Colert/releases/latest) and download `Colert-Setup.exe`.
2. Run it and press “Install”. No administrator rights needed.

The installer comes with version 0.5.0 and later. Prefer not to install? `Colert-windows.zip` holds a single `colert.exe`.

You need 64-bit Windows 10 or 11. Style plugins work on Windows 11.

<details>
<summary>Windows warns about an unknown publisher</summary>

<br>

The app has no paid digital signature yet. Press “More info”, then “Run anyway”. The code is open and GitHub builds the files:
see the [Actions](https://github.com/ByDIZION/Colert/actions) tab.

</details>

<details>
<summary>How to uninstall</summary>

<br>

In Colert settings or in the Windows list of apps. Colert asks whether to install the app again with your plugins or to erase
everything.

</details>

## Questions and ideas

Join us on [Discord](https://discord.gg/6fXSvrYB5m) or open an [issue](https://github.com/ByDIZION/Colert/issues).

## For developers

[Architecture](ARCHITECTURE.md), [writing a plugin](docs/CREATE.md) and [building from source](docs/BUILD.md) are in Russian for now.

Licensed under [GPL-3.0-or-later](LICENSE).
