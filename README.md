# 显示器分辨率恢复工具

这个小工具起于一次拔掉 DP 显示欺骗器后的故障。Windows 仍然输出 3840 × 2160，而接着的超宽屏首选分辨率是 3440 × 1440。桌面被横向拉伸，图标看起来扁了。切回显示器的首选分辨率后，画面恢复了正常比例。

工具把每台屏幕的当前分辨率和首选分辨率并排列出，方便找到需要调整的那一台。扩展桌面可以逐屏选择，复制模式下共享同一画面的屏幕按组调整。

## 使用方法

1. 在 Windows 上下载并运行 [分辨率恢复.exe](https://github.com/dearjnana/display-resolution-restore/raw/refs/heads/main/分辨率恢复.exe)。
2. 勾选画面异常的屏幕，检查目标分辨率。工具会优先选择显示器报告且驱动支持的首选分辨率，也可以从列表中手动选择。
3. 点击「试用所选分辨率」。画面正常就点「保留设置」。如果画面变黑或比例仍有问题，等待 15 秒，工具会尝试恢复试用前的配置。

## 源码与编译

项目使用 Rust 编写。[src/main.rs](src/main.rs) 实现 egui 界面、试用倒计时和保留设置的交互。[src/display.rs](src/display.rs) 通过 Windows 显示配置 API 枚举屏幕、读取显示模式并应用分辨率。

在安装了 Rust 工具链的 Windows 上，从仓库根目录运行：

```powershell
cargo build --release --locked
```

编译产物为 `target/release/display-restore.exe`。