# Alacritty 最新版本兼容性审查与批准范围

日期：2027-01-02 UTC · 状态：Approved / PRD v1.4 保留既有范围并明确新增四组工作台。本文记录上游版本依据，不代表应用已经适配通过；功能验收以 [ACCEPTANCE.md](ACCEPTANCE.md) 为准。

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
| Font | offset.x/y（字距/行距）、glyph_offset.x/y（字形偏移） | 更多系统字形测试场景（§7 Font Doctor 批准范围除外） |
| Terminal | cursor.blink_interval、blink_timeout、mouse.hide_when_typing；可编辑键盘/鼠标绑定表（含 0.17+ 鼠标滚轮和受支持 Vi 动作） | bell、shell、OSC 52 剪贴板模式；hints 按 §7 Smart Hints 限定批准；不编辑/执行外部 command，已有 command 或复杂/未知绑定保留 |
| Colors | colors.dim、transparent_background_colors、vi_mode_cursor、colors.search | §7 Theme Studio 已批准 hints、line_indicator、footer_bar、indexed_colors；其余未批准颜色保留原值 |
| Configuration | 版本检测、原生 IPC 只读对比、系统配置优先级及安全写入、配置格式回归 | general.working_directory、ipc_socket、env；保持未知字段原样 |

V01–V07 全部纳入本次批准范围；上表原暂缓项除 §7 明确批准的增量外仍暂缓，不设占位或削弱本次门槛。P0 都必须完成 Rust 模型、前端组件、草稿、回写、再次读取和原生验证；无占位。对版本和平台限定提供明确 UI 提示。已有字段只有 `cursor.vi_mode_style = "None"` 或独立样式；在官方规范中 None/未设即跟随主光标，PRD v1.2 继承的 UI 只提供「跟随 / 独立」，不再将 Follow 与 None 当成两种不同原生行为。

## 4. 版本化验收

1. 矩阵：0.17.0（主要验收）、0.16.1、0.15.1（回归）；macOS、Windows、Linux X11/Wayland（适用的组合）。实际运行结果分别记录，未验证不标通过。
2. 原生临时配置验证读取、合并、只修改目标键、保存、重新加载、实际终端效果；完整保留用户配置、未编辑字段以及不同版本特有字段。
3. 明暗主题与英文/中文同步覆盖新增控件、错误状态和平台限定。IPC 不可用与 Alacritty 未安装路径给出清楚恢复入口。
4. 已批准范围同步进 [PRD v1.4](PRD.md)、[设计系统](DESIGN_SYSTEM.md)、[验收矩阵](ACCEPTANCE.md) 与 [实施任务](IMPLEMENTATION_PLAN.md)，修订交互原型已获设计批准，既有针对性原生测试已有证据，但完整版本/平台兼容仍未验收；v1.4 未实施。

## 5. v1.3 新增兼容合同

