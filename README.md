<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/YooCli-dark.svg">
    <img src="./assets/YooCli.svg" width="248" alt="YooCli">
  </picture>
</p>

<p align="center">
  <strong>适用于 Windows 和 macOS 的 SSH 终端与 SFTP 客户端</strong>
</p>

<p align="center">
  简体中文 · <a href="./README.en.md">English</a> ·
  <a href="https://github.com/woncc/YooCli/releases/latest">下载最新版</a> ·
  <a href="https://github.com/woncc/YooCli/issues">反馈问题</a>
</p>

在 YooCli 里，终端、服务器监控和远程文件共用一个窗口。排查服务异常时，可以一边看日志，一边对照左侧的 CPU 占用、内存用量和网络曲线，再从下方的 SFTP 面板下载配置文件。

![YooCli 深色界面，左侧显示服务器负载和网络流量，右侧是 SSH 终端和 SFTP 目录树](./docs/screenshots/terminal-zh.png)

## 下载与安装

前往 [Releases](https://github.com/woncc/YooCli/releases/latest)，按系统和处理器选择安装包。

| 系统 | 文件名后缀 | 安装方式 |
| --- | --- | --- |
| Windows x64 | `windows-x86_64.msi` | 运行安装程序。免安装可选 ZIP，完整解压后打开 `yoocli.exe`。 |
| Mac（Apple 芯片） | `macos-aarch64.dmg` | 打开磁盘映像，将 YooCli 拖入「应用程序」。 |
| Mac（Intel 处理器） | `macos-x86_64.dmg` | 打开磁盘映像，将 YooCli 拖入「应用程序」。 |

macOS 版也提供 ZIP。当前版本采用临时签名，未经 Apple 公证。

## 按环境管理连接

在「快速连接」中选择 **新建会话**，填写主机、端口和用户名，选择密码或私钥登录。保存后可按名称或主机地址搜索，单击会话即可连接。

把会话拖到对应分组，就能分开管理生产、预发布和研发环境。要同时查看多台服务器，可在 **管理 SSH** 中多选，也可以从分组菜单打开整组 SSH。

![浅色模式下的快速连接页，按环境列出会话名称、主机地址、端口和用户名](./docs/screenshots/sessions-zh.png)

## 在多个会话间工作

- **对照日志。** 用标签页和分屏同时查看多个终端。切换标签后，其他已连接的 SSH 会话仍会采样，回到原标签可查看最近十分钟的网络流量。
- **定位文件。** 启用目录跟随后，在支持的 Shell 中执行 `cd`，SFTP 面板会进入同一目录。也可以单独关闭 SFTP，保留 SSH 终端。
- **保留上下文。** 断线后可以继续阅读已有输出，重连时保留滚动历史。分享屏幕时，可用顶部的眼睛图标隐藏 SSH 身份信息。

## 调整字体与留白

打开 **设置 → 外观 → 字体**，分别调整界面和终端。菜单、按钮可以使用系统字体，地址、权限和数值列可以单独使用等宽字体。

终端支持分别选择主字体和亚洲字体。中日韩文字的字号和字重可跟随主字体，也可以独立设置。行距、字符间距和四边留白都能预览，每一边都能单独设置，选「自动」沿用默认值，填 0 则取消该边留白。

![字体设置页，展示界面预览、数据列字体、终端主字体、行距和亚洲字体](./docs/screenshots/fonts-zh.png)

以上截图来自 macOS 版 YooCli v0.8.9。主机、命令输出、文件和监控数据均为演示内容。

---

YooCli 使用 Rust 和 Slint 开发，采用 MIT 或 Apache-2.0 双许可。参见[第三方声明](./THIRD_PARTY_NOTICES.md)。
