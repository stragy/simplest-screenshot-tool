# SnapFlow · 截图工具

一个用 **Rust + Tauri 2** 编写的 Windows 桌面截图工具，支持**区域截图**和**滚动截图（长截图）**。
前端使用原生 HTML/CSS/JS（无需打包器），后端所有截图、拼接、剪贴板操作都在 Rust 里完成。

![icon](src-tauri/icons/128x128.png)

> **下载**：最新 Windows 版见 [Releases](https://github.com/stragy/simplest-screenshot-tool/releases/latest)（`SnapFlow.exe`，绿色单文件，需要 WebView2）。

## 功能

- **区域截图**：全屏冻结画面 → 拖拽框选 → 可拖动、可拖拽 8 个手柄微调 → 放大镜 + 像素坐标 → 保存 / 复制到剪贴板。
- **滚动截图**：框选页面区域后自动滚动鼠标滚轮、逐帧截图，再用「行签名 + 逐像素校验」的重叠检测算法拼接成一张长图。
  - 自动识别页面滚到底部（相邻帧完全一致）后停止；
  - 支持设置滚动格数、渲染等待时间、最大帧数、吸顶高度（固定导航栏）；
  - 支持 `Ctrl+Shift+X` 随时结束；有空间时会在屏幕角落显示悬浮进度窗。
- **全屏截图**：把所有显示器拼成一张完整桌面截图。
- **多显示器 / 高 DPI**：每个显示器单独开选区窗口，按 `devicePixelRatio` 精确换算物理像素，150% / 200% 缩放下选区不会偏移。
- **输出**：自动保存到「图片/ScreenshotTool」并复制到剪贴板（可关闭），结果显示窗口中可再次复制或定位文件。
- **全局快捷键**：`Ctrl+Shift+A` 区域截图、`Ctrl+Shift+S` 滚动截图、`Ctrl+Shift+X` 停止滚动。

## 环境要求

| 依赖 | 说明 |
| --- | --- |
| Windows 10 / 11 | 滚动截图使用 Win32 滚轮注入，目前仅 Windows 支持 |
| [Rust](https://rustup.rs/) | stable 工具链（`x86_64-pc-windows-msvc` 或 `-gnu` 均可） |
| WebView2 Runtime | Windows 10/11 一般已自带 |
| Tauri CLI | 二选一：`cargo install tauri-cli --version "^2"` 或 `npm i -D @tauri-apps/cli` |

## 运行 / 构建

```bash
# 开发模式（带热重载）
cargo tauri dev

# 打包安装包（NSIS）
cargo tauri build

# 或者只用 cargo（不生成安装包）
cd src-tauri && cargo build --release
```

> 首次编译会下载并构建 Tauri / xcap 等依赖，耗时几分钟属正常现象。
> 产物位于 `src-tauri/target/release/`（可执行文件）与 `src-tauri/target/release/bundle/`（安装包）。

> **Windows 工具链建议用 MSVC**（`rustup default stable-x86_64-pc-windows-msvc`）。
> 如果使用 GNU 工具链且项目路径里有中文（例如 `G:\products\截图工具`），MinGW 的 `ld` / `windres`
> 无法处理非 ASCII 路径，需要把构建目录换到纯英文路径。可以直接用仓库自带脚本，它会自动选择：
>
> ```powershell
> .\scripts\build.ps1            # cargo build --release
> .\scripts\build.ps1 tauri build
> ```
>
> 或者手动设置：
>
> ```powershell
> $env:CARGO_TARGET_DIR = "G:\build\snapflow-target"
> ```

## 使用说明

1. 打开程序，点击「区域截图」或按 `Ctrl+Shift+A`；
2. 屏幕会出现冻结画面，拖动鼠标框选，`Enter` 确认、`Esc` 取消、`Ctrl+A` 全屏；
3. 滚动截图时，把选区框在**页面内容区域**（不要包含固定侧边栏），确认后程序会自动滚动并拼接；
4. 完成后弹出结果窗口，可复制或打开所在文件夹。

### 滚动截图小技巧

- 页面滚动太快、拼接出现断档时，调小「每次滚动格数」或调大「间隔」；
- 顶部有固定导航栏时，把「吸顶高度」设成导航栏高度（物理像素），算法会忽略这段区域；
- 拼接结果会自动限制在 30000px 高度以内。

## 项目结构

```
截图工具/
├─ src/                     # 前端（无需打包）
│  ├─ index.html / app.js   # 主窗口：触发截图 + 设置
│  ├─ overlay.html/.js/.css # 选区覆盖层（冻结画面 + 拖拽选区 + 放大镜）
│  ├─ result.html / .js     # 结果预览窗口
│  ├─ hud.html / .js        # 滚动截图悬浮进度窗
│  └─ app.css
├─ src-tauri/
│  ├─ src/
│  │  ├─ main.rs            # 入口 / 命令注册
│  │  ├─ commands.rs        # 截图流程、窗口管理、设置、快捷键
│  │  ├─ capture.rs         # 屏幕捕获（xcap）+ 裁剪 / 虚拟桌面拼接
│  │  ├─ stitch.rs          # 滚动截图拼接算法（含单元测试）
│  │  ├─ scroll.rs          # 自动滚动 + 逐帧采集 + 保存
│  │  ├─ settings.rs        # 设置持久化
│  │  ├─ state.rs           # 共享状态与数据结构
│  │  └─ util.rs            # Win32 调用 / 保存 / 剪贴板
│  ├─ tauri.conf.json
│  └─ capabilities/default.json
├─ scripts/gen-icons.mjs    # 纯 JS 生成 PNG/ICO 图标（node scripts/gen-icons.mjs）
├─ scripts/build.ps1        # 中文路径 / GNU 工具链下的构建脚本
└─ README.md
```

## 实现要点

- **静态截图**：`xcap` 枚举显示器并抓取整屏，写入临时 PNG，冻结画面交给前端做选区，确认后从内存中的原图裁剪，不会二次截屏（避免闪烁）。
- **拼接算法**（`stitch.rs`）：
  1. 计算每行的亮度签名，在 `1..h-min_overlap` 里找出误差最小的若干候选偏移量；
  2. 对候选偏移量做逐像素校验（均值差 + 大差异像素占比），剔除误匹配；
  3. 在误差接近的候选里取最大偏移量，避免拼出重复横带；
  4. 按偏移量把每帧新增的底部区域贴到大图上。
- **滚动注入**：`SetCursorPos` + `mouse_event(MOUSEEVENTF_WHEEL)`，逐格发送（每格 120 delta，间隔 28ms），更接近真实滚轮、兼容平滑滚动。
- **DPI**：启动时调用 `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)`，确保截图像素与窗口坐标一致。

## 测试

```bash
cd src-tauri
cargo test
```

`stitch.rs` 内置两个不依赖屏幕的单元测试：偏移量检测 + 长图还原校验。

## 已知限制

- 滚动截图目前仅支持 Windows（滚轮注入为 Win32 API）；
- 选区只能落在单个显示器内（跨屏选择未实现）；
- 带视差滚动 / 懒加载动画的页面，拼接结果可能有偏差；
- 如果页面使用「滚动容器」而不是整页滚动，请把选区框在那个容器内。

## 许可证

[MIT](LICENSE) © 2026 stragy
