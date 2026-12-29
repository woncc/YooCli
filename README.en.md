<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/YooCli-dark.svg">
    <img src="./assets/YooCli.svg" width="248" alt="YooCli">
  </picture>
</p>

<p align="center">
  <strong>YooCli · SSH, server metrics, and SFTP across multiple hosts in one window</strong>
</p>

<p align="center">
  <a href="./README.md">简体中文</a> · English ·
  <a href="https://github.com/woncc/YooCli/releases/latest">Download for Windows</a> ·
  <a href="https://github.com/woncc/YooCli/issues">Report an issue</a>
</p>

Which of four API servers is slow? Keep Quick connect open in one **YooCli** window and split a second window side by side. At the same timestamp, the search endpoint took 37 ms on API 02 and 960 ms on API 03.

[Windows x64 v0.8.30](https://github.com/woncc/YooCli/releases/tag/v0.8.30) · [macOS ARM64 v0.8.28](https://github.com/woncc/YooCli/releases/tag/v0.8.28) · [Changelog](./CHANGELOG.md)

![Two YooCli windows with Quick connect behind a split view comparing API 03 and API 02 request times](./docs/screenshots/windows-en.png)

## Recent improvements

| Task | How it works |
| --- | --- |
| Watch background tabs | Titles flash blue during output and turn red on an unexpected disconnect. Activate the tab to clear the alert. Blue highlights can be disabled in Settings. |
| Manage SFTP files | Press F5 to refresh, Ctrl-click to toggle items or Shift-click to select a range. Directory tracking now recognizes screen and tmux pass-through notifications. |
| Preview settings beside your terminal | Move the Settings window to the side while changing fonts, themes or panels. Click Settings again to bring it forward, or press Esc to close it. |
| Track resource usage | Each chart column represents a second. Widen the sidebar to see up to ten minutes. Click **Memory** or **CPU** to rank the top four processes. Click **Command** or any process row to open the full list. Each interface keeps recording while you view another. Hover over a mount to see its full path or drag to reorder it. |
| Edit a remote file | In the SFTP editor, press **Ctrl+F** to find, **Enter** to cycle through matches and **Tab** to reverse direction. Press **Ctrl+H**, then **Tab** through the replacement field to **Replace all**. Press **Enter** to apply. Leave the replacement blank to delete matches. **Ctrl+Z** undoes the change. On Mac you can also use **⌘**. |
| Make room for the terminal | Configure normal and Zen status bars separately or hide connection details below tabs. The sync indicator stays visible during broadcasts. |
| Browse remote folders | Page through files with PgUp / PgDn and go up with Backspace. Choose whether SFTP starts expanded for new SSH connections. Right-click an SSH tab to copy its host address. |
| Open several hosts together | Click **+**. In Quick connect or Recent connections, click to select or double-click to open. Check several rows and choose **Open selected** to keep the current pane layout. |
| Switch between panes | Click **⌄** on any tab bar to jump to any tab in the window. Drag a tab out to inherit the full source window’s size and focus mode. |
| Compare results across servers | Sync input across **visible panes** or **all tabs in the window**. Exclude individual sessions as needed. SSH disconnects show your local time. In **Settings → Sync input**, optionally enable Enter to reconnect disconnected SSH tabs from an offline tab, or Ctrl+D to clean up. Ctrl+D goes to the live terminal or all live targets during sync. Cleanup only affects disconnected SSH tabs and empty windows. |
| Paste or complete across sessions | Paste text or accept a suggestion in a terminal to send it to live targets in scope. A change of targets cancels a pending multiline paste. Images and files are mirrored to other available SFTP sessions only with **Sync file uploads** enabled. |
| Free a serial port temporarily | Right-click the serial tab and choose **Disconnect**. After flashing the device, choose **Reconnect** to resume in the same tab with the screen and log intact. |
| Copy a whole line | Triple-click a local or SSH terminal line to copy it and keep it highlighted. Soft wraps stay together. Hold Shift if a remote program captures mouse input. |
| Read older output | Enable **Local scrollback in alternate screen** to use the wheel or scrollbar in `screen` and `tmux`. The live cursor hides during scrollback. Hide the scrollbar or choose 1×, 2×, or 3× width. |
| Size a terminal precisely | Drag the window edge or a pane divider to see columns × rows, such as `120×40`, in the center of the terminal. Pause briefly to dismiss the preview and update the status bar. |

> **Check the recipients before typing.** Sessions that come online within the selected scope join automatically. Manual exclusions persist during sync. The **All tabs** scope includes background tabs. **Settings → Sync input** lets you hide the pane banners while keeping toolbar and status bar indicators visible.

## Download and install

Choose an asset from the [Windows release](https://github.com/woncc/YooCli/releases/tag/v0.8.30) or [macOS release](https://github.com/woncc/YooCli/releases/tag/v0.8.28).

| Platform | Installer | ZIP archive |
| --- | --- | --- |
| Windows x64 | Run `windows-x86_64.msi`. | Extract the entire `windows-x86_64.zip` archive and open `yoocli.exe`. |
| Mac with Apple silicon | Open `macos-aarch64.dmg` and drag YooCli into Applications. | Extract `macos-aarch64.zip` and move `YooCli.app` into Applications. |

### First launch and ad hoc signing on macOS

Release builds already have an **ad hoc signature**. You normally do not need to sign the app yourself. Apple has not notarized the app, and ad hoc signing does not establish the developer’s identity.

1. Double-click **YooCli** in Applications. If it opens, you’re done.
2. If macOS cannot verify the developer, confirm that you downloaded the app from the YooCli release page above and that you trust this build.
3. Within an hour of the first attempt, go to **System Settings → Privacy & Security**, find the alert for YooCli, click **Open Anyway**, and follow the prompts. See [Apple’s guide](https://support.apple.com/en-us/guide/mac-help/mh40616/mac).

If macOS reports damage or malware, stop and check the download source and file integrity. Do not re-sign the app to dismiss such a warning.

<details>
<summary>Advanced · Inspect a signature or sign your own local build</summary>

In Terminal, check the signature type and integrity of an installed release. Look for `Signature=adhoc` and a successful verification message such as `valid on disk`.

```bash
codesign -dv --verbose=4 "/Applications/YooCli.app"
codesign --verify --deep --strict --verbose=2 "/Applications/YooCli.app"
```

For a build you assembled yourself, quit YooCli and change to the writable directory containing `YooCli.app`. These commands replace the signature on that copy and verify the result. Keep the original release archive intact.

```bash
codesign --force --deep --sign - "./YooCli.app"
codesign --verify --deep --strict --verbose=2 "./YooCli.app"
```

</details>

## Two ways to open a saved connection

Create a session in **Quick connect** with a host, port, username, and password or private key. Drag sessions into groups for production, staging, and development, then arrange them in your preferred order.

- **Sidebar** clicks return to an existing session by default. Double-click the same host on a **new tab** to open a second terminal.
- **Home** supports searching by name or host. Ctrl-click (⌘-click on Mac) to toggle rows or Shift-click to select a range. **Cancel** clears the selection. In Quick connect, **Delete** lists saved connections for confirmation before removing their configurations.
- **Recent connections** lists each visit separately. Show the latest 50, 100, 200, or 500 visits. **Remove** affects selected visits only. Confirming **Clear history** removes all visits, including hidden ones. Both actions keep saved connections intact.
- Under **Settings → Sidebars → New tab**, choose Quick connect or Recent connections for startup, new windows, and new tabs. Both lists support relaxed, normal, and compact spacing.

![Quick connect with four API hosts checked and Open selected in the upper right](./docs/screenshots/sessions-en.png)

## Compare four hosts in focus mode

Open four sessions, press `Ctrl+Alt+Z` (`⌥⌘Z` on Mac) to hide the sidebars, then click **2×2** at the bottom left. Compare the same row across panes. Several requests take longer on API 03 in the lower right.

![Four terminals in focus mode with slow requests highlighted in yellow in the sample log for API 03](./docs/screenshots/focus-en.png)

### Type once in four panes

Select **Visible** at the bottom right and click **Sync**. Check that each intended pane has a red banner, then type `uptime`. To investigate API 03 separately, click **Stop** before switching to its terminal.

![All four visible panes show uptime with Exclude and Stop controls in each red sync banner](./docs/screenshots/terminal-en.png)

*Captured on macOS with YooCli v0.8.14. Hosts, accounts, addresses, and logs are sample data.*

## Keyboard shortcuts

| Action | Windows | macOS |
| --- | --- | --- |
| New tab | `Ctrl+Shift+T` | `⌘⇧T` |
| Next / previous tab across panes and windows | `Ctrl+Tab` / `Ctrl+Shift+Tab` | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Toggle focus mode | `Ctrl+Alt+Z` | `⌥⌘Z` |

Customize these bindings in **Settings → Shortcuts**. With command suggestions open, **↑ / ↓** still browse shell history. Use **Shift+↑ / ↓** to select a suggestion, **Tab** to accept, and **Esc** to dismiss.

## Files and monitoring

Connected SSH sessions keep collecting metrics in the background. Switch back to review the last ten minutes of network traffic. Enable directory following to keep SFTP in sync with `cd` in supported shells. Use the eye icon in the toolbar to hide SSH identity details when sharing your screen.

## Adjust fonts and spacing

Open **Settings → Appearance → Font** to configure the interface separately from the terminal. Keep the system font for menus and buttons while using a monospace font for addresses, permissions, and numbers.

Choose a main terminal font and a separate Asian font. Chinese, Japanese, and Korean characters can inherit the main font’s size and weight or use their own. Preview line spacing, character spacing, and padding. Each edge supports automatic padding or an explicit value, including zero. The right edge reserves space for a visible scrollbar.

---

YooCli is built with Rust and Slint and is available under MIT or Apache-2.0. See [third-party notices](./THIRD_PARTY_NOTICES.md).
