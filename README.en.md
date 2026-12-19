<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/YooCli-dark.svg">
    <img src="./assets/YooCli.svg" width="248" alt="YooCli">
  </picture>
</p>

<p align="center">
  <strong>An SSH terminal and SFTP client for Windows and macOS</strong>
</p>

<p align="center">
  <a href="./README.md">简体中文</a> · English ·
  <a href="https://github.com/woncc/YooCli/releases/latest">Download</a> ·
  <a href="https://github.com/woncc/YooCli/issues">Report an issue</a>
</p>

YooCli keeps your shell, server metrics, and remote files in one window. While investigating a slow service, you can follow its logs, check CPU and network activity in the sidebar, and download a configuration file from the SFTP panel below.

![YooCli in dark mode with server metrics beside an SSH terminal and an SFTP directory tree](./docs/screenshots/terminal-en.png)

## Download and install

Choose the file for your computer on the [latest release page](https://github.com/woncc/YooCli/releases/latest).

| Platform | Filename ending | Installation |
| --- | --- | --- |
| Windows x64 | `windows-x86_64.msi` | Run the installer. For a portable copy, extract the entire ZIP and open `yoocli.exe`. |
| Mac with Apple silicon | `macos-aarch64.dmg` | Open the disk image and drag YooCli into Applications. |
| Mac with an Intel processor | `macos-x86_64.dmg` | Open the disk image and drag YooCli into Applications. |

Both Mac builds also come as ZIP archives. The current macOS release uses an ad hoc signature and has not been notarized by Apple.

## Organize connections by environment

In **Quick connect**, choose **New session**, enter the host, port, and username, then select password or private key authentication. Search saved sessions by name or host and click one to connect.

Drag sessions between groups to keep development, staging, and production hosts separate. To connect to several machines, select them in **Manage SSH** or choose **Open group SSH** from a group menu.

![Quick connect in light mode with sessions grouped by environment and columns for host, port, and username](./docs/screenshots/sessions-en.png)

## Work across sessions

- **Compare logs.** Open terminals in tabs or split panes. Each connected SSH session keeps collecting metrics in the background, so you can review the last ten minutes of network traffic when you return.
- **Find remote files.** Enable directory following to keep SFTP in sync with `cd` in supported shells. You can also turn off SFTP while keeping SSH connected.
- **Keep your place.** Read previous output after a disconnect and retain scrollback when you reconnect. Use the eye icon in the toolbar to hide SSH identity details when sharing your screen.

## Adjust fonts and spacing

Open **Settings → Appearance → Font** to configure the interface separately from the terminal. Keep the system font for menus and buttons while using a monospace font for addresses, permissions, and numbers.

Choose a main terminal font and a separate Asian font. Chinese, Japanese, and Korean characters can inherit the main font’s size and weight or use their own. Preview line spacing, character spacing, and padding. Each edge supports automatic padding or an explicit value, including zero.

![Font settings with an interface preview, data column font, terminal font, line spacing, and Asian font selector](./docs/screenshots/fonts-en.png)

Screenshots show YooCli v0.8.9 on macOS. The hosts, command output, files, and metrics are sample data.

---

YooCli is built with Rust and Slint and is available under MIT or Apache-2.0. See [third-party notices](./THIRD_PARTY_NOTICES.md).
