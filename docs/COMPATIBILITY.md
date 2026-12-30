# Alacritty 最新版本兼容性审查与批准范围

日期：2026-12-30 · 状态：Approved / PRD v1.1 的兼容范围已获产品负责人确认，由 v1.2 完整保留。本文记录上游版本依据，不代表应用已经适配通过；功能验收以 [ACCEPTANCE.md](ACCEPTANCE.md) 为准。

## 1. 版本目标

- 最新正式版：Alacritty **0.17.0**（2026-04-06）。GitHub Releases/latest 指向该版本。0.18.0-dev 尚非正式发行，不作为发布验收基线。
- 0.17.0 为主验收目标；0.16.1、0.15.1 为回归测试版本。应用启动探测实际安装的 binary 与版本；当未安装、IPC 不可用、版本未知、平台不支持时给出明确状态，保留用户原值，不偷偷写入不兼容选项。
- v0.2.2 的现有字段仍属于 0.17.0 的配置规范，但目前仅有部分字段的编辑模型，未用实际 0.17.0 原生运行全功能测试，不可称完整兼容。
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

## 5. 依据

- [最新正式版本](https://github.com/alacritty/alacritty/releases/latest) / [0.17.0 更新说明](https://alacritty.org/changelog_0_17_0.html)
- [0.16.0 更新说明](https://alacritty.org/changelog_0_16_0.html) / [0.15.0 更新说明](https://github.com/alacritty/alacritty/releases/tag/v0.15.0)
- [0.17.0 标记版本正式配置手册](https://github.com/alacritty/alacritty/blob/v0.17.0/extra/man/alacritty.5.scd) / [官方配置文档](https://alacritty.org/config-alacritty.html) / [IPC 文档](https://alacritty.org/cmd-alacritty-msg.html)
- [开发版变更记录](https://github.com/alacritty/alacritty/blob/master/CHANGELOG.md)
- 仓库基线：src/types/config.ts、src-tauri/src/config_types/、src-tauri/src/config_graph/load.rs、src-tauri/src/config_graph/save.rs、Cargo.lock。
