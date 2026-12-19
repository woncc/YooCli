# YooCli 更新日志 · Changelog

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