- Doctor 的静态规则以固定目标版本的官方手册与源代码为准，不是全 schema 验证。三版本 import 递归上限均为 5（root=0；深度 5 文件加载但其 import 不再追踪）；S13 修正既有 32 的差异。保留原生数组合并、父/同级后优先、旧顶层字段优先级与未知 TOML。YAML 只读诊断、官方真实 CLI 在隔离副本迁移；0.17 支持 TOML 1.1，旧版不得主动写入其未验证支持的语法。Doctor 对 0.15.1/0.16.1 使用固定 TOML 1.0 解析器作保守检查；0.16 的实际 Debian 构建依赖可能接受部分 TOML 1.1 语法，因此这类提示为构建相关警告，不能一概断言原生 CLI 必然拒绝。IPC 0.16+ Unix 只读，0.17 未报告绑定须标未知。
- 自动主题以实际 OS 信号为准：macOS AppKit effectiveAppearance、Windows 系统应用外观、Linux XDG Portal（X11 与 Wayland 分别核验）。没有真实信号明确退回手动。Alacritty live reload 关闭不强开、不写 IPC，不以磁盘切换冒充真实终端确认。托盘与登录启动分别显式授权：Linux 需要真实 Settings portal，原生 X11 CI 采用隔离 D-Bus + GTK portal 后端，Wayland 真机仍待测。Windows/Linux 自有启动项安全处理可执行路径、macOS 使用固定 autostart 2.5.1；多平台启动及卸载流程未完成实际验收。
- **已确认的上游 reload 兼容问题（2026-12-31）**：[0.15.1 monitor](https://github.com/alacritty/alacritty/blob/v0.15.1/alacritty/src/config/monitor.rs)、[0.16.1 monitor](https://github.com/alacritty/alacritty/blob/v0.16.1/alacritty/src/config/monitor.rs)、[0.17.0 monitor](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/monitor.rs#L156-L162) 及 [0.17.0 reload handler](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/event.rs#L315-L339) 的实际路径集合判断对比显示：新增 import 时监视器可能继续保留旧集合（反而同集合会触发重建）；已有进程不保证看到新增 active.toml。实际 Linux X11 CI 的第一轮已观察到盘上颜色和真实 Portal 同步、旧 Alacritty 窗口超时，不是单纯构建依赖问题。默认严格模式保留“事件仅写 active”，首次启用导入后提示完整重启受影响进程一次。09:43 UTC 产品负责人另批准显式按 root 单独 opt-in 的 mtime-only 兼容通知：仅真实 active 内容变化且 live reload 开启、root 和身份/哈希/权限/归属复核通过后，用原文件句柄更新 Root mtime；不改 bytes/inode/权限、不向 IPC 写入、不自动重启，不对只读/链接/冲突/失败/重复事件发通知，不将通知当终端确认。0.17.0 为主原生验收，0.15.1/0.16.1 重现与回归，macOS/Windows/Linux X11/Wayland 需分别观察原生监听；0.15.1 无只读 get-config IPC，用真实终端观察留证，不猜测。R6 0.17 Linux X11 两策略各十轮已取得准确窗口加载配置以及文件状态证据，完整平台/版本测试仍待取得。详见 [设计系统](DESIGN_SYSTEM.md) §8.4。
- Default 按三版本原生配置发现（先 `.toml`，后 `.yml`；`.yaml` 可显式迁移但不是原生默认发现项。UNIX XDG_CONFIG_HOME 与 XDG_CONFIG_DIRS 的带 alacritty 前缀路径优先于非前缀，随后 HOME fallback 及 0.16+ /etc/alacritty；Windows APPDATA）。无文件不隐式生成配置，编辑器显示内置默认值的已建模子集；三版本实际原生默认值尚未独立核对。Default 启动不带 --config-file；自定义 Profile 通过真实 binary 与结构化 --config-file 参数启动，版本/平台未知不假装生效。详见 [设计与技术合同](DESIGN_SYSTEM.md) §8。
- 三项新增验收 DC01–DC12、AUTO01–AUTO12、PRF01–PRF14；须验证真实目标版本、系统信号、文件与进程行为，任何不可用均须明确说明，不可称已通过。源依据链接见设计系统 §8.6。

## 6. 依据

- [最新正式版本](https://github.com/alacritty/alacritty/releases/latest) / [0.17.0 更新说明](https://alacritty.org/changelog_0_17_0.html)
- [0.16.0 更新说明](https://alacritty.org/changelog_0_16_0.html) / [0.15.0 更新说明](https://github.com/alacritty/alacritty/releases/tag/v0.15.0)
- [0.17.0 标记版本正式配置手册](https://github.com/alacritty/alacritty/blob/v0.17.0/extra/man/alacritty.5.scd) / [官方配置文档](https://alacritty.org/config-alacritty.html) / [IPC 文档](https://alacritty.org/cmd-alacritty-msg.html)
- [开发版变更记录](https://github.com/alacritty/alacritty/blob/master/CHANGELOG.md)
- 仓库基线：src/types/config.ts、src-tauri/src/config_types/、src-tauri/src/config_graph/load.rs、src-tauri/src/config_graph/save.rs、Cargo.lock。


## 7. v1.4 已批准的版本化行为与具体回归 fixture

下列为目标 tag 源代码核对得出的测试合同，非新验收 ID、非已复现的产品 defect 或已通过原生证据；除 PR #4 R6 证据外，所有新增 native fixture Not run。使用真实已安装目标二进制、隔离 HOME/文件和 owned 私有窗口；不执行用户命令，不触碰用户原配置。

### Native Lab 与 Font Doctor（P0）
- 三版本 explicit scratch config 缺失/解析失败可退回内置默认而非 fatal（[loader 0.17](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/mod.rs#L121-L179)）；[CLI](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/cli.rs#L166-L192) 最后的 `--command` 和固定绝对 helper 直接覆盖 PTY shell（[window](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/window_context.rs#L172-L201)）。合法配置固定可见字号+颜色标记对照 missing/malformed scratch；即使进程/handshake 存在，配置失败诊断即拒绝，关闭自有进程、保留 draft/model。验证安全常量 CLI override 在配置失败路径仍有效（[CLI replacement](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty_config/src/lib.rs#L38-L51)），包括 IPC/重载/OSC52/clipboard/hints 与显式覆盖危险默认键鼠；目标版本逐一核对名称与语义，不假设空 key bindings 移除默认。任何不可确认的安全组合拒绝启动，不冒充 OS 沙箱。
- Unix PTY child 会调用 setsid()（[0.17 tty/unix](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty_terminal/src/tty/unix.rs)），父进程组 kill 不保证 helper 清理；验证有界 TTL/PTY hangup、owned helper PID+启动身份/nonce 及 exact cleanup，拒绝不确切的进程终止。Windows 0.15.1–0.17 ConPTY 的内部命令行先拼程序路径再 CreateProcessW(NULL, ...)，必须在内层正确编码带空格的绝对 helper path 或使用可验证无空格安全路径，启动/清除失败时 fail closed；用含空格+Unicode 路径与无害 decoy 验证实际被启动的 exact helper，不执行用户 shell。macOS 逐项审计 Cmd+T CreateNewTab、Cmd+Alt+H HideOtherApplications、fullscreen、clipboard 等 stock 行，不以空键盘表假设默认行为已禁用。
- 0.15.1/0.16.1/0.17.0 [默认 hints](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/ui_config.rs#L239-L286) 会生成 URL/OSC8 外部 opener，省略 Hints 非安全；必须显式 `[hints] enabled = []`。在独立无 import fixture 固定惰性 URL/OSC8，按 Ctrl+Shift+O/鼠标激活，验证无 opener/新进程；省略对照仅限解析/source 或受控 instrumentation，不实际打开 URL。普通用户 graph 空后置数组不能清掉继承的项。
- 字体次级 face 家族省略继承 normal family，而 style 省略的语义为该 face 自动 weight/slant 请求，不能照抄 normal.style；次级加载失败可能退回已加载 regular key，OS matcher 也可能替代。对照显式 normal style、未设 bold family/style、显式不存在 style，验证不产生配置写入；分别报告具体匹配/未知，不通过 inventory 断言光栅化。
- 三 tag [built-in renderer](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/renderer/text/builtin_font.rs#L17-L39) 含 U+E0B0–U+E0B3；[glyph lookup](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/renderer/text/glyph_cache.rs#L209-L222) 先内建后 rasterizer。选择许可允许的测试 face，cmap 证实 U+E0B0 与 U+F013 缺失（后者作非内建对照），同一 face/码点 true/false builtin_box_drawing 两个 owned preview；记录 face hash/cmap 与实际观察分层。on 显示不证明 face coverage，off 仍可能 OS fallback。安全标量（含 U+1F600）与控制字符拒绝另测。

### Theme Studio（P1）
- 三 tag [ColorIndex](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/color.rs#L92-L109) u8 且拒绝 <16；16–255 inclusive，15/256 拒绝新写，0–15 normal/bright。import-first [graph merge](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/mod.rs#L205-L207) [array append](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/serde_utils.rs#L9-L18)；[renderer](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/display/color.rs#L91-L132) 首匹配，非最后。真实 fixture：base slot 16=#E13248,255=#2EB67D；root slot 16=#3776FF,255=#F2BD3A。画 SGR 48;5;16/255 两样块，预期 base 胜；空 root 数组仍 base；仅在独立可写 fixture 去掉拥有的首项后下一项生效。保持 shadowed source、获胜 source、原 ownership/hash/revision 与 explicit Save；保护首项无法覆写须清楚解释。
- 0.17 锁定 VTE 0.15.0 中 named red SGR31 与 indexed SGR38;5;1 不必相同：仅 dim SGR2 + bold-to-bright on 时 named red 走 DimRed，indexed 仍正常 slot1；off 两者走 DimRed。固定不同 normal/dim/bright red、opaque background，reset-separated plain/dim/bold named/indexed 两编码，on/off 独立对照，不把一个对比色比率用于所有终端内容。
- session palette override 优先于已加载配置（[renderer](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/display/content.rs#L103-L106)）；[reload](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/window_context.rs#L260-L268) 不重置 [终端颜色表](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty_terminal/src/term/mod.rs#L1660-L1701)。在隔离 opaque fixture 以固定 helper 对 slot 16 单独 OSC4 设 session override；scratch reload 同时更新 slot16/17，IPC 确认新 config，另采 terminal palette query 和实际 swatch pixels：预测16保持 session、17更新；仅 reset 自有 fixture 16（OSC104）再观察。不要重置用户真实终端或用 query 冒充像素。
- 对比度是明确 sRGB 色对 advisory；受 opacity/compositor、真彩、session overrides、dynamic fg/bg 影响。导入 iTerm XML/binary plist 色域/alpha/ICC/精度损失须确认或阻断；Windows Terminal JSON/JSONC 色板 purple/brightPurple，native TOML color-only；不得进口命令、环境或任何任意路径。

### Shortcut Studio（P1）与 Smart Hints（P2）
- 所有目标 tag 区分 [默认整行去除 triggers_match](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/bindings.rs#L54-L85) 和实际 mode.contains/applicability；[合并](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/ui_config.rs#L220-L225) 后 [dispatch](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/input/keyboard.rs#L215-L227) 按顺序执行。固定多页编号 scrollback：stock Shift+PageUp 普通模式滚动一页；只增 `mode="Vi|~Alt", action="ScrollToTop"` 可能去除所有重叠默认行，使非 Vi 不再执行 stock scroll（可传给 app）；Vi 观察自定义，移除后复验 stock 恢复。两 custom action（ScrollToTop/ScrollPageDown）逆序得到真实观察差异，保留源与次序。ReceiveChar 与 None 不等价。平台 raw scancode 只由真实指定程序数据证明；无全局记录。0.17 WheelUp/Down、0.16+ Vi action gate；0.17 get-config 缺绑定不能宣称实际键位。mouse numeric 新写 0–65535，原 65536 保留并解释实际 u16 wrap 风险。
- 三 tag native RegexSearch smart-case：原始 pattern 任一 Unicode 大写使默认 case-sensitive，否则 case-insensitive；显式 inline regex flag 仍按 native。固定 abc1234 / ABC1234 / Abc1234，以 `abc1234` / `Abc1234` / `(?-i:abc1234)` 对照真实 native candidate；关闭 hyperlinks/post_processing；本地受限匹配使用版本兼容 regex_automata hybrid DFA，保留 pattern bytes，不将 JS regex 或通用 Rust 默认视作等价。限额/超时/空匹配/错误样本只在本地，未经证据不承诺 native wrap/post-processing。
- 三 tag [keyboard candidate/activation](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/display/hint.rs#L153-L166) 可能无视 hyperlinks=false 读取首 cell OSC8 元数据；[text revalidation](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/display/hint.rs#L234-L248) 完整 span 才返回 URI，部分 span None；[mouse](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/display/hint.rs#L395-L419) 则先检查 flag。只用私有 clipboard/disposable window，固定 a1b2c3d4 plain 与同名 OSC8 指向 `https://example.invalid/different-target`（不打开/请求），Copy exact regex、hyperlinks=false、post_processing=false。预测 plain keyboard→文本、linked keyboard→URI、linked mouse→文字；prefix a1b2 linked keyboard 保留 sentinel clipboard。记录真实结果与版本，match-preview 并非保证 Copy 内容。禁用户 clipboard/命令，区别 0.15.1 与 0.16/0.17 hint binding dispatch。首个显式 enabled 列表取代隐含 URL opener，不能静默复制命令；可以明确保留只读平台默认行或 custom-only。

### 独立真实 Wayland 验证与旧版遗留（Q13/Q14）
- R6 workflow 安装 Alacritty `--features x11`、Xvfb 与 fixture GDK_BACKEND=x11，删除 WAYLAND_DISPLAY/WAYLAND_SOCKET、私有 runtime dir；原烟测不能当 Wayland。保留既有 X11 workflow；独立 Wayland-only runner 创建 0700 runtime dir 后起 pinned 可用 headless compositor，实际 EGL 与 wayland-enabled 0.17，确保 socket/runtime pairing，DISPLAY unset，无 Xwayland fallback，GTK Wayland；不要盲传不继承的 WAYLAND_SOCKET fd。证明唯一 title 的 owned xdg_toplevel configure/ack、非空 buffer commit/map 及实际样例，进程/pid/socket 本身不证明窗口。不同平台/版本权限失败与真实桌面 Portal/GNOME/KDE、托盘/登录/卸载另验。
- AUTO10 独立 OS 账户/VM：应用外 HKCU Run/StartupApproved、XDG autostart 或 ~/Library/LaunchAgents 精确标识 `io.github.dev2019zheng.alacritty-config-ui.auto-theme`；tray-only 不登记，启用 login 后真实 logout/login 单实例，仍 ON 时分别卸载 MSI/NSIS/ZIP、deb/AppImage/tarball、macOS app deletion；检查确切外部登记/进程/下一次 login 及原 TOML hash，另查 orphan approval、外部撤销、opt-out/Quit。无卸载 callback 时明确限制并单独批准清理方案；不是已复现 defect 或隐式修改真实账户。
