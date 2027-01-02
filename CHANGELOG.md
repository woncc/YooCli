# YooCli 更新日志 · Changelog

## [0.8.34] - 2027-01-02

**Windows x64 · SFTP 跨服复制与移动提速（#113）**

- 下载和上传同时进行，数据经本机内存分块转发，无需把整批文件暂存到磁盘。单窗口和跨窗口粘贴都可使用。
- 两端分别使用独立 SFTP 数据通道，直连和代理沿用各自的并发设置。每批最多同时传输 4 个文件，和普通上传、下载共用连接的并发额度。
- 保留跨服确认与重名保护。移动前核对整批目标文件大小、源文件大小和修改时间，校验失败或在清理前取消会保留源文件。中断后目标端可能留下部分文件。

<details>
<summary>English · YooCli v0.8.34</summary>

- Cross-server copies and moves stream through bounded memory on your device. Uploading begins before downloading finishes, with no temporary file staging.
- Dedicated SFTP channels use each connection’s direct or proxy pipeline. Up to four files run concurrently within existing transfer limits.
- Confirmation and exclusive creation remain in place. Moves check destination sizes and source metadata before removing originals. Interrupted transfers may leave partial files at the destination.

Windows x64 MSI and ZIP only.

</details>

## [0.8.33] - 2027-01-02

**Windows x64 · 多窗口文件操作与 SSH 代理**

- SFTP 忙碌时持续显示正在执行的操作，刷新结束后再显示目录统计。#108
- 支持在一个 YooCli 窗口复制或剪切远端文件，在另一个窗口粘贴。跨服时两端都显示传输进度，来源连接变化后需重新复制。#109
- 新建和编辑会话使用统一的滚动条，支持拖动、单击翻页和长按连续翻页。#110
- SSH 和 SFTP 的代理配置无效、代理拒绝连接或跳板链代理冲突时停止连接。加大代理链路的传输窗口，日志记录代理地址，不记录认证信息。#111
- 内置编辑器在来源 SSH 标签右侧打开，最新文档紧邻来源。关闭当前文档优先回到来源会话。#112

会话支持 SOCKS5 和 HTTP CONNECT。原先填写 `https://` 的配置不再按明文 HTTP 连接，请核实代理服务实际支持的协议。仅提供 Windows x64 MSI 与 ZIP。

<details>
<summary>English · YooCli v0.8.33</summary>

- SFTP keeps the active operation visible until work and refreshes finish, then restores folder counts.
- Copy or cut across YooCli windows. Cross-server transfers show progress on both ends. Copy again if the source reconnects.
- Session forms support dragging the scrollbar and clicking or holding the track to page.
- SSH and SFTP stop on invalid, rejected or conflicting proxy routes. Tunneled transfers use a larger window. Logs show proxy endpoints without credentials.
- New editor tabs open beside their SSH owner. Closing the active document returns focus to that session when available.

Supported session proxies are SOCKS5 and HTTP CONNECT. Check legacy `https://` settings as they are no longer treated as plaintext HTTP. Windows x64 MSI and ZIP only.

</details>

## [0.8.32] - 2027-01-02

**Windows x64 · SFTP 文件操作**

- 目录加载完成后，状态栏显示总数、文件夹数和文件数。终端输入 `cd` 后等输出平静再跟随，空回车和普通命令不会把手动浏览的目录切走。#104
- 删除目录优先使用独立 SSH 通道批量执行。服务器拒绝执行命令时，改用 SFTP 并发删除文件。#105
- 返回上级与刷新之间新增终止按钮。确认后停止当前标签页的 SFTP 任务，已完成的更改不会回滚。#106
- 远端文件列表支持 Ctrl+X 剪切、Ctrl+V 粘贴。同服复制使用远端 `cp`，移动使用 SFTP 重命名，重名时另取名称。跨服操作需确认本机临时空间占用，移动仅在整批上传和大小核对成功后清理源文件。#107

