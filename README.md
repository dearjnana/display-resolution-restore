# 显示器分辨率恢复工具

查看每台显示器的当前分辨率和首选分辨率，选择需要修复的屏幕，预览效果后再保存。

**[下载 Windows x64 便携版](https://github.com/dearjnana/display-resolution-restore/releases/latest/download/display-restore-windows-x64.exe)** · [发行说明与 SHA-256](https://github.com/dearjnana/display-resolution-restore/releases/latest) · [反馈问题](https://github.com/dearjnana/display-resolution-restore/issues/new/choose)

## 为什么做这个工具

这个小工具起于一次拔掉 DP 显示欺骗器后的故障。Windows 仍然输出 3840 × 2160，而接着的超宽屏首选分辨率是 3440 × 1440。桌面被横向拉伸，图标看起来扁了。切回显示器的首选分辨率后，画面恢复了正常比例。

工具把每台屏幕的当前分辨率和首选分辨率并排列出，方便找到需要调整的那一台。扩展桌面可以逐屏选择，复制模式下共享同一画面的屏幕按组调整。

## 使用方法

1. 在 Windows 上下载并运行 [display-restore-windows-x64.exe](https://github.com/dearjnana/display-resolution-restore/releases/latest/download/display-restore-windows-x64.exe)。
2. 单屏分辨率异常时，工具会自动勾选屏幕并选好驱动支持的首选分辨率。连接多台屏幕时，勾选要修复的屏幕。也可以从「目标分辨率」列表手动选择。
3. 点击「试用首选分辨率」或「试用所选分辨率」。画面正常时，在 15 秒内点「保留设置」。点「撤销试用」或等倒计时结束，工具会尝试恢复试用前的配置。

## 常见问题

**插拔显示器后列表没有更新怎么办？** 点击「刷新」重新读取当前连接。扩展模式可以逐屏设置；复制模式下，同一显示组共享桌面分辨率。

**首选分辨率显示「未知」怎么办？** 对照显示器型号的原生分辨率，从「目标分辨率」列表手动选择。列表取自显卡驱动提供的显示模式。

**为什么桌面已经是首选分辨率，画面却仍然变形？** 显卡送到显示器的信号分辨率可能与桌面不同。工具在两者不一致时显示「输出信号」。单屏恢复首选分辨率时，工具会检查桌面与可读取的输出信号，并在驱动未正确切换时尝试备用方式。

**哪些设备经过验证？** 在 Radeon RX 6900 XT 搭配 XR343CK P 的 Windows 电脑上，已实测把 3840 × 2160 恢复到 3440 × 1440、60 Hz，并核对了桌面、实际输出信号和保存的设置。多屏同时切换及倒计时结束后的自动撤销仍待实机验证。

## 源码与编译

项目使用 Rust 编写。[src/main.rs](src/main.rs) 实现 egui 界面、试用倒计时和保留设置的交互。[src/display.rs](src/display.rs) 通过 Windows 显示配置 API 枚举屏幕、读取显示模式并应用分辨率。

在安装了 Rust 工具链的 Windows 上，从仓库根目录运行：

```powershell
cargo build --release --locked
```

编译产物为 `target/release/display-restore.exe`。

## 贡献与许可

欢迎提交显示器兼容性反馈、文档修正和代码改进。提交前可阅读[贡献说明](CONTRIBUTING.md)，历次发布记录见[更新日志](CHANGELOG.md)。

项目原创代码采用 [Zero-Clause BSD（0BSD）](LICENSE)。你可以使用、修改、商用和再发布。第三方依赖遵循各自的许可证。
