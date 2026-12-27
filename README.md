# traffic-calc · 视频流量公式一键分析工具

基于实证论文《创作平台流量生成机制的实证检验与公式推导研究》推导出的 **M3b 固定效应模型**（$N=360, R^2=0.9307$, Group CV $R^2=0.8988$），使用 Rust + Axum + `rust-embed` 构建的单二进制本地分析工具。

## 功能特点

- **一键粘贴分析**：支持 Bilibili 完整链接、`b23.tv` 短链、纯 `BV` 号 / `av` 号、完整分享文案，以及 YouTube（`watch?v=` / `youtu.be/` / `shorts/`）。
- **可选展示计算过程**：界面内置“展示详细计算过程”开关，展开 Step 1–5 数学推导与各因子 $\beta_j x_j$ 正负贡献可视化条形图。
- **表现诊断与互动体检**：自动对比真实播放量 vs 公式预测值（倍率与残差），并诊断点赞率、投币率、收藏率、评论率、转发率。
- **What-If 参数微调**：可手动修改平台、赛道、粉丝数、垂直纯正度 $\rho$、制作层级 `isPositiveTier`、时长、出圈门控 ($V=1$)、联合投稿 ($C_{\text{collab}} \approx 4.8\times$)，毫秒级本地重算。
- **跨体裁支持**：抖音 / 小红书 / TikTok 链接受未登录风控限制，会自动识别并切换到带平台 $U_p$ 基准的手动参数模拟模式。

## 使用方式

### 1. 双击启动 WebUI（推荐）
直接运行编译好的单文件：
```powershell
d:\Qntx\营销\tools\traffic-calc\target\release\traffic-calc.exe
```
默认优先监听 `http://127.0.0.1:3847`（占用则自动切换空闲端口）并自动打开默认浏览器。

常用启动参数：
- `--port <PORT>`：指定端口
- `--no-open`：不自动打开浏览器

### 2. 命令行一键分析（CLI）
```powershell
.\target\release\traffic-calc.exe --cli "https://www.bilibili.com/video/BV1yUSEYdEc9" --steps
```
- `--steps`：在终端展开 Step 1–5 分步计算过程。

## 构建说明
需安装 Rust 工具链与 Visual Studio MSVC C++ 生成工具：
```powershell
cargo test --offline
cargo build --release --offline
```
