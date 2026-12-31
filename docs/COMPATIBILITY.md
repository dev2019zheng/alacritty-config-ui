# Alacritty 最新版本兼容性审查与批准范围

日期：2026-12-31 UTC · 状态：Approved / PRD v1.3 保留 v1.1/v1.2 的兼容范围，并新增 Doctor、自动明暗主题及 Profiles。本文记录上游版本依据，不代表应用已经适配通过；功能验收以 [ACCEPTANCE.md](ACCEPTANCE.md) 为准。

## 1. 版本目标

- 最新正式版：Alacritty **0.17.0**（2026-04-06）。GitHub Releases/latest 指向该版本。0.18.0-dev 尚非正式发行，不作为发布验收基线。
- 0.17.0 为主验收目标；0.16.1、0.15.1 为回归测试版本。应用启动探测实际安装的 binary 与版本；当未安装、IPC 不可用、版本未知、平台不支持时给出明确状态，保留用户原值，不偷偷写入不兼容选项。
- v0.2.2 的现有字段仍属于 0.17.0 的配置规范，v1.2 已补足批准的字段模型，实际 0.17.0 Linux GUI/IPC 烟测通过；未完成全功能多平台原生验收，不可称完整兼容。
- 当前仓库 Cargo.lock 已包含 `toml 1.1.2+spec-1.1.0`、`toml_edit 0.25.11+spec-1.1.0`；默认配置查找已有 `/etc/alacritty/alacritty.toml` 及相关测试。后续重点是确保读取/编辑/写回的完整性，并运行测试，不重复制造已存在的功能。

## 2. 正式版本差异与对应工作

| ID | 版本/能力 | 对现有应用影响与建议 | 验收 |
|---|---|---|---|
| V01 | 0.17 · TOML 1.1 | 支持新版合法语法；当前 save.rs 的 ensure_table/ensure_subtable 对非普通 table 可能整体替换，需保留合法 inline table、注释、未知字段、键值与 import 顺序。旧版目标不能主动输出其不支持的语法。 | 以 TOML 1.1 多行 inline table、尾逗号等 fixture 往返测试；实际 0.17 加载；旧版兼容输出测试。 |
| V02 | 0.17 · `mouse.bindings` 支持 `WheelUp` / `WheelDown` | 在 Terminal 的快捷键与鼠标分组新增事件类型；旧版本禁选新增事件，不删已有配置。 | 真实 0.17 鼠标事件、修饰键和动作触发；旧版版本门槛。 |
| V03 | 0.17 · Wayland 的 `window.resize_increments` | Window 添加按字符格缩放开关；macOS/X11 原有支持，Wayland 从 0.17 扩展。 | 分平台验证，非支持平台保留值并提示。 |
| V04 | 0.16 · IPC `alacritty msg get-config` | Configuration 增加只读「读取运行中配置」，对比文件草稿和实际有效配置。Unix 支持、可用 socket 与窗口 id 时启用。不可把返回输出写进 TOML 取代用户文件。 | 独立真实 Alacritty 窗口；正确识别 socket、目标窗口、IPC 不可用。0.17 的 IPC 返回不能视为完整键鼠配置：0.18-dev changelog 仍记录相关缺失修复。 |
| V05 | 0.16 · 系统配置 fallback | 当前已有 /etc 路径发现；继续验证优先级、权限错误、不可写时显式复制至用户位置，无授权不覆盖系统文件。 | 现有单元测试与真实临时目录 fixture。 |
| V06 | 0.16 · Vi 动作及 Unicode 17；0.17 · 内建块状字符 | 快捷键编辑器可增加已支持的 Vi 动作；预览字体样例增加块状字符和 Unicode 示例。不是用户设置的 IME/触屏内部修复不硬加开关。 | 原生字体/Vi 实际验证。 |
| V07 | 0.15 · `window.level` | 增加 Normal/AlwaysOnTop。当前模型只有 opacity 等参数，缺少窗口层级。 | 原生窗口置顶验证，不在 Web 原型假装系统效果。 |