跨服传输支持普通文件和目录，遇到链接或特殊文件会中止。中断后目标端可能保留部分文件。仅提供 Windows x64 MSI 与 ZIP，Apple 芯片 Mac 请使用 [v0.8.28](https://github.com/woncc/YooCli/releases/tag/v0.8.28)。

<details>
<summary>English · YooCli v0.8.32</summary>

- See file and folder counts once a directory loads. Terminal tracking waits for output to settle after an explicit `cd`.
- Delete in the background over SSH, with concurrent SFTP removal when the server rejects commands.
- Stop active SFTP operations from the toolbar after confirmation. Completed changes cannot be undone.
- Cut remote files with Ctrl+X and paste with Ctrl+V. Same-server copies use remote `cp` and moves use SFTP rename. Cross-server transfers require confirmation and temporary local space. A move removes sources only after all uploads and size checks succeed.

Cross-server transfers support regular files and folders. Links and special files stop the operation. Interrupted transfers may leave partial files at the destination. Windows x64 MSI and ZIP only.

</details>

## [0.8.31] - 2026-12-30

**Windows x64 · 多窗口操作与 SFTP**

- 拖动、缩放窗口时，其他窗口的终端可继续刷新。拖到屏幕顶部可最大化，左右边缘可半屏贴靠。#97
- 拖动标签经过另一窗口时显示投放提示，松手后再合并。跨显示器按物理坐标判断落点，编辑器标签保留未保存内容。#98
- SFTP 目录跟随不再向 GNU screen 查询窗口编号，避免底部提示遮挡输出。没有目录通知且同一 screen 有多个窗口时保留当前路径，避免切错目录。#99
- 窗口失焦后，选中标签也能收到新输出和意外断线提醒。切回时只清除当前标签的提醒。#100
- 新建、重命名等弹窗打开后可直接输入。Tab 和 Shift+Tab 切换控件，Esc 取消。**在 SFTP 删除确认框按 Enter 会执行删除**，请先核对目标。#101
- 本地和远端文件列表首次 Ctrl 多选时同步更新勾选、高亮与计数，Shift 连选保留起点。#102

本次提供 Windows x64 的 MSI 和 ZIP。Apple 芯片 Mac 请继续使用 [v0.8.28](https://github.com/woncc/YooCli/releases/tag/v0.8.28)。

<details>
<summary>English · YooCli v0.8.31</summary>

- Keep terminals updating while moving or resizing windows. Drag to the top to maximize or to a side to tile.
- Merge tabs across displays without stealing focus on hover. Editor tabs keep unsaved changes.
- Follow directories without triggering GNU screen status messages. If several screen windows share a session and no directory notification is available, the file panel keeps its current path.
- Output and unexpected disconnects also flag the selected tab in an unfocused window.
- File dialogs focus the input on opening. Tab and Shift+Tab navigate controls, Esc cancels. **Enter confirms SFTP deletion.**
- Ctrl and Shift selection now keep file highlights, checkboxes and counts together.

Windows x64 MSI and ZIP only. The latest Apple silicon build remains [v0.8.28](https://github.com/woncc/YooCli/releases/tag/v0.8.28).
</details>

## [0.8.30] - 2026-12-29

**Windows x64 · 后台会话提醒与 SFTP 操作改进**

- 普通和专注模式共用八级底栏。窗口变窄时，优先保留快捷命令、分屏和同步输入。#91
- SFTP 单栏收起多余的路径栏留白。双栏支持 F5 刷新、方向键导航、Ctrl 多选和 Shift 连选。按 Delete 后需确认，删除本地文件不可撤销。#92 #95
- 目录跟随识别 screen 和 tmux 透传通知，忽略主机不匹配的路径。没有通知时，支持在 Linux 上通过独立 SSH 通道查询前台 Shell 目录。服务器需允许执行命令和读取对应进程信息。#93
- 后台标签有输出时标题变蓝，持续输出时闪烁。意外断开显示红字，切回清除提醒。可在设置中关闭蓝字提醒。#94
- 终端和独立监控窗口的滚动条保留拖动起点，点击轨道按页滚动，长按连续翻页。#96

本次只提供 Windows x64 的 MSI 和 ZIP。Apple 芯片 Mac 请继续使用 [v0.8.28](https://github.com/woncc/YooCli/releases/tag/v0.8.28)。

<details>
<summary>English · YooCli v0.8.30</summary>

- The status bar keeps commands, pane layouts and broadcast controls accessible as the window narrows.
- SFTP removes the unused single-pane header space. Use F5, arrows, Ctrl-click and Shift-click in file lists. Local deletion requires confirmation and is permanent.
- Directory tracking recognizes screen and tmux pass-through messages. On Linux, a fallback checks the foreground shell when SSH exec and process permissions allow it.
- Background titles flash blue during output and turn red on unexpected disconnects. Activate a tab to clear its alert or disable blue alerts in Settings.
- Terminal and monitor scrollbars preserve the grab point. Click the track to page or hold to repeat.

Windows x64 MSI and ZIP only. Apple silicon users can continue using [v0.8.28](https://github.com/woncc/YooCli/releases/tag/v0.8.28).

</details>

## [0.8.29] - 2026-12-29

**Windows x64 专版**

本次仅发布 Windows x64 的 MSI 安装包和 ZIP 便携包。应用功能与 v0.8.28 相同，已安装该版本的用户可跳过此次更新。发布流程会在发布前检查这两份文件是否齐全。

Apple 芯片 Mac 请继续使用 [v0.8.28](https://github.com/woncc/YooCli/releases/tag/v0.8.28)。

<details>
<summary>English · YooCli v0.8.29</summary>

This Windows x64 release includes an MSI installer and a portable ZIP. The release workflow checks that both files are present before publishing. App features are unchanged from v0.8.28, so existing users can skip this update.

For Apple silicon Macs, use [v0.8.28](https://github.com/woncc/YooCli/releases/tag/v0.8.28).

</details>

## [0.8.28] - 2026-12-27

**SFTP 导航、底栏与在线更新**

- SFTP 最近访问支持点击跳转。目录树可用滚轮、方向键和翻页键浏览，按回车打开选中目录。本地终端、串口和 Telnet 不再预留 SFTP 区域。#84 #87
- 普通和专注模式共用紧凑底栏，按实际宽度显示连接状态、窗格数、终端尺寸和同步输入等控件。#88
- 远端网速优先按采样时间计算，避免多次采样一起到达时出现虚假峰值。#89
- 在「设置 → 软件更新」选择直连、跟随系统、HTTP 或 SOCKS5，点击「应用代理」后生效。检查更新、测速和下载共用设置。镜像可用于发现新版本，安装包摘要仍须由 GitHub 确认。下载验证完成后，独立设置窗口显示「安装并重启」。#85 #90
- 备份时选择的连接、已保存身份、快捷命令和偏好设置会保留到下次启动。是否包含密码等敏感数据仍需单独确认。#86

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.28</summary>

- Jump to recent SFTP folders and browse the directory tree with the wheel, arrow keys, Page Up, Page Down and Enter. Local, serial and Telnet sessions now use the full terminal area. #84 #87
- Normal and focus modes share a compact status bar that measures the available space before showing groups of controls. #88
- Network rates use remote sample times to avoid spikes when SSH delivers several samples together. #89
- Select Direct, System, HTTP or SOCKS5 in Updates and click Apply proxy. Checks, speed tests and downloads share this setting. Mirrors can announce a release, but GitHub must confirm its checksums. Detached settings now show Install and restart after verification. #85 #90
- YooCli remembers the four backup categories across restarts. Including secrets remains a separate choice. #86

</details>

## [0.8.27] - 2026-12-27

**SFTP 编辑器保存与草稿保护**

- 独立编辑器在服务器确认保存后才清除“已修改”。等待期间继续输入的内容仍标为未保存。
- 保存失败时，编辑器会显示“保存失败”，SFTP 状态栏提供远端错误详情。关闭有未保存修改的窗口时，仍会询问是否放弃修改。
- 独立窗口有未保存的修改时，打开其他文件会提示先保存或关闭当前文件，避免覆盖草稿。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.27</summary>

- The detached editor waits for the server to confirm a save. Edits made while the request is in progress stay marked as modified.
- Editors show “Save failed” when a write fails. The SFTP status bar reports remote errors, and closing a modified document still prompts you before discarding changes.
- Opening another file can no longer overwrite unsaved edits in the detached window. Save or close the current file first.

</details>

## [0.8.26] - 2026-12-27

**macOS 编辑器快捷键与 SFTP 状态栏**

- 修复 macOS 辅助输入偶尔把查找、替换和撤销快捷键当成普通字母写入文件的问题。#80
- 编辑器获得焦点时，⌘H 打开替换框。切回其他区域后，⌘H 仍可隐藏应用。标签页和独立编辑窗口均支持。#80
- SFTP 成功打开文本文件后，底栏恢复显示当前目录，不再停留在“正在打开”。其他传输提示会保留。#83

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.26</summary>

- Fixed a macOS accessibility input issue that could insert letters into a document when using Find, Replace or Undo. #80
- ⌘H opens Replace when an editor tab or detached editor has focus. Elsewhere it retains the macOS Hide shortcut. #80
- After a text file opens, the SFTP status bar shows the current directory again while preserving unrelated transfer messages. #83

</details>

## [0.8.25] - 2026-12-27

**SFTP 书签与编辑器、网卡历史和状态栏**

- 修复书签菜单中点击 × 无法移除目录的问题。本地书签的上下移动按钮也能稳定点击。#79
- 编辑器标签页和独立窗口支持 Ctrl+F 查找、Ctrl+H 替换。按 Enter 循环选中匹配项，Tab 可切换查找方向，或依次进入替换框和「全部替换」。Esc 收起工具栏并保留输入。替换框留空可批量删除，支持撤销和恢复。#80
- 点击进程行即可查看完整列表。悬停查看磁盘完整路径。切换网卡时各自的流量历史连续保留，图表为刻度留出更多空间。#81
- 侧栏连接灯与标签页同步，在线绿色、连接中黄色、断开红色，欢迎页保持中性。#82
- 普通模式底栏显示会话、终端尺寸、光标位置和同步控制。移除侧栏「本机」行，保留 SFTP 自己的底栏。可分别隐藏普通模式底栏和标签下方的连接信息。#83

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.25</summary>

- Remove bookmarks directly from the SFTP menu and reorder local bookmarks reliably. #79
- Use Ctrl+F and Ctrl+H in editor tabs and detached windows. Enter cycles through matches. Tab reverses direction or moves through the replacement controls. Esc preserves both fields. Replace all supports empty replacements, undo and redo. #80
- Click a process row to open the full list and hover to read full mount paths. Each network interface keeps its own history. Wider chart margins leave room for tick labels. #81
- Connection indicators match the session tabs. The welcome page uses a neutral indicator. #82
- The normal status bar shows session details, grid size, cursor position and sync controls. SFTP keeps its own footer. Hide the main bar and the connection strip independently in settings. #83

</details>

## [0.8.24] - 2026-12-27

**监控侧栏布局与图表可读性**

- 「系统信息」按钮横跨整栏。点击「内存」或「CPU」可切换进程排名，点击「命令」表头可打开完整进程列表。
- 上传、下载和 SSH 延迟采用不同颜色。上传与下载柱重叠时分段显示，避免混色。刻度使用简写，流量和容量读数保留更多小数。
- 磁盘占用色条限于右侧容量列，长路径更容易辨认。监控与快速连接停靠在同一侧时，可以滚动到磁盘区并拖动路径排序。
- 新配置的监控侧栏默认宽度为 257 逻辑像素，已有配置保留原来的宽度。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.24</summary>

- System information now spans the sidebar. Click Memory or CPU to change the process ranking, or click the Command heading to open the full process list.
- Upload, download and SSH latency use distinct colors. Overlapping traffic bars now show separate segments. Shorter axis labels leave more room for the charts, and rate and capacity readings retain more precision.
- Disk usage bars stay in the capacity column so paths remain legible. When Quick connect shares the same edge, scroll down to the disks and drag mount points to reorder them.
- The monitor sidebar starts at 257 logical pixels in new profiles. Existing profiles keep their saved width.

</details>

## [0.8.23] - 2026-12-26

**监控图表、挂载路径排序与独立窗口**

- 设置、进程和系统信息窗口在主窗口上居中打开，靠近屏幕边缘时避开任务栏或程序坞。设置窗口支持拖动边缘和右下角调整大小，修复数据列字体下拉框为空的问题。
- 监控侧栏显示运行时长和最近 1、5、15 分钟的负载。图表使用固定采样列，减少采样时间波动引起的黑缝和峰值跳变。上传为橙红色，下载为绿色，延迟为蓝色。
- 点击「内存」或「CPU%」查看占用最高的四个进程。拖动挂载路径时显示插入线，列表刷新不会打断拖动。
- 进程与系统信息窗口增加右侧滚动条，可拖动滑块或点击轨道定位，支持滚轮和 PgUp / PgDn。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.23</summary>

- Settings, Processes and System Information open centered over their workspace and stay within the display work area. Resize Settings from its edges or corner and choose a data column font from the restored list.
- The sidebar shows uptime and 1-, 5- and 15-minute load averages. Stable sample positions prevent gaps and peak jumps caused by refresh jitter. Upload is orange, download green and latency blue.
- Click Memory or CPU% to rank the top four processes. Drag mount points to the insertion line without interruption from live updates.
- Both monitor windows have scrollbars that support thumb dragging, track clicks, the mouse wheel and PgUp / PgDn.

</details>

## [0.8.22] - 2026-12-26

**独立设置窗口、资源监控与 SFTP 断线恢复**

- 设置可以移到主窗口外，边看终端边调整。重复点击设置图标会置前已有窗口，按 Esc 关闭。
- 资源侧栏的流量和延迟图每秒一列，每列宽 1 个逻辑像素。拉宽可回看最多十分钟。高占用进程分列显示内存、CPU 和命令，挂载路径可拖拽排序并按会话记忆。
- SFTP 读取目录遇到连接中断时会尝试重建连接。补齐中文翻译，可设置新建 SSH 时默认展开或收起文件面板。文件列表支持 PgUp / PgDn 翻页，非编辑时可用 Backspace 返回上级。
- 隐藏快速连接侧栏后，初始新标签页可以关闭，也可以被新会话直接替换。右键 SSH 标签可在连接中、在线或断线时复制地址。
- 进程列表切换到数值列时优先降序，文本列优先升序。中文表头改为「实际内存」。服务器资源窗口根据主窗口和屏幕尺寸打开，两个监控窗口均支持 PgUp / PgDn。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.22</summary>

- Move Settings beside the terminal or onto a second display. Open it again to bring it forward, or press Esc to close.
- Monitor traffic and latency at one logical pixel per second and widen the sidebar to view up to ten minutes. Compare the top four processes by memory, CPU and command. Drag mount points to save their order per session.
- SFTP can reconnect when directory reads lose their transport. Choose the initial file panel state, page through entries with PgUp / PgDn and navigate up with Backspace. Added missing Simplified Chinese translations.
- Close or replace the initial tab when Quick Connect is hidden. Copy the host address from an SSH tab even while connecting or disconnected.
- Process sorting starts highest first for numbers and A–Z for text. Server information opens at a size suited to the workspace. Both monitor windows support PgUp / PgDn.

</details>

## [0.8.21] - 2026-12-26

**工作区布局、SSH 监控与 SFTP 编辑**

- 快速连接和资源侧栏可以分别完全隐藏。同时隐藏后，标题栏、标签页、命令栏与 SFTP 仍能正常使用。
- 资源面板新增 CPU 占用最高的四个进程和分区显隐设置。网速图用半透明柱叠加上下行，拉宽后可回看最多十分钟的采样。SSH 断线后保留资源快照，连接中、在线和断线分别用橙黄、绿、红表示。
- 收起的 SFTP 面板可以点击整条展开，不再触发下方工具提示。窄窗口展开目录树时仍显示路径栏。目录读取成功后才同步路径和文件列表，支持进入目录链接，通道失效时自动重试一次读取。
- 内置编辑器标签支持 Ctrl+S 保存、Ctrl+W 关闭和独立的撤销、恢复历史。点击、拖动或按住 Shift 点击行号即可选择整行。远端确认写入后才清除对应的修改标记。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.21</summary>

- Hide Quick Connect and the resource sidebar independently without entering focus mode.
- See the top four CPU consumers and choose which monitoring sections to show. Fixed-width traffic bars overlap to show both directions. Widen the sidebar to see up to ten minutes of history. SSH tabs retain the last resource snapshot on disconnect and use amber, green and red status indicators.
- Click anywhere on a collapsed SFTP strip to expand it. Narrow toolbars keep the path visible beside the directory tree. Directory navigation follows folder symlinks, retries a lost channel once and updates the path only after a successful listing.
- Editor tabs support save and close shortcuts, per-tab undo and redo, and whole-line selection from the gutter. The modified indicator follows the last write confirmed by the server.

</details>

## [0.8.20] - 2026-12-26

**终端末尾输出与串口重连**

- 修复反复调整窗口大小时旧滚动区域可能覆盖末尾几行的问题。行尾写满后，后续字符能正常折行。处理非 SSH 会话断开时，保留与断开事件同批到达的最后一段输出。
- 串口标签右键菜单支持断开和重新连接，释放端口后再重连，保留屏幕、回滚历史和会话日志。
- 开启右键复制粘贴后，即使 Vim 接管鼠标也能右键复制选区或粘贴。Shift + 右键仍可打开菜单，默认鼠标行为不变。
- 修复折叠嵌套分组后留下的空白，提高自定义壁纸上菜单的可读性。修复部分 Windows 软件渲染窗口最大化或还原后的绘制偏移。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.20</summary>

- Fixed lost lines after repeated resizes with old scroll margins and preserved wrapping at the right edge. Non-SSH sessions now keep output received in the same batch as a disconnect.
- Disconnect and reconnect a serial port from its tab menu while keeping the screen, scrollback and session log. Reconnection becomes available after the port is released.
- Opt-in right-click copy and paste now work in mouse-tracking apps such as Vim. Shift + right-click opens the menu.
- Removed gaps under collapsed folders, improved menu contrast over wallpapers and corrected a Windows software rendering offset after window changes.

Windows x64 (MSI / ZIP) and Apple Silicon (DMG / ZIP).

</details>

## [0.8.19] - 2026-12-25

**修复 macOS 终端粘贴快捷键**

- [#63](https://github.com/woncc/YooCli/issues/63) 使用辅助工具发送 ⌘V 或 ⇧⌘V 时，终端有时会输入字母 v。YooCli 现在会核对当前按键的 Command 状态，单窗格和分屏中的粘贴都遵循所选同步范围。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.19</summary>

- Fixed a macOS issue where pressing ⌘V or ⇧⌘V through accessibility tools could type the letter v instead of pasting. Pasting respects the selected sync scope in both single and split panes.

Windows x64 (MSI / ZIP) and Apple Silicon (DMG / ZIP).

</details>

## [0.8.18] - 2026-12-25

**同步粘贴与整行复制**

- [#63](https://github.com/woncc/YooCli/issues/63) 在单窗格和分屏中，终端粘贴和命令补全都遵循同步输入范围。每个在线终端按自己的粘贴模式接收文本。多行粘贴确认时会显示目标数量，目标或连接发生变化会取消本次粘贴。图片和文件同步受「文件上传同步」开关控制。
- 隐藏标签不再处理终端快捷键。命令栏中的 Alt+Enter 切换全屏，不再误执行命令。
- [#64](https://github.com/woncc/YooCli/issues/64) 在本地或 SSH 终端左键三击即可复制整行，自动拼接软折行，松手后保留高亮。新输出出现时选区跟随原文上移，选中内容全部移出历史后高亮消失。在 screen 或 tmux 中可开启「备用屏幕滚轮回看」查看本地历史。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.18</summary>

- Text pastes and accepted completion suffixes follow the current sync scope. Each live terminal uses its own paste mode. Multiline review shows the recipient count and cancels the paste if the targets or connections change. File and image mirroring respects Sync file uploads.
- Hidden terminals ignore shortcuts. Alt+Enter in the command bar toggles fullscreen without executing the command.
- Triple-click a local or SSH terminal line to copy it across soft wraps. The highlight follows the text through scrollback until it leaves retained history. Enable local alternate-screen scrollback for screen and tmux.

Windows x64 (MSI / ZIP) and Apple Silicon (DMG / ZIP).

</details>

## [0.8.17] - 2026-12-23

**同步输入与 SSH 断线清理** · [#62](https://github.com/woncc/YooCli/issues/62)

- 在线 SSH 中的 Ctrl+D 交给远端程序处理，保留标签页。开启同步输入后，范围内所有在线终端都会收到按键。在空命令行按 Ctrl+D 可让 Shell 正常退出。在 GNU screen 中依次按 Ctrl+A、Ctrl+D 可脱离会话并返回外层 Shell。
- 底栏同步计数现在包括可批量关闭或重连的断线 SSH。两个断线窗格在任一操作开启时显示 2，断线终端不接收键盘输入。
- 「设置 → 同步输入」中的 Ctrl+D 清理默认关闭。开启后可在断线页关闭当前标签或同步范围内的断线 SSH。仅剩新建页时再按一次可关闭窗口。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.17</summary>

- Ctrl+D now reaches the remote program and leaves the tab open. Sync sends the key to every live target in scope. In GNU screen, press Ctrl+A followed by Ctrl+D to detach and return to the outer shell.
- The footer counts disconnected SSH tabs eligible for batch cleanup or reconnect. Only live targets receive keystrokes.
- Ctrl+D cleanup remains off by default under Settings → Sync input. Enable it to close disconnected SSH tabs individually or in sync scope. Press again when only new tabs remain to close the window.

Windows x64 (MSI / ZIP) and Apple Silicon (DMG / ZIP).

</details>

## [0.8.16] - 2026-12-23

**小窗格管理连接与断线会话操作**

- 分屏时，新建标签页中的快速连接、最近连接与 SSH 管理页可在各自窗格内滚动。矮窗格减少留白，方便查看和操作列表底部的记录。[#59](https://github.com/woncc/YooCli/issues/59)
- 「设置 → 同步输入」新增两个独立开关，默认均关闭。开启 Ctrl+D 清理后，在在线 SSH 中按 Ctrl+D 会直接断开连接并保留标签，不向远端发送 EOF。在断线页按下可关闭该页，同步时可清理范围内的断线 SSH。仅剩新建页时再按一次可关闭窗口。[#60](https://github.com/woncc/YooCli/issues/60)
- 开启批量重连后，在断线 SSH 页按 Enter 可重连当前窗口同步范围内的断线 SSH，跳过已排除的会话。在线页按 Enter 仍正常输入。断线提示随设置和同步状态更新。[#61](https://github.com/woncc/YooCli/issues/61)
- 改进退出 `top` 后的回滚，保留重绘前仍在屏幕上的输出。使用 `screen` 或 `tmux` 时可开启「备用屏幕滚轮回看」。本地历史只能保存客户端收到的内容，复用器未发来的行请从其复制模式查看。[#58](https://github.com/woncc/YooCli/issues/58)

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.16</summary>

- Scroll Quick Connect, recent connections and SSH management independently in each pane. Short panes use less padding.
- Two independent options under Settings → Sync input are off by default. With cleanup enabled, Ctrl+D disconnects a live SSH session without sending EOF or closing its tab. From a disconnected tab it closes disconnected SSH tabs in scope. Press again in an empty window to close it.
- With batch reconnect enabled, press Enter in an offline SSH tab to reconnect disconnected SSH sessions in the current sync scope. Excluded tabs are skipped. Enter in a live tab remains normal input.
- Preserve visible output across full-screen redraws. For screen or tmux, enable local scrollback in the alternate screen. Use the multiplexer's copy mode for lines it never sent to the client.

Windows x64 (MSI / ZIP) and Apple Silicon (DMG / ZIP).

</details>

## [0.8.15] - 2026-12-21

**最近连接与终端历史**

- 修复最近连接页删除记录时会误删已保存连接的问题。每次访问独立记录时间，即使同一秒内多次打开同一台主机，也能单独移除或多选移除。旧版本已经合并或删除的记录无法自动恢复。[#55](https://github.com/woncc/YooCli/issues/55)
- 最近连接默认显示 50 条，可选 100、200 或 500 条。调低显示上限仍保留最近 500 条。确认「清空历史记录」会清除全部访问记录，保留连接配置和当前会话。[#56](https://github.com/woncc/YooCli/issues/56)
- 终端普通清屏和全屏程序重绘保留已滚出的行。每个标签默认保留 2048 行，可选 512 至 100000 行。调低上限会淘汰最旧的行，明确清除已保存行的指令仍然有效。[#57](https://github.com/woncc/YooCli/issues/57)

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.15</summary>

- Removing visits from Recent connections now preserves saved profiles. Each visit has its own timestamp and can be removed independently. Previously lost entries cannot be recovered automatically.
- Show 50 visits by default or choose 100, 200, or 500. Lowering the display limit keeps up to 500 visits. Clearing history requires confirmation and includes hidden entries.
- Screen redraws preserve terminal scrollback. Each tab keeps 2,048 lines by default, with presets from 512 to 100,000. Lower limits discard the oldest lines. Explicit erase-saved-lines commands still work.

</details>

## [0.8.14] - 2026-12-21

**首页和多窗口**

- 快速连接和最近连接共用列表密度和选择方式。单击选中，双击打开，用复选框、Ctrl / ⌘ 或 Shift 多选。「取消」清空选择，红色「删除」会先列出待删除的已保存连接。内置终端和智能体不参与删除。
- 首页和搜索框可使用标签及窗口快捷键。新标签页可以从分屏拖成独立窗口，新窗口继承来源整窗的尺寸和专注模式，重新启动时恢复上次保存的模式。
- 标签栏下拉菜单按窗格位置和标签顺序列出整窗标签，可直接切换到其他窗格。

**终端和同步输入**

- 同步输入会跟随当前范围内上线的会话，保留手动排除。可在「设置 → 会话同步」隐藏窗格警示条。SSH 断线提示附带本机时间，同步期间按回车不会重连，可从标签菜单手动重连。
- 回看历史时隐藏实时光标。开启备用屏幕本地回看后，screen 和 tmux 也能拖动滚动条。终端滚动条可隐藏或选择 1×、2×、3× 宽度。
- 调整窗口或分屏时，各受影响的终端居中显示列数和行数。尺寸稳定约 650 毫秒后浮层消失，底栏更新。
- 命令补全弹出后，↑ / ↓ 继续浏览 Shell 历史。Shift+↑ / ↓ 切换候选，Tab 接受，Esc 取消。参见 [#54](https://github.com/woncc/YooCli/issues/54)。
- 修复扩窗重排后多行输出覆盖同一行的问题。参考 [MeatShell PR #662](https://github.com/yituorou/meatshell/pull/662)，隔离滚动区域重置操作，避免中断分段收到的 UTF-8 字符。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.14</summary>

- Select with one click and open with two on both home lists. Review the selected saved connections before deleting them.
- Detach new tabs, inherit window size and focus mode, and switch tabs across panes from the dropdown.
- Keyboard sync follows online sessions in scope and respects exclusions. SSH disconnects show local time. Enter cannot reconnect a session while sync is active.
- Hide the live cursor in scrollback, adjust scrollbar width, and preview grid dimensions while resizing.
- Use Shift+Up/Down for completions and plain arrows for shell history. Growing the terminal no longer leaves stale scroll margins after replay.

</details>

## [0.8.13] - 2026-12-21

**标签栏和新建标签页**

- 点击「+」或按 Ctrl+Shift+T（Mac 上按 ⌘⇧T）在当前窗格新建标签页。可以在「设置 → 快捷键」修改组合键。
- 标签过多时，点击或按住左右箭头、在标签上滚动滚轮即可浏览，当前会话保持不变。右侧下拉按钮按标签顺序列出当前窗格的会话，勾号标记当前项。原启动菜单及其四个开关已移除。
- 启动、新窗口和新标签页默认显示快速连接。可在「设置 → 侧栏 → 新建标签页」切换到最近连接，或选择普通、宽松、紧凑三种列表密度。
- 快速连接首页保留已有分组和排序，支持搜索。点击行可再次新开同一会话。勾选多项或用 Ctrl / ⌘ 点选、Shift 连选，再点击「打开所选」。管理 SSH 的批量打开也只新建标签，保留当前分屏和专注模式。

**最近连接**

- 相对时间按实际经过的时长显示。跨过午夜仍显示分钟前或小时前，满 48 小时后显示天数。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.13</summary>

- Use + or Ctrl+Shift+T (⌘⇧T on Mac) to open a new tab. Scroll overflowing tabs with the wheel or hold the arrows. The dropdown switches between open tabs in the current pane.
- Choose Quick connect or Recent connections for startup, new windows and new tabs. Quick connect supports three row densities, search, duplicate sessions and batch selection in saved order.
- Opening multiple SSH sessions preserves the current pane layout and focus mode.
- Recent connections show elapsed hours across midnight and switch to days after 48 hours.

</details>

## [0.8.12] - 2026-12-20

**终端与分屏**

- 专注模式切换标签或窗格时，立即刷新底栏的终端尺寸和光标位置。读数改变时会重绘数字所在区域。
- 切到其他应用后，当前窗格的光标保持常亮。可在「设置 → 外观 → 字体」关闭光标闪烁，聚焦时也保持常亮。
- Ctrl+Tab 和 Ctrl+Shift+Tab 先按窗格从上到下、同一排从左到右的顺序切换标签，再按创建顺序切换窗口。跳过隐藏、最小化和显示模态对话框的窗口。

**同步输入与快捷键**

- 普通模式分屏时，底栏可以直接选择「可见窗格」或「本窗全部标签」并启动同步。单窗格时可通过工具栏的会话同步按钮展开控制条。切换专注模式会保留同步范围及排除列表，目标离线或移出可见范围时仍会停止相应的同步。
- 「快捷键」已移至设置左侧一级导航。可搜索操作名称，点击按键修改，按 Esc 取消，也可单独重置或全部恢复默认。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.12</summary>

- Focus mode refreshes the terminal size and cursor position when switching tabs or panes.
- The active pane keeps a steady cursor when the window loses focus. Turn off blinking in Appearance → Fonts to keep it steady while focused too.
- Ctrl+Tab and Ctrl+Shift+Tab cycle through panes in visual order and windows in creation order. Hidden, minimized and modal windows are skipped.
- Choose visible panes or all tabs in the current window before starting synchronized input in normal mode. Switching focus mode preserves the group and exclusions.
- Search for actions and edit or reset bindings directly on the new top-level Shortcuts page in Settings.

Available for Windows x64 and Apple silicon Macs.

</details>

## [0.8.11] - 2026-12-20

**专注模式与会话启动**

- 点击标签栏的下拉箭头，可直接打开已保存的 SSH 会话。点击名称沿用原有的标签复用设置，点击旁边的「＋」在当前窗格新开连接。开启隐私遮罩后，菜单用序号代替会话名和分组。
- 在设置的「侧栏」页，可隐藏整个启动菜单，或分别选择显示 SSH、本地终端和 AI 智能体。
- 专注模式底栏用图标区分终端尺寸（列 × 行）和光标位置（行，列）。坐标从 1 开始，随当前窗格变化。窄窗口会优先保留同步输入控件。

**标签与文字**

- 标签栏高度可选标准 36 px、紧凑 30 px 和极窄 26 px。普通模式与专注模式共用设置，默认高度不变。
- 单独指定亚洲字体时，终端和设置预览按两种字体的度量对齐基线，双列亚洲字符水平居中。Windows 微软雅黑的小字号清晰度仍在跟进。

**下载** · Windows x64（MSI / ZIP）和 Apple 芯片 Mac（DMG / ZIP）。

<details>
<summary>English · YooCli v0.8.11</summary>

- Open saved SSH sessions directly from the tab bar, including in focus mode. Select a name to follow the tab reuse preference or use + to open another connection in that pane. Privacy masking replaces names and groups with numbers.
- Choose which sections to show or hide the menu entirely in Sidebar settings.
- The focus bar shows grid dimensions and the active cursor’s one-based row and column when space permits.
- Choose a 36, 30 or 26 px tab bar across all windows. The default remains 36 px.
- The terminal and preview now align custom Asian and primary fonts to a shared baseline and center double-cell Asian characters. Windows small-text clarity remains under review.

Available for Windows x64 and Apple silicon Macs.

</details>

## [0.8.10] - 2026-12-20

**多会话分屏与标签操作**

- 在「管理 SSH」中选择 2 至 4 个会话，可直接分屏打开。专注模式底栏显示当前连接和终端行列数。同步输入默认关闭，开启后默认只发给可见窗格，可单独排除会话。
- 点击左侧已打开的会话，默认切回当前窗口中的原标签。需要多开时，右键选择「新开标签页」或「新建窗口」。
- 鼠标中键可以关闭标签。在「设置 → 通用」开启运行中关闭确认后，关闭仍在执行任务的标签时会先询问。远程状态无法判断时也可能提示。
- 设置中可查看实际渲染后端。Windows 软件渲染新增小字号对比度选项，默认关闭，重启后生效。

**下载** · Windows x64 提供 MSI 和 ZIP，Apple 芯片 Mac 提供 DMG 和 ZIP。Intel Mac 用户可继续使用 [v0.8.9](https://github.com/woncc/YooCli/releases/tag/v0.8.9)。

<details>
<summary>English · YooCli v0.8.10</summary>

- Select two to four SSH sessions to open them in split panes. The focus bar shows the active connection and grid size. Input broadcast is off by default and initially targets visible panes only.
- Clicking an open session now focuses its tab in the current window. Right-click to open another tab or window.
- Middle-click to close a tab. Enable busy-tab confirmation in General settings to be prompted before closing a running task. Unknown remote states may also trigger a prompt.
- Settings now show the active renderer. Windows users can opt into stronger small-text contrast with software rendering after a restart.

Downloads are available for Windows x64 and Apple silicon Macs. Intel Mac users can keep using [v0.8.9](https://github.com/woncc/YooCli/releases/tag/v0.8.9).

</details>

## [0.8.9] - 2026-12-20

**首个公开版本** · [下载 YooCli v0.8.9](https://github.com/woncc/YooCli/releases/tag/v0.8.9)

**SSH 会话与文件**

- 可将会话拖入分组，在「管理 SSH」中多选主机，或从分组菜单一次打开整组连接。新建 SSH 会话时，用户名留空会以 `root` 登录。
- SSH 断开后仍可阅读终端输出，重连时保留滚动历史。使用 `screen` 或 `tmux` 时，可选择用滚轮回看本地历史。
- 可单独关闭 SFTP，保持 SSH 连接。启用目录跟随后，在支持的 Shell 中执行 `cd`，文件面板会切换到同一目录。在文件列表中按 `Backspace` 可返回上级目录。
- 工具栏的眼睛按钮可隐藏 SSH 身份信息。导出连接和通过 WebDAV 同步时，可用独立的文件口令加密整份连接文件。

**服务器监控**

- 每个已连接的 SSH 标签页独立采样。切换标签或窗口失去焦点时，采样继续。断线后隐藏对应的服务器指标。
- 网络流量图每秒采样，保留最近十分钟的数据。可见时间范围随侧栏宽度调整，纵轴随流量变化。
- 侧栏显示一分钟平均负载。进程列表支持按列排序，内存列显示常驻内存用量（RSS）。

**界面与终端**

- 齿轮直接打开分类设置，扳手菜单集中提供连接导入和导出。专注模式可临时收起面板，给终端腾出空间。
- 在「设置 → 外观 → 字体」中可单独调整界面字体和基准字号。地址、权限和数值列可使用等宽字体。
- 终端主字体和亚洲字体可分别选择。亚洲文字的字号和字重可独立设置。四边留白、行距和字符间距支持预览和重置，改动同步到已打开的窗口。
- 可分别设置关闭到托盘和退出前确认。恢复窗口时会检查当前显示器范围，避免窗口落在屏幕外。

**Windows 修复**

- 修复按住 `Shift+Insert` 时重复粘贴的问题。调整系统字体匹配和小字号渲染，在缺少粗体字形时合成粗体。
- 修正 MSI 安装器的系统版本判断，避免误拦截受支持的 Windows 系统。

<details>
<summary>English · YooCli v0.8.9</summary>

**SSH sessions and files**

- Drag sessions between groups, select multiple hosts in **Manage SSH**, or open a whole group at once. New SSH sessions use `root` when the username is blank.
- Read terminal output after a disconnect and keep scrollback across reconnects. Optionally use the mouse wheel to browse local history in `screen` and `tmux`.
- Turn off SFTP without disconnecting SSH. The file panel can follow `cd` in supported shells. Press `Backspace` in the file list to go up one directory.
- Hide SSH identity details with the eye icon. Use a separate passphrase to encrypt the entire connection file for export or WebDAV sync.

**Server monitoring**

- Each SSH tab keeps collecting metrics while in the background, even when the window loses focus. Server metrics disappear on disconnect.
- Network charts retain ten minutes of samples at one-second intervals. The time range adjusts to the sidebar width and the vertical scale follows traffic.
- The sidebar shows the one-minute load average. Sort the process list by column and check resident memory usage (RSS).

**Interface and terminal**

- The gear opens categorized settings. The wrench groups connection imports and exports. Focus mode hides panels to give the terminal more room.
- Choose an interface font and base size independently of the terminal. Use a monospace font for addresses, permissions, and numbers.
- Select separate main and CJK fonts, with independent CJK size and weight. Preview or reset line spacing, character spacing, and padding on each edge. Changes apply across open windows.
- Configure close-to-tray behavior and exit confirmation separately. Restored windows stay within the available display area.

**Windows fixes**

- Holding `Shift+Insert` no longer repeats a paste. Updated font matching and small-text rendering, with synthetic bold when a bold face is unavailable.
- Fixed the MSI version check that could reject supported Windows systems.

</details>
