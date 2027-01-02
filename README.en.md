<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/YooCli-dark.svg">
    <img src="./assets/YooCli.svg" width="248" alt="YooCli">
  </picture>
</p>

<p align="center">
  <strong>YooCli · Multi-host SSH, synchronized split panes, live server monitoring, SFTP & built-in editor</strong>
</p>

<p align="center">
  <a href="./README.md">简体中文</a> · English ·
  <a href="https://github.com/woncc/YooCli/releases/latest">Download latest</a> ·
  <a href="./CHANGELOG.md">Changelog</a> ·
  <a href="https://github.com/woncc/YooCli/issues">Report an issue</a>
</p>

---

**YooCli** is a lightweight, cross-platform terminal workspace built with Rust and Slint. It brings together **SSH, local shells, WSL, Serial, Telnet, and RDP**, **multi-window split panes with synchronized input**, **per-second server resource monitoring**, **dual-pane SFTP with a built-in text editor**, and **AI agent launchers plus local/remote MCP support** in one fast native app.

Which of four API servers is slow? Keep your host list, live logs, compact SFTP panel, and per-second server metrics visible in one **YooCli** window—or switch into 2×2 Focus mode to investigate side by side. Below, `/api/v1/search` on `API 03` spikes to `960 ms`, while the monitor sidebar tracks its CPU, load, top four processes, network traffic, and SSH latency in real time.