## 3. 补足现有规范中实用且尚未覆盖的字段（并非全是 0.17 新增）

已确认保留六页导航，复杂设置放折叠分组，避免界面拥挤。

| 页面 | 本次批准加入（P0） | 明确暂缓（需另行批准，不设占位） |
|---|---|---|
| Window | dimensions、startup_mode、level、resize_increments、title | position、decorations_theme_variant、class（保留原值，暂不提供编辑控件） |
| Font | offset.x/y（字距/行距）、glyph_offset.x/y（字形偏移） | 更多系统字形测试场景 |
| Terminal | cursor.blink_interval、blink_timeout、mouse.hide_when_typing；可编辑键盘/鼠标绑定表（含 0.17+ 鼠标滚轮和受支持 Vi 动作） | hints、bell、shell、OSC 52 剪贴板模式；不编辑/执行外部 command，已有 command 或复杂/未知绑定保留 |
| Colors | colors.dim、transparent_background_colors、vi_mode_cursor、colors.search | hints、line_indicator、footer_bar、indexed_colors |
| Configuration | 版本检测、原生 IPC 只读对比、系统配置优先级及安全写入、配置格式回归 | general.working_directory、ipc_socket、env；保持未知字段原样 |

V01–V07 全部纳入本次批准范围；上表暂缓项仅作为后续扩展候选，不设占位或削弱本次门槛。P0 都必须完成 Rust 模型、前端组件、草稿、回写、再次读取和原生验证；无占位。对版本和平台限定提供明确 UI 提示。已有字段只有 `cursor.vi_mode_style = "None"` 或独立样式；在官方规范中 None/未设即跟随主光标，PRD v1.2 继承的 UI 只提供「跟随 / 独立」，不再将 Follow 与 None 当成两种不同原生行为。

## 4. 版本化验收

1. 矩阵：0.17.0（主要验收）、0.16.1、0.15.1（回归）；macOS、Windows、Linux X11/Wayland（适用的组合）。实际运行结果分别记录，未验证不标通过。
2. 原生临时配置验证读取、合并、只修改目标键、保存、重新加载、实际终端效果；完整保留用户配置、未编辑字段以及不同版本特有字段。
3. 明暗主题与英文/中文同步覆盖新增控件、错误状态和平台限定。IPC 不可用与 Alacritty 未安装路径给出清楚恢复入口。
4. 已批准范围同步进 [PRD v1.2](PRD.md)、[设计系统](DESIGN_SYSTEM.md)、[验收矩阵](ACCEPTANCE.md) 与 [实施任务](IMPLEMENTATION_PLAN.md)，修订交互原型已获设计批准，进入正式实现；原生兼容测试仍未执行。

## 5. v1.3 新增兼容合同

