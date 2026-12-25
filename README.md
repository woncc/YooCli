<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/YooCli-dark.svg">
    <img src="./assets/YooCli.svg" width="248" alt="YooCli">
  </picture>
</p>

<p align="center">
  <strong>多主机 SSH 终端 · 分屏同步输入 · 服务器监控 · SFTP 文件管理</strong>
</p>

<p align="center">
  简体中文 · <a href="./README.en.md">English</a> ·
  <a href="https://github.com/woncc/YooCli/releases/latest">下载最新版</a> ·
  <a href="https://github.com/woncc/YooCli/issues">反馈问题</a>
</p>

四台 API 服务器，哪一台响应最慢？在 **YooCli** 的一个窗口里保留快速连接首页，另一个窗口左右分屏，对照同一时刻的请求日志。图中同一搜索接口在 API 02 上耗时 37 ms，在 API 03 上耗时 960 ms。

[下载 Windows x64 或 macOS ARM64 版](https://github.com/woncc/YooCli/releases/latest) · [查看 v0.8.19 更新](https://github.com/woncc/YooCli/releases/tag/v0.8.19) · [完整更新日志](./CHANGELOG.md)

![YooCli 双窗口，后方是快速连接首页，前方左右分屏对照 API 03 和 API 02 的请求耗时](./docs/screenshots/windows-zh.png)

## 最近更新 · 从打开会话到定位问题

| 想做什么 | 在 YooCli 里怎么做 |
| --- | --- |
| 一次打开一组主机 | 点击 **＋**，在快速连接或最近连接中单击选中、双击打开。勾选多行后点 **打开所选**，现有分屏保持不变。 |
| 在不同窗格之间切换 | 点任意标签栏的 **⌄** 查看整窗标签，直接跳到目标窗格。把标签拖出窗口，新窗口沿用原整窗的尺寸和专注模式。 |
| 在多台主机上对照结果 | 同步输入可选 **可见窗格** 或 **本窗全部标签**。需要单独处理的节点可以排除。SSH 断线会显示本机时间，同步期间默认不自动重连。可在「设置 → 同步输入」分别开启断线页按 Enter 批量重连和 Ctrl+D 清理。在线时 Ctrl+D 交给远端程序处理，同步时发给范围内所有在线终端。清理开关只影响断线 SSH 和空窗口。 |
| 同步粘贴和补全 | 在终端粘贴文本或接受补全，范围内的在线终端会同步收到内容。多行确认期间目标变化会取消本次粘贴。图片和文件仅在同时开启「文件上传同步」时镜像到组内其他可用的 SFTP 会话。 |
| 复制整行 | 在本地或 SSH 终端左键三击，自动复制整行并保留高亮。长行自动折行处不会插入换行。远端程序接管鼠标时，按住 Shift 三击。 |
| 找回刚才的输出 | 开启 **备用屏幕滚轮回看** 后，在 `screen` 和 `tmux` 中也可用滚轮或滚动条回看。回看时隐藏实时光标，滚动条可隐藏或设为 1×、2×、3×。 |
| 把终端调到指定行列数 | 拖动窗口边缘或分屏分隔条，终端中央实时显示列数 × 行数，例如 `120×40`。松手稍停，浮层消失，底栏更新。 |

> **同步输入前请核对目标。** 同步开启期间，所选范围内新上线的会话会自动加入，手动排除的会话保持排除。「本窗全部标签」包含后台标签。可在 **设置 → 同步输入** 隐藏窗格警示条，工具栏和底栏仍会显示同步状态。

## 下载与安装

在 [最新发布页](https://github.com/woncc/YooCli/releases/latest) 的 **Assets** 中按文件名后缀选择。

| 平台 | 安装包 | ZIP 版 |
| --- | --- | --- |
| Windows x64 | 运行 `windows-x86_64.msi` | 完整解压 `windows-x86_64.zip`，打开 `yoocli.exe`。 |
| Mac（Apple 芯片） | 打开 `macos-aarch64.dmg`，将 YooCli 拖入「应用程序」。 | 解压 `macos-aarch64.zip`，将 `YooCli.app` 移入「应用程序」。 |

### macOS 首次打开与临时签名

发布包已做 **临时签名（ad hoc）**，通常无需自己签名。当前版本未经 Apple 公证，临时签名也无法证明开发者身份。

1. 在「应用程序」中双击 **YooCli**。如果正常启动，安装就完成了。
2. 如果 macOS 提示无法验证开发者，请先确认安装包来自上面的 YooCli 发布页，且你信任该版本。
3. 尝试打开后，在一小时内进入 **系统设置 → 隐私与安全性**，找到 YooCli 的拦截提示，点 **仍要打开** 并按系统提示确认。参见 [Apple 首次打开指南](https://support.apple.com/zh-cn/guide/mac-help/mh40616/mac)。

如果系统提示应用已损坏或包含恶意软件，请停止操作，重新核对下载来源和文件完整性。不要用重新签名来消除这类警告。

<details>
<summary>进阶用法 · 检查签名，或为自己构建的 YooCli.app 临时签名</summary>

打开「终端」，检查已安装应用的签名类型和完整性。发布版应显示 `Signature=adhoc`，验证成功时会显示 `valid on disk`。

```bash
codesign -dv --verbose=4 "/Applications/YooCli.app"
codesign --verify --deep --strict --verbose=2 "/Applications/YooCli.app"
```

如果你自行构建了应用，先退出 YooCli，在终端进入包含 `YooCli.app` 的可写目录。以下命令会替换该副本的现有签名，再验证结果。请保留原始发布包。

```bash
codesign --force --deep --sign - "./YooCli.app"
codesign --verify --deep --strict --verbose=2 "./YooCli.app"
```

</details>

## 一套连接，两种打开方式

在 **快速连接** 中新建会话，填写主机、端口和用户名，选择密码或私钥登录。把会话拖到生产、预发布、研发等分组，按常用顺序排列。

- **侧栏** 默认优先切回已打开的会话。想给同一台主机再开一个终端，可在 **新标签页** 双击它。
- **首页** 可按名称或主机地址搜索。按住 Ctrl（Mac 用 ⌘）点选多行，按 Shift 连选。**取消** 清空选择，快速连接中的 **删除** 会先列出待删除的已保存连接，确认后才会删除配置。
- **最近连接** 按每次打开的时间排列，可显示最近 50、100、200 或 500 条。**移除记录** 只影响所选记录。**清空历史记录** 经确认会清除全部记录，包括当前未显示的部分。两者都会保留已保存的连接。
- 在 **设置 → 侧栏 → 新建标签页** 选择快速连接或最近连接作为首页。启动、新窗口和新标签页共用此设置，列表密度可选宽松、普通或紧凑。

![快速连接首页按环境列出连接，已勾选四个 API 节点，可点击右上角的打开所选](./docs/screenshots/sessions-zh.png)

## 专注模式下对照四台主机

打开四个会话后，按 `Ctrl+Alt+Z`（Mac 用 `⌥⌘Z`）收起侧栏，再点左下角的 **2×2**。对照同一行的请求耗时，就能看到右下角 API 03 的多条慢请求。

![专注模式下的四个终端，右下角 API 03 的示例日志以黄色标出较慢的请求](./docs/screenshots/focus-zh.png)

### 同步输入一次，检查四个窗格

在右下角选择 **可见窗格**，点击 **同步输入**。确认四个目标窗格上方都出现红色提示条，再输入 `uptime`。要单独排查 API 03，先点 **停止**，再切到它的终端。

![四个可见窗格同时显示 uptime，红色提示条提供排除和停止按钮](./docs/screenshots/terminal-zh.png)

*截图来自 macOS 版 YooCli v0.8.14。主机、账号、地址和日志均为演示数据。*

## 常用快捷键

| 操作 | Windows | macOS |
| --- | --- | --- |
| 新建标签页 | `Ctrl+Shift+T` | `⌘⇧T` |
| 下一个 / 上一个标签，可跨窗格和窗口 | `Ctrl+Tab` / `Ctrl+Shift+Tab` | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| 切换专注模式 | `Ctrl+Alt+Z` | `⌥⌘Z` |

上述组合键可在 **设置 → 快捷键** 修改。命令补全弹出时，**↑ / ↓** 继续浏览 Shell 历史，**Shift+↑ / ↓** 切换候选，**Tab** 接受，**Esc** 取消。

## 文件与监控

连接中的 SSH 会话会在后台继续采样，切回标签可查看最近十分钟的网络流量。启用目录跟随后，在支持的 Shell 中执行 `cd`，SFTP 面板会进入同一目录。分享屏幕前，点击工具栏的眼睛图标可隐藏 SSH 身份信息。

## 调整字体与留白

打开 **设置 → 外观 → 字体**，分别调整界面和终端。菜单、按钮可以使用系统字体，地址、权限和数值列可以单独使用等宽字体。

终端支持分别选择主字体和亚洲字体。中日韩文字的字号和字重可跟随主字体，也可以独立设置。行距、字符间距和四边留白都能预览，每一边都能单独设置，选「自动」沿用默认值，填 0 可取消该边留白。右侧会为可见的滚动条预留空间。

---

YooCli 使用 Rust 和 Slint 开发，采用 MIT 或 Apache-2.0 双许可。参见[第三方声明](./THIRD_PARTY_NOTICES.md)。