> **Latest releases**: [Windows x64 v0.8.34](https://github.com/woncc/YooCli/releases/tag/v0.8.34) · [macOS ARM64 v0.8.28](https://github.com/woncc/YooCli/releases/tag/v0.8.28) · [Full changelog](./CHANGELOG.md)

![YooCli v0.8.31 workspace showing Quick connect sidebar, live SSH terminal, compact SFTP panel, per-second server monitor sidebar, and the 8-tier responsive status bar](./docs/screenshots/windows-en.png)

## Contents

- [Download and install](#download-and-install)
- [Quick connect, recent connections, and session organization](#quick-connect-recent-connections-and-session-organization)
- [Multi-window, split panes, and the 8-tier status bar (including Zen mode)](#multi-window-split-panes-and-the-8-tier-status-bar-including-zen-mode)
- [Synchronized input across hosts (Broadcast)](#synchronized-input-across-hosts-broadcast)
- [Background tab alerts](#background-tab-alerts)
- [SFTP file management, directory tracking, and built-in text editor](#sftp-file-management-directory-tracking-and-built-in-text-editor)
- [Live server monitoring sidebar and detached monitor windows](#live-server-monitoring-sidebar-and-detached-monitor-windows)
- [Terminal rendering, scrollbars, and interaction details](#terminal-rendering-scrollbars-and-interaction-details)
- [Detached Settings window, backup & restore, updates, and AI / MCP](#detached-settings-window-backup--restore-updates-and-ai--mcp)
- [Keyboard shortcuts reference](#keyboard-shortcuts-reference)

---

## Download and install

Download the matching package from the **Assets** section on the [Windows release page (v0.8.34)](https://github.com/woncc/YooCli/releases/tag/v0.8.34) or the [macOS release page (v0.8.28)](https://github.com/woncc/YooCli/releases/tag/v0.8.28):

| Platform | Installer / Recommended | Portable archive / Package |
| --- | --- | --- |
| **Windows x64** | Run `windows-x86_64.msi` | Extract the full `windows-x86_64.zip` archive and launch `yoocli.exe` (portable mode stores `config/` and `log/` beside the executable) |
| **macOS (Apple silicon)** | Open `macos-aarch64.dmg` and drag `YooCli` into Applications | Extract `macos-aarch64.zip` and move `YooCli.app` into Applications |
| **Linux (desktop integration)** | Run [`./assets/install-linux.sh`](./assets/install-linux.sh) to install `/usr/local/bin/yoocli`, icon, and `.desktop` launcher (`StartupWMClass=yoocli` for Wayland) | Arch Linux users can package or install via [`packaging/aur/PKGBUILD`](./packaging/aur/PKGBUILD) (`yoocli-bin`; see [`packaging/aur/README.md`](./packaging/aur/README.md)) |

### In-app one-click updates (proxy & mirror support)

Manage updates directly under **Settings → General → Updates**:

1. **Update proxy**: Choose **Direct**, **System**, **HTTP**, or **SOCKS5**. For HTTP or SOCKS5, enter `host:port` (for example `127.0.0.1:7890`) and click **Apply proxy**. Update checks, mirror speed tests, and package downloads all share this proxy configuration.
2. **Download mirrors & fallback (Simplified Chinese UI in mainland China time zones)**: Automatically speed-tests built-in mirrors alongside GitHub, highlights the fastest source, lets you pin a mirror or add custom URL prefixes, and automatically falls back across remaining sources on failure.
3. **Verification & one-step restart**: Mirrors can announce and accelerate downloads, but package **SHA-256 checksums are always verified against GitHub**. Once verified, the detached Settings window displays **Install and restart** to replace the app, clean up temporary packages, and reopen YooCli.
4. **Arch Linux / AUR**: AUR-installed builds open a terminal tab running `paru`, `yay`, or `makepkg` to rebuild and update.

### First launch and ad hoc signing on macOS

Release builds include an **ad hoc signature**, so you normally do not need to sign the app yourself. Apple has not notarized the app, and ad hoc signing does not establish the developer’s identity.

1. Double-click **YooCli** in Applications. If it opens, you are done.
2. If macOS cannot verify the developer, confirm that you downloaded the app from the official GitHub Releases page above and trust this build.
3. Within an hour of your first launch attempt, go to **System Settings → Privacy & Security**, locate the YooCli notice, click **Open Anyway**, and confirm. See [Apple’s guide](https://support.apple.com/en-us/guide/mac-help/mh40616/mac).

> If macOS reports damage or malware, stop and verify the download source and file integrity. Never re-sign the app to dismiss such a warning.

<details>
<summary>Advanced · Inspect a signature or ad hoc sign your own local build</summary>

In Terminal, inspect the signature type and integrity of an installed release (look for `Signature=adhoc` and `valid on disk`):

```bash
codesign -dv --verbose=4 "/Applications/YooCli.app"
codesign --verify --deep --strict --verbose=2 "/Applications/YooCli.app"
```

For a locally built copy, quit YooCli and run from the writable directory containing `YooCli.app`:

```bash
codesign --force --deep --sign - "./YooCli.app"
codesign --verify --deep --strict --verbose=2 "./YooCli.app"
```

</details>

---

## Quick connect, recent connections, and session organization

YooCli pairs a **Quick connect sidebar** for instant switching with a **New tab home page** built for batch operations:

- **Quick connect sidebar**: Clicking an open session focuses its existing tab in the current window by default (preferring connected tabs). Right-click any session to open a second tab or a new window. Sidebar status dots match the session tabs (green = online, amber = connecting, red = disconnected).
- **New tab home page (Quick connect / Recent connections)**:
  - Click **+** on any tab bar or press `Ctrl+Shift+T` (`⌘⇧T` on macOS) to open a home tab and filter hosts by name or address.
  - **Single-click selects, double-click opens**. Check multiple rows—or use `Ctrl`-click (`⌘`-click on macOS) to toggle individual rows and `Shift`-click to select a range.
  - Click **Open selected** in the upper right to launch all checked hosts at once while **preserving your current pane layout and Zen mode**.
  - **Cancel** clears the selection; **Delete** in Quick connect lists every selected saved connection for review before removing any configuration (built-in local shells and AI agents are excluded from deletion).
- **Recent connections with per-visit history**:
  - Each connection launch is stored with its own timestamp—even multiple opens of the same host within the same second can be removed individually.
  - Under **Settings → Sidebars → New tab**, choose **Quick connect** or **Recent connections** for startup, new windows, and new tabs, pick **Normal / Relaxed / Compact** row density, and choose how many recent visits to display (**50 / 100 / 200 / 500**; lowering the limit still retains the latest 500 visits).
  - **Remove** deletes only the selected visits; confirming **Clear history** removes all visits including hidden ones. Neither action deletes saved connection profiles. Relative timestamps show elapsed hours across midnight and switch to days after 48 hours.
- **Groups, protocols, and advanced connections**:
  - **Groups & drag-reordering**: Create environment folders (such as Production, Staging, Dev Tools), drag sessions between groups or reorder them, and assign custom group/session label colors.
  - **Jump host chains & port forwarding**: Configure single or multi-hop **jump host chains** in explicit order, **SSH tunnels** (`-L` local, `-R` remote, `-D` local SOCKS5), **outbound proxies** (HTTP / SOCKS5), **X11 forwarding**, and shared **Saved logins** (**Settings → Sessions → Credentials**, updating one credential updates every session using it). Leaving the username blank on a new SSH session defaults to `root`.
  - **Local shells & WSL**: Detects local shells automatically and supports custom shells under **Settings → Local shells**; on Windows, manage multiple WSL distributions and starting directories under **Settings → WSL**.
  - **Temporary serial disconnect/reconnect**: Right-click a serial tab and choose **Disconnect** to release the COM/TTY port for external flashing tools, then choose **Reconnect** afterward with the tab, screen contents, scrollback, and log intact.
  - **Telnet & RDP remote desktop**: Telnet supports custom character encodings, terminal types, and optional auto-login. RDP sessions can open inside a native YooCli tab or hand off to the system client (`mstsc` on Windows / FreeRDP on Linux & macOS) with FreeRDP compatibility presets and custom arguments.

![Quick connect home page listing grouped hosts with four API nodes checked and Open selected ready in the upper right](./docs/screenshots/sessions-en.png)

---

## Multi-window, split panes, and the 8-tier status bar (including Zen mode)

### Detach, cross-window merge, and smooth window dragging

- **Detach into a new window**: Drag any tab (including new tabs and editor tabs) out of a window to create an independent window inheriting the full source window’s size and Zen mode state.
- **Cross-window tab merge**: Dragging a tab across another YooCli window’s tab bar displays a drop indicator **without stealing focus**. Drop targets resolve using physical DPI coordinates across monitors, and **editor tabs preserve unsaved modifications** across windows.
- **Live updates during move/resize**: Dragging or resizing a window keeps terminals in other windows updating in real time. On Windows, dragging a window to the top edge maximizes it and dragging to the left or right edge snaps it to half-screen.
- **Split panes & window-wide tab switcher**:
  - Click **1**, **Side**, **Stack**, or **2×2** at the bottom left to tile terminals, or right-click any tab for **Split right**, **Split down**, and **Merge panes**.
  - Click **⌄** on any tab bar to view every tab across all panes in the current window and jump straight to the target pane.
  - Dragging a window border or pane divider shows a live grid size overlay (`120×40`) centered in each affected terminal, fading out ~650 ms after settling as the status bar updates.

### Zen (Focus) mode and the unified 8-tier status bar

Press `Ctrl+Alt+Z` (`⌥⌘Z` on macOS) or click the Focus mode button in the top-right toolbar to hide sidebars and edge strips so terminals fill the window. Press `Alt+Enter` to toggle terminal fullscreen (hiding tab bars while keeping `Ctrl+Tab` navigation active).

![Four API nodes tiled 2×2 in Focus mode with slow requests highlighted in yellow on API 03 and the 8-tier status bar below](./docs/screenshots/focus-en.png)

**Normal mode and Zen mode share the same 8-tier responsive status bar**, cleanly divided into left and right groups:

- **Left group (left to right)**: `1 / Side / Stack / 2×2` pane layout buttons · `Online / Disconnected` state · target address (masked as `SSH ****@****` when privacy masking is active) · protocol & terminal type (`SSH xterm-256color`).
- **Right group (left to right)**: `panes / sessions` count · terminal grid (`cols×rows`) & 1-based cursor position (`row,col`) · `>_` quick-command bar toggle · sync scope (`Visible` / `All tabs`) & `Sync` button.
- **Narrow-window graceful priority**: As the window narrows, complete groups hide in strict priority order without clipping controls: **protocol (tier 8) → target address (7) → connection state (6) → grid & cursor reading (5) → pane/session counts (4) → sync controls (3) → layout buttons (2) → quick-command toggle (1)**. **While broadcast sync is active, even an ultra-narrow window that hides the sync button renders a red 2 px top warning line across the strip so you never broadcast silently.**
- **Independent visibility controls**: Under **Settings → Sidebars**, independently toggle **Normal mode status bar**, **Zen status bar**, and **Connection details below tabs** (broadcast warnings and disconnect notices always remain visible).

---

## Synchronized input across hosts (Broadcast)

To run diagnostics, inspect load, or push configurations across several servers simultaneously, activate **Sync** from the bottom-right status bar (or the sync icon in the top-right toolbar):

1. **Choose scope**: Toggle between **Visible** (panes currently on screen) and **All tabs** (every tab in the window, including background tabs), then click **Sync**.
2. **Verify recipients & exclude nodes**: Each targeted pane displays a red banner (for example `Sync 4 · Visible`) with **Exclude** (to opt out a single host) and **Stop** (to halt broadcasting immediately).
3. **Live membership rules**: Sessions coming online within the selected scope join automatically while manual exclusions persist. Switching between Normal and Zen modes preserves the active sync group and exclusions.

![2×2 split panes with Sync enabled showing red broadcast banners with Exclude and Stop buttons and simultaneous uptime results across all four nodes](./docs/screenshots/terminal-en.png)

### Synced paste, completions, uploads, and disconnect safety

- **Synced paste & command completions**: Pasting text or accepting a completion suggestion sends the text to every live terminal in scope using each terminal’s own paste mode. **Multiline paste confirmation displays the recipient count and automatically cancels if targets or connection states change before you confirm.**
- **Synced file uploads**: Dragged images and files are mirrored to other available SFTP sessions in the sync group (using each session’s current SFTP directory) **only when `Settings → Sessions → Sync input → Sync file uploads` is enabled**.
- **Disconnect timestamps & opt-in batch actions** (**Settings → Sessions → Sync input**):
  - Disconnected SSH tabs display your local disconnect timestamp and never receive keystrokes.
  - **Show sync warning in each pane** (on by default): hide banners for extra space while keeping toolbar and status bar sync indicators active.
  - **Reconnect with Enter during sync** (off by default): press `Enter` inside a disconnected SSH tab to reconnect all non-excluded disconnected SSH tabs in the current sync scope (`Enter` in live tabs remains normal input).
  - **Ctrl+D closes disconnected SSH tabs and empty windows** (off by default):
    - **Live terminals stay safe**: In a live SSH session, `Ctrl+D` always goes to the remote program (such as exiting an empty shell or detaching GNU `screen` with `Ctrl+A`, `Ctrl+D`) and keeps the tab open; during sync, it goes to every live target in scope.
    - Enabling this switch **only affects disconnected SSH tabs and empty windows**: press `Ctrl+D` on a disconnected SSH tab to close it (or close all disconnected SSH tabs in scope during sync), and press again when only new tabs remain to close the window.

> **Verify recipients before typing.** The **All tabs** scope includes hidden background tabs.

---

## Background tab alerts

Keep track of long builds, deployments, or tailing logs without switching back repeatedly:

- **Blue output alerts**: Inactive SSH and local terminal tabs turn their title text blue on new output and **flash blue/white** during continuous output. Activating the tab clears the alert. Disable blue output highlights under **Settings → Sessions → Sync input → Highlight background output**.
- **Red unexpected disconnect alerts**: An unexpected disconnect always turns the tab title text **red** regardless of the blue alert setting.
- **Multi-window unfocused awareness**: When you switch to another YooCli window or another application, even the selected tab in the unfocused window receives output and disconnect alerts. Returning to that window clears only its currently active tab’s alert.
- **Unchanged status dots**: Tab dots continue showing live connection state (green = online, amber = connecting, red = disconnected, accent = modified editor tab).

---

## SFTP file management, directory tracking, and built-in text editor

### Compact single-pane and dual-pane comparison views

- **Compact single-pane view**: Removes wasted header padding, pairing a scrollable keyboard-navigable **Directory tree** on the left with the remote listing on the right. Local shell, serial, and Telnet sessions hide the SFTP area automatically so the terminal gets the full height.
- **Dual-pane split view**: Click **Split view** to place a local folder pane beside the remote pane with symmetrical headers, independent bookmark/recent menus, live **Filter names** search inputs, cross-pane upload/download/copy/move, and drag-out to your OS file manager.
- **Bookmarks, recent folders & path completion**: Star/unstar folders, jump via the recent-folders clock menu, reorder local bookmarks, copy or paste-and-go paths, and press `Tab` in the path bar for path auto-completion.
- **Settings (`Settings → SFTP` & `Settings → General → Download`)**: Toggle **Enable SFTP** without dropping SSH, choose whether new SSH sessions start with SFTP expanded or collapsed, enable **Resume SFTP downloads** (`.filepart` continuation), and configure an external editor with custom arguments (`{file}`).

![SFTP dual-pane split view comparing local /tmp/atlas-deploy beside remote /srv/atlas with live filename filters, bookmarks, and the full tier-8 status bar](./docs/screenshots/sftp-dual-en.png)

### Remote file operations in Windows v0.8.34

- Copy, cut and paste remote items across windows of the same application. Both ends show cross-server progress and can stop the transfer. Copy again after reconnecting.
- The status bar shows the active operation until refreshes finish. Editors open next to their SSH session and return focus to it on close when available.
- Drag the session form scrollbar or click and hold the track to page. Explicit SOCKS5 or HTTP CONNECT settings take precedence over `ALL_PROXY` and `all_proxy`. Invalid proxies and conflicting jump routes block the connection. Check `yoocli_route` in the log for proxy endpoints.
- The status bar shows entry, folder and file counts once a directory loads. The panel keeps your current path until you explicitly enter `cd` and waits for output to settle after a multi-line paste.
- Copy with `Ctrl+C` or cut with `Ctrl+X`, then paste with `Ctrl+V` in the destination directory. Same-server copies require SSH command execution and `cp -a -n`. Moves use SFTP rename. Both keep the data on the server.
- After confirmation, cross-server transfers stream up to four files at once through your device without staging temporary copies. Moves remove originals only after the whole batch passes destination size and source metadata checks. Only regular files and directories are supported.
- Folder deletion uses a server-side command when available. The stop button between Up and Refresh cancels active tasks in the current tab after confirmation. Completed changes remain in place and partial files may remain at the destination.

### SFTP keyboard navigation & multi-select

- **Selection**: `Ctrl`-click (`⌘`-click on macOS) toggles individual rows while keeping highlights, checkboxes, and counts in sync; `Shift`-click or `Shift+↑/↓/PgUp/PgDn` selects a contiguous range from the anchor; `Ctrl+A` (`⌘A`) checks or clears every row.
- **Navigation & file ops**: `F5` refreshes; `↑`/`↓` moves selection; `PgUp`/`PgDn` pages; `Enter` enters folders or opens files; `Backspace` goes up one directory; `F2` renames (remote list); `Ctrl+C`/`Ctrl+V` (`⌘C`/`⌘V`) copies and pastes/uploads; `Delete` (or `⌘Backspace` on macOS) opens the delete confirmation dialog.
- **Directory tree**: Browse with scroll wheel, `↑`/`↓`, `PgUp`/`PgDn`, and press `Enter` to expand/open the focused folder.
- **Dialog keyboard flow**: New folder and rename dialogs auto-focus the text field on opening; use `Tab` / `Shift+Tab` to move between controls, `Enter` to confirm, and `Esc` to cancel.

> **Deletion warning**: Pressing `Enter` in the SFTP delete confirmation dialog executes the deletion immediately. **Deleting local files is permanent and cannot be undone.** Always double-check the target list first.

### Terminal `cd` directory tracking

With **Settings → SFTP → SFTP follows terminal cd** enabled (default on), running `cd` in the terminal keeps SFTP in sync:

1. **OSC 7 & multiplexer pass-through**: Supports Bash/Zsh OSC 7 notifications and recognizes `screen` and `tmux` DCS pass-through messages while verifying hostname matching so jumping to another host never mis-switches the file panel.
2. **Silent Linux fallback probe**: When no notification arrives on Linux, YooCli can query the foreground shell’s working directory over a separate SSH exec channel (requires SSH command execution and `/proc` visibility permissions).
3. **GNU `screen` safety**: Directory tracking never queries GNU `screen` window numbers (preventing screen status prompts from obscuring terminal output), and keeps the current SFTP path when multiple `screen` windows share a session without notifications.

### Built-in text editor (Tab or Detached Window)

Double-click or edit a remote text file to open it as an **editor tab** inside the main window (drag it to split beside your terminal) or switch to a detached editor window in **Settings → SFTP → Open files in a tab**:

- **Find & Replace**:
  - `Ctrl+F` (`⌘F` on macOS) opens Find: `Enter` cycles matches and `Tab` reverses search direction.
  - `Ctrl+H` (`⌘H` when focused in the editor on macOS; retains macOS Hide elsewhere) opens Replace: `Tab` moves from Find → Replacement → **Replace all**, and `Enter` applies. Leave the replacement field blank to delete all matches. `Esc` closes the bar while keeping both fields.
- **Undo, gutter selection & draft protection**:
  - Per-tab Undo/Redo history (`Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z`; `⌘Z` / `⇧⌘Z` on macOS).
  - Click, drag, or `Shift`-click line numbers in the gutter to select whole lines.
  - `Ctrl+S` (`⌘S`) waits for remote server confirmation before clearing the modified indicator, reports remote write errors in the SFTP status bar, prompts before discarding unsaved edits, and preserves unsaved drafts when dragged across windows.

![Built-in text editor tab editing config.yaml with syntax highlighting, line-number gutter, and Find & Replace bar (shown in Simplified Chinese UI)](./docs/screenshots/editor-zh.png)

---

## Live server monitoring sidebar and detached monitor windows

Connected SSH tabs collect metrics independently in the background (even while inactive or unfocused) and preserve the final resource snapshot on disconnect:

- **Host overview**: Connection indicator, one-click IP copy, full-width **System information** button, uptime, 1/5/15-minute load averages, and CPU, Memory, Swap, and GPU bars (auto-shown when `nvidia-smi` is available).
- **1-second-per-column traffic & latency charts**:
  - Each column represents 1 second (1 logical pixel wide); widen the sidebar to inspect up to **10 minutes** of history.
  - Network rates use remote monotonic sample timestamps to eliminate burst spikes when SSH batches samples.
  - Upload (orange), download (green), and SSH RTT latency (blue) use distinct colors, with overlapping traffic bars segmented to prevent muddy blending.
  - Switch between multiple network interfaces (`eth0`, `ens3`, etc.) without interrupting history collection on other interfaces.
- **Top 4 processes**: Click **Memory** or **CPU** to sort descending; click **Command** or any process row to open the full detached **Processes** window (searchable by name, PID, or listening port, with resident memory RSS and numeric-descending / text-ascending column sorting).
- **Disk mounts**: Usage bars stay inside the capacity column to keep long paths legible; hover to inspect full mount paths and drag to reorder mounts (saved per session without interruption from live refreshes).
- **Detached System information & Processes windows**: Open centered over the workspace within the display work area and include desktop-standard scrollbars (anchor drag, track click paging, press-and-hold paging repeat, wheel, and `PgUp` / `PgDn`).
- **Modular visibility**: Hide the resource sidebar completely or toggle individual sections (CPU/Memory/Swap/GPU, traffic, latency, top 4 processes, disks, local traffic) under **Settings → Sidebars**.

---

## Terminal rendering, scrollbars, and interaction details

- **Local scrollback in alternate screen (`Settings → Sessions → Connection`)**: Enable **Local scrollback in alternate screen** to browse local output history with the mouse wheel or scrollbar inside `screen` and `tmux` (the live cursor hides during scrollback; typing returns live).
  > **History boundary**: Local scrollback only retains lines transmitted to YooCli. Use `screen` or `tmux` copy mode for buffer lines the multiplexer never sent to the client.
- **Preserved scrollback on clear/redraw**: Normal screen clears and full-screen TUI redraws (`top`, `vim`) preserve scrolled-off history. Configure **512 to 100,000 lines per tab** (default `2048`) under **Settings → Sessions → Connection → Terminal scrollback lines**, and optionally keep history across disconnects.
- **Desktop-standard custom scrollbars**: Clicking the thumb never jumps, dragging anchors at the grab point, clicking the track pages one screen, and holding the track repeats paging. Choose **Hidden**, **Narrow · 1×**, **Wide · 2×**, or **Wider · 3×** under **Settings → Sessions → Connection → Terminal scrollbar width**.
- **Triple-click whole-line copy**: Triple-click in any local or SSH terminal to copy the full logical line across soft wraps without inserting extra newlines; the highlight tracks the text as output scrolls. Hold `Shift` + triple-click when a remote app captures mouse input.
- **Clipboard & command assistance**:
  - Under **Settings → General**, opt into **Right-click copy or paste** (works even inside mouse-tracking apps like Vim; `Shift`+right-click opens the menu), **Allow remote programs to copy to the clipboard** (write-only OSC 52 for `tmux`, Neovim, Claude Code, Codex), and **Confirm multiline paste**.
  - When inline command suggestions pop up, `↑`/`↓` still browse shell history, `Shift+↑`/`↓` cycles suggestions, `Tab` accepts, and `Esc` dismisses.
  - Built-in output highlighting (`log` / `devops` presets + custom regex rules) and automatic JSON line formatting under **Settings → Appearance → Output**.
- **Independent UI, data & CJK typography (`Settings → Appearance → Font`)**: Keep the system font for UI chrome, set a dedicated monospace font for addresses/permissions/numbers, and configure separate **main terminal** and **Asian (CJK)** fonts with independent size/weight and baseline alignment. Preview line spacing, character spacing, and per-edge padding (`Auto` or explicit pixels down to `0`, reserving space for a visible scrollbar), plus cursor shape (block/bar/underline), color, and blink toggle.
- **One-click Privacy Mask**: Click the toolbar eye icon before screen sharing to mask SSH usernames, hosts, tab titles, and status-bar targets.

---

## Detached Settings window, backup & restore, updates, and AI / MCP

### Detached resizable Settings window

Clicking the gear icon opens an independent **YooCli Settings** window:

- Move it beside your terminal or onto a second monitor to preview font, theme, wallpaper, and layout changes live; resize freely from any edge or bottom-right corner.
- Use **Search settings…** at the top left to jump directly to any option with animated row highlighting.
- Click the gear icon again to bring an open Settings window forward, or press `Esc` to close it.

![Detached resizable YooCli Settings window showing Updates with Direct, System, HTTP, and SOCKS5 proxy configuration](./docs/screenshots/settings-en.png)

### Backup, restore, and WebDAV sync

Configure portable backups under **Settings → Backup & restore** and **Settings → WebDAV**:

- **Remembered backup categories**: Choose any combination of **Connections** (including groups, jump hosts, and SFTP bookmarks), **Saved logins**, **Quick commands**, and **Preferences** (excluding local paths, window geometry, and custom wallpaper files). Your four category selections persist across restarts.
- **Opt-in passphrase encryption**: **Include passwords and keys** always requires explicit confirmation. When off, no secret leaves your machine; when on, secrets are encrypted with a passphrase (8+ characters, unrecoverable if forgotten; key files referenced by path are not copied).
- **Local JSON or manual WebDAV**: Export locally or upload manually to WebDAV (`yoocli-backup.json` beside the connections file; supports trusted self-signed NAS/LAN certs and never connects automatically on startup). Restore previews changes first and preserves existing items unless you choose to overwrite.

### AI agents and local / remote MCP

- **AI agents (`Settings → AI agents`)**: Automatically discovers installed agent CLIs (Claude Code, Codex, Gemini CLI, Cursor CLI, etc.), supports custom agent commands, a shared default start folder, and per-agent folder history.
- **Local & remote MCP (`Settings → MCP`)**:
  - Run `yoocli mcp serve` for local `stdio` MCP clients, with a one-click copyable JSON snippet (`claude_desktop_config.json`, etc.).
  - Protected by explicit permission gates: **Enable MCP server**, **Use saved credentials** (authenticates without ever exposing secrets), **Allow arbitrary SSH commands**, **Allow file transfers**, **Allow sudo / run as another user**, per-session **Allow MCP access to this session**, and a tamper-evident hash-chained audit log (`mcp-audit.jsonl`, viewable with `yoocli cli audit`).
  - For authenticated remote MCP over Streamable HTTP (`--http-config`, OAuth 2.1 RS256 + HTTPS reverse proxy on Linux or Windows), see [`./docs/REMOTE_MCP.md`](./docs/REMOTE_MCP.md).

---

## Keyboard shortcuts reference

> All bindings in **Tabs**, **Window**, and **Terminal** can be searched, rebound, or reset under **Settings → Shortcuts**.

### Tabs & Window

| Action | Windows / Linux | macOS |
| --- | --- | --- |
| New tab | `Ctrl+Shift+T` | `⌘⇧T` |
| Next / previous tab (across panes and windows) | `Ctrl+Tab` / `Ctrl+Shift+Tab` | `⌃Tab` / `⌃⇧Tab` |
| Close tab (also middle-click tab) | `Ctrl+Shift+W` | `⌘W` |
| New window | `Ctrl+Shift+N` | `⇧⌘N` |
| Toggle Zen (focus) mode | `Ctrl+Alt+Z` | `⌥⌘Z` |
| Toggle terminal fullscreen | `Alt+Enter` | `⌥↩` |

### Terminal & Command Completion

| Action | Windows / Linux | macOS |
| --- | --- | --- |
| Interrupt running command (send `^C`) | `Ctrl+C` | `⌃C` |
| Copy selection | `Ctrl+Shift+C` | `⌘C` |
| Paste (also `Ctrl+Shift+V`; `Shift+Insert` / middle-click with extra shortcuts) | `Ctrl+V` | `⌘V` |
| Find in terminal | `Ctrl+F` | `⌘F` |
| Jump to command history search | `Ctrl+Shift+R` | `⇧⌘R` |
| Zoom font in / out / reset (current session) | `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | `⌘=` / `⌘-` / `⌘0` |
| Zoom font in / out / reset (all sessions in window) | `Ctrl+Alt+=` / `Ctrl+Alt+-` / `Ctrl+Alt+0` | `⌥⌘=` / `⌥⌘-` / `⌥⌘0` |
| Copy whole logical line (hold `Shift` when remote captures mouse) | Triple-click | Triple-click |
| With suggestions open: browse shell history | `↑` / `↓` | `↑` / `↓` |
| With suggestions open: pick suggestion / accept / dismiss | `Shift+↑/↓` / `Tab` / `Esc` | `Shift+↑/↓` / `Tab` / `Esc` |

### SFTP File Lists & Dialogs

| Action | Windows / Linux | macOS |
| --- | --- | --- |
| Refresh folder | `F5` | `F5` |
| Navigate / page / open or enter folder | `↑` `↓` / `PgUp` `PgDn` / `Enter` | `↑` `↓` / `PgUp` `PgDn` / `↩` |
| Parent folder | `Backspace` | `⌫` |
| Toggle item / select range / select all | `Ctrl+click` / `Shift+click or arrows` / `Ctrl+A` | `⌘+click` / `Shift+click or arrows` / `⌘A` |
| Copy / cut / paste or upload / rename (remote list) | `Ctrl+C` / `Ctrl+X` / `Ctrl+V` / `F2` | `⌘C` / — / `⌘V` / `F2` |
| Delete selected or focused item (confirmation required; local deletion is permanent) | `Delete` | `Delete` or `⌘⌫` |
| Path bar auto-completion | `Tab` / `↑` `↓` / `Enter` / `Esc` | `Tab` / `↑` `↓` / `↩` / `Esc` |
| Inside New / Rename / Delete dialogs | `Tab` `Shift+Tab` / `Enter` / `Esc` | `Tab` `Shift+Tab` / `↩` / `Esc` |

### Built-in Text Editor

| Action | Windows / Linux | macOS |
| --- | --- | --- |
| Find (`Enter` next match, `Tab` reverse direction) | `Ctrl+F` | `⌘F` or `⌃F` |
| Replace (`Tab` through Replacement & Replace all, `Enter` apply) | `Ctrl+H` | `⌘H` or `⌃H` |
| Save remote file (clears modified state after server confirms) | `Ctrl+S` | `⌘S` or `⌃S` |
| Undo / Redo | `Ctrl+Z` / `Ctrl+Y` (or `Ctrl+Shift+Z`) | `⌘Z` / `⇧⌘Z` (or `⌘Y`) |
| Close editor tab or window (`Esc` also closes detached editor) | `Ctrl+W` | `⌘W` |
| Select whole lines | Click / drag / `Shift+click` gutter | Click / drag / `Shift+click` gutter |

---

*Screenshots were captured live on macOS from **YooCli v0.8.31** running against an isolated loopback synthetic environment. All hostnames, RFC 5737 IP addresses, accounts, directories, logs, and metrics shown are sample data.*

YooCli is built with Rust and Slint and is available under MIT or Apache-2.0. See [third-party notices](./THIRD_PARTY_NOTICES.md).