- Doctor 的静态规则以固定目标版本的官方手册与源代码为准，不是全 schema 验证。三版本 import 递归上限均为 5（root=0；深度 5 文件加载但其 import 不再追踪）；S13 修正既有 32 的差异。保留原生数组合并、父/同级后优先、旧顶层字段优先级与未知 TOML。YAML 只读诊断、官方真实 CLI 在隔离副本迁移；0.17 支持 TOML 1.1，旧版不得主动写入其未验证支持的语法。Doctor 对 0.15.1/0.16.1 使用固定 TOML 1.0 解析器作保守检查；0.16 的实际 Debian 构建依赖可能接受部分 TOML 1.1 语法，因此这类提示为构建相关警告，不能一概断言原生 CLI 必然拒绝。IPC 0.16+ Unix 只读，0.17 未报告绑定须标未知。
- 自动主题以实际 OS 信号为准：macOS AppKit effectiveAppearance、Windows 系统应用外观、Linux XDG Portal（X11 与 Wayland 分别核验）。没有真实信号明确退回手动。Alacritty live reload 关闭不强开、不写 IPC，不以磁盘切换冒充真实终端确认。托盘与登录启动分别显式授权：Linux 需要真实 Settings portal，原生 X11 CI 采用隔离 D-Bus + GTK portal 后端，Wayland 真机仍待测。Windows/Linux 自有启动项安全处理可执行路径、macOS 使用固定 autostart 2.5.1；多平台启动及卸载流程未完成实际验收。
- **已确认的上游 reload 兼容问题（2026-12-31）**：[0.15.1 monitor](https://github.com/alacritty/alacritty/blob/v0.15.1/alacritty/src/config/monitor.rs)、[0.16.1 monitor](https://github.com/alacritty/alacritty/blob/v0.16.1/alacritty/src/config/monitor.rs)、[0.17.0 monitor](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/monitor.rs#L156-L162) 及 [0.17.0 reload handler](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/event.rs#L315-L339) 的实际路径集合判断对比显示：新增 import 时监视器可能继续保留旧集合（反而同集合会触发重建）；已有进程不保证看到新增 active.toml。实际 Linux X11 CI 的第一轮已观察到盘上颜色和真实 Portal 同步、旧 Alacritty 窗口超时，不是单纯构建依赖问题。默认严格模式保留“事件仅写 active”，首次启用导入后提示完整重启受影响进程一次。09:43 UTC 产品负责人另批准显式按 root 单独 opt-in 的 mtime-only 兼容通知：仅真实 active 内容变化且 live reload 开启、root 和身份/哈希/权限/归属复核通过后，用原文件句柄更新 Root mtime；不改 bytes/inode/权限、不向 IPC 写入、不自动重启，不对只读/链接/冲突/失败/重复事件发通知，不将通知当终端确认。0.17.0 为主原生验收，0.15.1/0.16.1 重现与回归，macOS/Windows/Linux X11/Wayland 需分别观察原生监听；0.15.1 无只读 get-config IPC，用真实终端观察留证，不猜测。逐次记录 ≥10 转换，精准目标终端，完整测试结果待取得。详见 [设计系统](DESIGN_SYSTEM.md) §8.4。
- Default 按三版本原生配置发现（先 `.toml`，后 `.yml`；`.yaml` 可显式迁移但不是原生默认发现项。UNIX XDG_CONFIG_HOME 与 XDG_CONFIG_DIRS 的带 alacritty 前缀路径优先于非前缀，随后 HOME fallback 及 0.16+ /etc/alacritty；Windows APPDATA）。无文件不隐式生成配置，编辑器显示内置默认值的已建模子集；三版本实际原生默认值尚未独立核对。Default 启动不带 --config-file；自定义 Profile 通过真实 binary 与结构化 --config-file 参数启动，版本/平台未知不假装生效。详见 [设计与技术合同](DESIGN_SYSTEM.md) §8。
- 三项新增验收 DC01–DC12、AUTO01–AUTO12、PRF01–PRF14；须验证真实目标版本、系统信号、文件与进程行为，任何不可用均须明确说明，不可称已通过。源依据链接见设计系统 §8.6。

## 6. 依据

- [最新正式版本](https://github.com/alacritty/alacritty/releases/latest) / [0.17.0 更新说明](https://alacritty.org/changelog_0_17_0.html)
- [0.16.0 更新说明](https://alacritty.org/changelog_0_16_0.html) / [0.15.0 更新说明](https://github.com/alacritty/alacritty/releases/tag/v0.15.0)
- [0.17.0 标记版本正式配置手册](https://github.com/alacritty/alacritty/blob/v0.17.0/extra/man/alacritty.5.scd) / [官方配置文档](https://alacritty.org/config-alacritty.html) / [IPC 文档](https://alacritty.org/cmd-alacritty-msg.html)
- [开发版变更记录](https://github.com/alacritty/alacritty/blob/master/CHANGELOG.md)
- 仓库基线：src/types/config.ts、src-tauri/src/config_types/、src-tauri/src/config_graph/load.rs、src-tauri/src/config_graph/save.rs、Cargo.lock。
