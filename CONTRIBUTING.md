# 参与项目

## 反馈显示问题

在 [Issues](https://github.com/dearjnana/display-resolution-restore/issues) 搜索显示器型号或错误信息。新建反馈时，请说明 Windows 版本、显卡及驱动版本、屏幕型号和连接方式，以及使用扩展还是复制模式。列出试用前后的分辨率、预期结果和实际表现。截图可以只截工具窗口。

## 提交修改

从 main 创建分支，每个拉取请求解决一个问题。在 Windows 上运行以下命令，再在拉取请求中说明修改原因、验证步骤和实际使用的硬件。

```powershell
cargo fmt --check
cargo build --release --locked
```

修改显示配置逻辑时，请说明覆盖了哪些情形，例如仅调整一台屏幕、多个显示组、主动还原或等待倒计时结束；标明尚未实测的组合。
