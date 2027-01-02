# Alacritty Config UI 全新界面 PRD

**版本：** v1.4（2027-01-02 UTC）
**基线：** 上游 master `ad01ee0a50ebb9826989ad434a897306fa3d14e0` · 已合并 v1.3（PR #4；实际测试 head `b9d9d1cebb8f61d11f40de0fbb3b9cfeddf7853c`）
**状态：** Approved。2026-12-31 UTC 产品负责人选择四项全部规划、分阶段开发；2027-01-02 12:10 UTC 明确确认评审原型与 PRD 无问题，按该版实施。独立文档 PR #5 已先行提交并通过常规 CI；当前 P0 实现分支已有本地集成源码，真实原生 GUI/完整验收仍待执行；P1/P2 尚未实现。本文件为唯一批准产品范围：§1–10 保留 v1.2/v1.3 要求，§11 为 v1.4 已批准扩展；仅明确扩展项解除暂缓。v1.3 的 38 项完整验收与旧版缺口仍保留；见 [交接记录](HANDOFF.md)、[验证记录](VERIFICATION.md) 与 [交互原型](prototype/README.md)。
**兼容基准：** Alacritty 0.17.0；0.16.1、0.15.1 回归验证。
**配套文档：** [版本兼容](COMPATIBILITY.md) · [设计系统](DESIGN_SYSTEM.md) · [功能与验收矩阵](ACCEPTANCE.md) · [实施任务](IMPLEMENTATION_PLAN.md) · [交接记录](HANDOFF.md)

## 1. 产品目标

将编辑器重做为一款服务于 Alacritty 用户的桌面配置工具，而不是装饰性的管理后台。用户打开自己的 TOML 后，可以直观地找到设置、看见实际配置效果、确认变更并安全保存；每项支持的功能都必须走通真实读取、编辑、预览、写入及再次加载链路。

- **干净现代。** 有主次、有留白、有对齐、信息集中。去掉套娃式线框、大面积圆卡片、渐变光晕、装饰徽章、重复标题和空洞解释。没有为填空间而设计的 UI。
- **统一完整。** 明亮（Light）与暗黑（Dark）两套完整应用主题，不是简单反色；所有页面复用同一套布局、组件、语义色和交互状态。
- **可靠优先。** 保留用户原有配置分层、注释和未编辑配置；不偷偷覆盖预设，不自动丢弃未保存的修改。非视觉配置也必须真的生效并持久化。
- **范围明确。** 保留 v0.2.2 全部现有功能，恢复重构前 Tauri UI 遗漏的原有 egui 功能，并将重构前已经有模型但仅展示的字段接通为可编辑功能。保留 v1.2 批准的兼容性、常用配置与可选新手引导，新增 v1.3 Config Doctor、自动明暗终端主题、Profiles；保留六页结构，以折叠高级区控制信息密度。

本次不做终端模拟器、Shell 执行器、在线主题市场、账号同步或全量 Alacritty 配置规范编辑器。继续暂缓 Bell、全量 shell/env 编辑（Profiles 明确的启动设置除外）、OSC 52、窗口 position/class/decorations_theme_variant、general.working_directory/ipc_socket 的普通编辑等非审批扩展；hints 的安全内建动作及颜色 hints、indexed colors、line_indicator/footer_bar 与受限字体/快捷键诊断按 §11 已批准增量实施，不授权任意外部命令或额外字段；保留已有值，不增加占位控件。未列入支持模型的 TOML 字段保留原值，不伪装为支持。大范围 Rust/Tauri 迁移、额外依赖及远程服务不在范围内，除非为通过验收不可避免且先说明。已明确批准使用轻量引导第三方库 Driver.js（MIT，固定 1.14.0）及 v1.3 实现所需本地 OS 集成能力，相关依赖需说明与锁定；不引入网络服务或分析组件。

## 2. v1.2 重构前问题与已批准要求（历史来源）

重构前源码入口为 `src/App.tsx`、`src/styles.css`、`src/store/config.ts`、`src/lib/commands.ts`、`src/types/config.ts` 和 `src-tauri/src/` 为准；`src-egui-legacy/` 仅用于核对既有能力。旧 egui 仅为历史对照，现有产品状态以交接与验证记录为准。

| 问题 | 本次要求 |
|---|---|
| 多层带边框的卡片、重复文字、深色/浅色混用硬编码 | 改为桌面设置工具式单层面板，统一 Token |
| 主题卡片有抽象色条、点击即保存、当前项通过名称猜测 | 真实主题样例、明确选择/应用、准确路径与来源 |
| 普通/高亮 ANSI 色板仅能看；旧版光标、选区等颜色编辑缺失 | 完整接通所有模型字段，恢复退化功能 |
| 字体 style 仅展示；部分设置的预览只显示文字 | 支持真实样式选择；可视觉呈现的设置 = 实时效果 |
| Base/Theme 路径只读、独立预览窗口退化 | 恢复路径选择、配置管理、独立同步预览 |
| 保存流程可能忽略缺失图层；导入链重建时只保留两项 | 明确实际写入位置，保证非目标导入、字段、顺序不丢失 |
| 浏览器 mock 可显示但不是原生成功；错误信息泛化 | 开发预览与正式运行隔离；具体错误、恢复与真实文件验证 |

## 3. 信息架构

主导航固定在左侧（宽约 208 px），分成六个标签。顶部全局工具栏保持统一，右侧实时预览持续显示；预览可折叠、调整宽度、弹出独立窗口。首次默认打开「主题」，以后记住上次页面。

| 页面 | 负责内容 | 主要任务 |
|---|---|---|
| Themes / 主题 | 内置、本地预设、本地主题、自定义主题、自动明暗策略 | 搜索、筛选、预览、复制、应用、双槽与跟随系统 |
| Colors / 配色 | 主色、ANSI Normal/Bright/Dim、光标与 Vi、选区、搜索高亮、背景透明范围 | 快速编辑任意颜色 |
| Window / 窗口 | 透明度、留白、装饰、标题、模糊、修饰键、启动尺寸与模式、置顶、字符格缩放 | 调整终端外观及启动行为 |
| Font / 字体 | 字体四种字形、样式、字号、内建绘制、字距/行距及字形偏移 | 选择系统字体、观察文本 |
| Terminal / 终端 | 光标行为、Vi 模式、选择与滚动、鼠标、键盘/鼠标绑定 | 编辑交互偏好和快捷键 |
| Configuration / 配置 | Root/Base/Theme、完整 import、实时重载、文件状态、上游版本、运行中配置、Doctor、Profile 管理 | 管理文件、查看变更、静态诊断和只读对比、安全修复、迁移及 Profile 管理 |

全局工具栏：产品标识、当前 Profile 与文件路径入口（固定 Default、选择器/Manage、独立 Launch 次操作）、已保存/未保存状态、Open、Reload、Save、明暗主题切换、可随时打开的 Help / Quick start（帮助 / 快速入门）。主工具栏的主按钮只用于 Save；不要在页面中重复展示大段工作区摘要。路径明细、导入链及安装版本/IPC 状态集中在配置页，预览侧仅显示主题名和必要设置。各页新增低频能力归入有标题、可键盘展开的高级分组，默认折叠；已有配置不因折叠而丢失，不增加第七页。

## 4. 全局行为

### 4.1 首次打开与配置生命周期

1. 按当前操作系统与上游版本的配置查找规则自动探测 TOML，包括 0.16 起的 Unix 系统配置 fallback `/etc/alacritty/alacritty.toml`（沿用已有发现逻辑并复验优先级）。识别真实 Alacritty 可执行文件及版本（实际版本输出而非预填字符串）；已找到配置就加载真实配置、主题目录及系统字体。系统配置不可写时显示实际权限，可经用户明确动作在用户目录创建副本，不尝试提权或覆盖系统文件。
2. 未找到时固定 Default 入口显示 Alacritty 内置默认值：打开现有 TOML、主动确认在原生发现规则内的可写目录**创建配置**、重试探测。独立自定义 Profile 可显式选定其他目录；不自动创建文件。YAML 进入 Doctor 隔离迁移流程，不直接改原 YAML。见 §10.3。
3. 加载失败保留已打开的有效配置，展示文件名、失败原因和重试/选择其他文件入口；主题目录或字体读取失败独立恢复，不能让整个编辑器不可用。
4. Open、Reload、窗口关闭、切换配置前若有未保存修改，统一询问「保存 / 放弃 / 取消」。取消保持所有草稿。只有写入并复读成功才显示已保存；业务不以 toast 或前端状态代替真实写入成功。
5. 如果磁盘文件在打开后被其他程序修改，检测冲突，给出比较/重新加载/取消操作；不可静默覆盖。首次写入前列出目标文件；支持备份及恢复最近一次成功保存。
6. 未安装、版本未知或探测失败时仍允许安全的配置读取/编辑，清楚标注能力未知；版本专属字段或枚举选项仅在确定支持时新增写入。不适用或更高版本已有字段一律保留。配置可能需要重启、新窗口或原生终端操作才生效时明确标注，不将编辑器模拟结果当作生效。

### 4.2 统一编辑、主题应用和保存

采用全局草稿：改值即时刷新编辑器预览，草稿标为未保存。主题卡片只选择并预览，不修改磁盘；明确「应用主题」把选定主题带入草稿。选择不同主题后，全局 Save 立即启用，状态显示「主题未保存」；在主题页点击 Save 等同「应用并保存」，预设先明确确认复制名称再保存（取消不改草稿）。只切换 UI 明暗不启用 Save；离开主题页时未应用的试览选择恢复当前草稿，不影响其他页的显式保存。不能沿用隐式即时落盘造成误写。内置/本地预设复制为自定义主题，原始文件始终只读，使用可读命名和冲突后缀；本地/自定义主题直接选择时显示实际目标。保存前可展开查看受影响的路径和字段。全局草稿、预览、文件状态、独立窗口共享同一份状态。

保留现有 Root/Base/Theme 的职责：Root 管 import 与 live reload；Base 管滚动、光标行为、选区行为、builtin_box_drawing、鼠标及键盘绑定；Theme 管窗口、字体外观和 colors。对于已经存在于其他文件中的受支持字段，优先保留原实际归属；不能为追求三文件布局静默搬迁。单文件配置在原文件保存，迁移为分层须由用户明确触发。新建或缺失的图层不能导致看到保存成功却丢改动。TOML 1.1 读写（0.17）保留合法 inline table、多行表示、尾逗号、注释、未知键及数组顺序；修改只涉及目标字段，禁止因 table 类型不同而整表替换。0.15.1/0.16.1 回归输出避免引入不支持的新语法；原文件已有不可安全写入的格式时阻止保存并解释，不自动重写。

### 4.3 新手引导（v1.2，可选）

目标是约 30 秒了解五个关键入口，不设学习任务、不阻挡使用、不自动开始弹窗；熟练用户无需多一次操作。

- 首次进入可用配置的 Themes 页，仅出现一条小型、可关闭的内联提示「30-second guide / 30 秒快速入门」，提供 Start（开始）、Skip/Later（跳过/稍后）或关闭入口，不使用全屏欢迎页、模态预弹窗、强制教程、进度横幅或重复提醒。未找到可用 TOML 时不出现引导，保留 Open/Create/Retry 等正常首次配置操作，配置可用后才有资格显示一次。
- 只有用户明确选择 Start 才启动实际 tour；从工具栏 Help / Quick start 可随时重新进入，若没有配置先提供打开/创建入口而非逐步高亮不可用控件。无需强制选择主题、点击应用、改动草稿或另存模拟数据来完成引导。
- 五步依序：（1）打开配置，默认自动探测并加载已有 TOML，可主动选择其他配置；（2）选择主题，浏览卡片与真实终端样例；（3）预览/应用到草稿，区分选择后直接保存、复制/应用与未保存状态；（4）认识左侧其他设置入口，配色、窗口、字体、终端及配置管理（导入与备份）；（5）明确 Save 才会写入用户实际配置，其余操作不落盘。每步只解释一个任务、文案短，始终显示 1/5–5/5，第一步 Back 不启用，后续提供 Back，前四步 Next、最后一步 Done。
- 所有步骤的关闭按钮、Skip、Escape、背景遮罩点击均立即退出，无确认框；完成或主动退出均不再次自动提醒。首次提示可在未决定时仍显示，无纯渲染即标记已读；主动开始、跳过、完成或首次成功保存即持久停显（应用偏好，不写用户 TOML）。工具栏始终有清晰的「新手引导 / Guide」文字入口，重启和切换配置不重复弹窗。用户主动重开可从头走一遍，仍不改变任何配置。
- 导览至实际目标区域，不自动更改选中主题/草稿，不触发 Apply/Save 或原生配置写入，不拦截造成配置无法使用；如用户有意进行正常编辑，则仍遵从全局显式保存流程。目标缺失、切换配置/关闭窗口、主题切换引起重绘等异常需安全退出或重新解析真实锚点；关闭/完成/卸载始终清理 overlay、监听器、临时高亮与滚动/焦点状态，焦点回到触发入口或可用备选。遵守现有键盘、焦点、屏幕阅读器、减少动画偏好；窄窗口可切换实际可见锚点，不出现溢出、遮挡导航或不可点击的关闭按钮。
- 用 Driver.js 1.14.0 的正式 npm 构建（MIT）；正式实现阶段固定依赖版本与 lockfile，应用本地 bundle 并保留许可证。交互原型使用已打包的本地 npm JS/CSS 与许可文本；不自写导览引擎，不接 CDN、遥测、网络请求或账号服务。引导 UI 用本项目明暗语义 Token 与双语文案，不继承破坏对比度的默认样式；详见 [设计系统](DESIGN_SYSTEM.md)。

## 5. 页面要求

### 5.1 Themes

默认显示可用主题；首次可用配置时可有 §4.3 可关闭的轻量引导条，其他情况不占用空间。搜索涵盖名称、来源及路径，提供 All / Bundled / Local preset / Local / Custom 分类和动态数量，可按名称排序。列表每个主题应呈现使用自身配色渲染的真实终端样例（前景、背景、语义文本、ANSI 色块）及名称；不再用随机长度伪装文本的线条。来源文字低调，只有精确路径匹配的当前主题显示 Current。点击卡片 = 试览并启用 Save，应用按钮 = 确认草稿，Save = 一步应用并保存，三者行为清晰区分；预设按钮文案「复制并应用」，支持自定义名称。搜索无结果可清除筛选；目录不存在、文件损坏或缺少颜色时显示可用范围与具体诊断，不编造该主题没有的色值。成功应用后可继续在 Colors、Font、Window 编辑；保存、重启后仍指向真实文件。

### 5.2 Colors

首屏 Primary 背景、前景、Dim、Bright 前景；可选字段可设置、清除（继承/默认），不能仅支持已存在值。ANSI 用 2 行 × 8 列，显示 Black/Red/Green/Yellow/Blue/Magenta/Cyan/White，点击任意色块打开同一颜色选择器和 HEX 输入，支持键盘、复制/粘贴。Cursor text/cursor 与 Selection text/background 支持固定 RGB、CellForeground、CellBackground 三种模式；切换模式保留意义，不把符号值转换为错误的固定颜色。支持粗体使用 bright 颜色开关。当前选中颜色和实际预览同步，非法输入保留用户尚未提交的文本并提示允许格式，不写坏 TOML。可按单项撤销至上次保存值。

**高级配色**：提供可单独编辑的 `colors.dim` 八色（与 Primary dim_foreground 不同；整组缺失表示根据 Normal 计算，支持恢复自动计算），在色板展示 Dim 样本。增加 `colors.transparent_background_colors`，控制 opacity 是否应用于非默认背景色的单元格；预览以不同背景样本表现差异。Vi 光标分别设置 `colors.vi_mode_cursor.text/cursor`；搜索高亮分别设置 `colors.search.matches` 与 `focused_match` 各自 foreground/background。Vi 和搜索均按原生允许的 RGB/CellForeground/CellBackground 语义保留并展示独立样本。所有字段实际 round-trip，不覆盖未知 colors 子表。

### 5.3 Window

透明度滑杆 + 数值（0–100%，写入 0.0–1.0）、水平/垂直 Padding（非负整数，px）、Dynamic padding、Decorations（Full/None/Transparent/Buttonless）、Blur、Dynamic title、Option as Alt（None/OnlyLeft/OnlyRight/Both）。预览展示透明度、内边距、装饰差异。平台专属参数使用说明和不可用状态，不删除已加载的值：Transparent/Buttonless 与 Option as Alt 为 macOS 专属，Blur 仅在实际支持的平台（macOS/KDE Wayland）生效。不得把模拟模糊、键位或系统原生装饰标成已经真实验证。

**高级窗口**：`window.dimensions`（columns / lines 字符格，0/0 自动，手动至少 2 列和 1 行，两项非零方生效；重启后应用）；`startup_mode`（Windowed/Maximized/Fullscreen/SimpleFullscreen，最后一项仅 macOS；重启后应用）；`level`（Normal/AlwaysOnTop，0.15+，实际窗口管理器验证）；`resize_increments`（按字符格缩放：macOS/X11，0.17+ Wayland）；`title`（字符串，与 dynamic_title 开关的行为区别明确）。非支持情形保留原值，提示何时生效。窗口置顶/全屏/缩放行为不能靠 Web 动画“验收”。

### 5.4 Font

字体扫描真实系统字体；Normal/Bold/Italic/Bold Italic 四种字形分别选择 family 与 style。选择样式必须基于系统 font face 列表（当前后端仅有 family，需补齐真实样式能力），保留配置中未安装字体/样式并提示，不自动丢值。可以一键将同 family 用于四种字形，样式仍可独立调整。字号用滑杆 + 数值输入（常用 8–28 pt，可输入超出常用区间的合法值）；预览用正常、粗体、斜体、粗斜体和 box drawing 样例，体现 builtin_box_drawing 开关实际配置。字号以 pt 保存；模拟预览采用合理的 pt→CSS px 映射。

**高级字体**：`font.offset.x/y`（字符格字距/行距）以及 `font.glyph_offset.x/y`（格内字形水平/垂直偏移，正 y 向上）共四个有符号整数，输入/步进、校验原生支持范围及可读单位，独立写回。预览以等宽实际样例或标明的近似效果展示，并添加 Unicode 17/0.17 内建块状字符样例；通过真实 Alacritty 验收，不将浏览器字体替代视为通过。

### 5.5 Terminal

三组一致的设置行：Cursor（Block/Underline/Beam、Never/Off/On/Always、失焦空心、厚度 0–1、Vi 模式 Follow/Independent）、Selection（semantic_escape_chars、save_to_clipboard）、Scrolling（history 0–100000、multiplier 输入为合法整数；常用 1–20）。光标厚度、闪烁、形状和失焦效果在预览可切换场景；Vi 独立值必须正常回读，不能被主光标设置覆盖。官方 `cursor.vi_mode_style = "None"` 或未设置都表示跟随主光标，UI 只展示「跟随 / 独立」；不编辑时保留原来的缺失或显式 None，用户切回跟随时按当前层级实际语义写入/清除。滚动、选词和剪贴板通过真实 Alacritty 场景测试；不要用静态文字宣称已模拟其真实行为。无效数值不得被静默截断或提交。

**高级终端与快捷键**：`cursor.blink_interval`（ms）和 `blink_timeout`（s，0–255，0 = 不超时）为独立合法整数；间隔写入非负且 JavaScript 可精确表示的整数，原生实际间隔最短 10 ms，需结合 blinking 模式原生验证；`mouse.hide_when_typing` 独立开关。设置可编辑的 Keyboard / Mouse 表格（`keyboard.bindings`、`mouse.bindings`），包含触发键/鼠标事件、修饰键、模式（含排除模式）、动作或字符，支持搜索/添加、编辑、删除、调整顺序及恢复草稿。覆盖常用内建动作（复制、粘贴、缩放、滚动、搜索、切换 Vi 及可用 Vi/search 动作），用目标版本/平台的实际列表和校验；0.17 才可新增 WheelUp/WheelDown，旧版已有新值原样保留并标明不支持。按 Alacritty 0.17 的跨 import 数组拼接语义保留顺序；绑定行可在原归属文件内排序，跨文件顺序通过配置页导入顺序调整；为避免隐式移动用户条目，修改快捷键和导入顺序须分开保存，跨文件归属不明的操作安全拒绝并保留草稿。对合法同键多动作保持原生执行顺序，提示潜在冲突但不强制吞掉重复行；原生 ReceiveChar 与 None 是不同动作。已有 command/复杂或未知绑定以只读保留项参与顺序与 diff，不创建/执行外部命令；不得在编辑器预览执行键鼠绑定或发送真实命令。

### 5.6 Configuration

显示实际 Root、Base、Theme 的完整路径、是否存在、可写性、当前归属；为 Base/Theme 提供真实文件选择与取消/验证。Import 列表保留顺序、相对路径格式、未知额外导入及嵌套关系；支持当前已存在的选择功能，新增添加/移除/调整顺序需校验路径、循环引用及优先级影响。文件缺失明确标出并提供修复；仅操作用户确认的路径。展示变更摘要、重载开关、最近一次保存结果及备份恢复入口。YAML/损坏 TOML/权限拒绝安全恢复。安装路径、操作系统平台和包格式差异不硬编码假路径。

**版本与运行中配置**：显示真实探测的 Alacritty 版本、可执行路径、当前平台；可重试探测，并根据已识别版本提示每项新增能力是否可用。0.16+ 在支持 Unix IPC 且 socket/窗口目标真实可识别时提供「读取运行中配置」；仅以 `alacritty msg get-config` 读取有效配置，对比文件配置/当前草稿与运行值、标记未知或缺失项（0.17 IPC 可能遗漏键鼠配置，缺失不能视为默认或已同步），展示来源、成功时间和失败原因。用户明确选择真实目标；未安装、IPC 关闭、旧版、Windows、不存在的 socket/窗口或解析失败展示可恢复状态；不得偷偷启用 IPC、发送 config/reset 命令、把返回数据整份写入文件或自动合并草稿。

## 6. 预览与明暗模式

- 两种应用主题：Light / Dark；首次跟随系统偏好（无法取得时 Light），显式切换后持久化，重启仍恢复。不存在第三套配色；系统偏好只是首次选择机制。应用外壳主题与用户编辑的终端主题完全独立，不得修改 Alacritty 配置。
- 右侧预览复用单一真实组件，预览内容用具代表性的终端输出：Prompt、命令、正常/粗体/斜体、ANSI Normal/Bright/Dim、选区、普通与 Vi 光标、搜索高亮、Unicode/box-drawing。预览按颜色、字体、字号、字符格间距/偏移、透明度（含普通/非默认背景差异）、Padding、装饰、标题等可支持属性即时刷新。不执行伪造命令、不将模拟画面当成原生终端。
- 独立窗口是真实 Tauri Webview 窗口而非空弹窗。与主窗口草稿同源，切换主题、修改字段、重新加载即时同步；关闭独立预览不丢草稿。主窗口预览可折叠/展开/改变宽度。
- 需通过真实 Alacritty 打开临时配置验证：保存后重载、颜色、字体、窗口（适用平台，包括需重启功能）、剪贴板、滚动、实际键鼠绑定与 Vi 动作、IPC 只读对比；模拟和真实终端的能力边界写在验收结果，不假装一致。

## 7. 非功能要求和发布门槛

- 两种主题全覆盖：所有页面、弹窗、表单、下拉菜单、颜色选择器、焦点、错误、空状态、滚动条、预览控制条均遵守 Token；文字/控件对比度目标符合 WCAG AA，不依靠颜色单独表意。
- 适配 macOS、Windows、Linux；从最小窗口 800×600 到 1920×1080 无横向溢出，窄窗口将预览折叠为抽屉；键盘完整可操作。高 DPI 和中英文文本不截断重要信息。提供 English / 简体中文 两种完整 UI 语言（默认 English，用户可切换并持久化），避免在同一界面混搭重复的中英说明。切换语言不修改终端 TOML。
- 性能目标：本地已缓存数据页面切换 <100ms，预览普通编辑 <100ms；大量主题使用稳定网格、必要时虚拟化，筛选不阻塞。目标以定义的验收环境实际测量，不预先宣称达标。
- 开发预览可使用确定性 mock，但发布构建不能把 mock 当作真实配置；所有正式操作必须有 Tauri 后端及测试。无空白控件、伪保存、TODO、假数据、不工作的按钮；正常输入不出现未捕获错误。真实文件权限、无效输入、无配置属于必须设计的可恢复分支。
- 现有单元测试与打包流程不能回归；新功能要有自动化和原生端到端测试。主验收 0.17.0；0.16.1 与 0.15.1 做版本回归；macOS、Windows、Linux（X11/Wayland）按能力建立矩阵，平台或版本不支持的字段保留并提示，不支持与未测试是不同状态。未在某平台运行的项目需标注「未验证」，不能打勾。Windows/Linux/macOS 平台包以及官方主题资源完整性均验收。

## 8. 交付、沟通、批准

本 PRD 与 [设计系统](DESIGN_SYSTEM.md)、[验收矩阵](ACCEPTANCE.md) 为产品合同；[实施任务](IMPLEMENTATION_PLAN.md) 为可执行开发计划；[交接记录](HANDOFF.md) 记录每个阶段真实进度及复现命令。所有旧的活跃文档同步到当前实现，不保留并行过时说明；Git 历史保留旧版本。

2026-12-30 产品负责人认可六页布局、干净现代视觉、明暗模式方向，并确认按建议纳入 0.17.0 版本适配和扩展；后续明确要求轻量可选新手引导与第三方库。PRD v1.4 保留 v1.2/v1.3 全部批准范围（§1–10），新增 §11 四阶段工具；改范围须再获同意。2026-12-30 产品负责人确认最终原型并授权实施，先提交文档规范，再分阶段并行开发。设计验收不代表功能已实现。

**交付关卡：**

- D0：产品方向、v1.1 扩展与 v1.2 引导范围已批准；不重复要求相同选择。
- D1：更新交互原型及全套视觉验收，维护者确认后进入功能实现。
- D13：v1.3 范围与固定 Default 规则于 2026-12-31 UTC 获批准；冻结文档并先提交独立文档 PR，不代表发布批准。
- 实现：按任务依赖分阶段并行，每阶段合并前做真实功能验收；所有验收 ID 最终通过，禁止占位。
- 最终提交单独分支/PR，提供功能覆盖表、测试证据、截图、运行命令、未验证环境，再由维护者决定是否合并、发布。仓库写入需独立授权。

## 9. 依据

- [仓库与版本](https://github.com/dev2019zheng/alacritty-config-ui/tree/b76cd40)
- [历史前端](https://github.com/dev2019zheng/alacritty-config-ui/blob/b76cd40/src/App.tsx)、[配置类型](https://github.com/dev2019zheng/alacritty-config-ui/blob/b76cd40/src/types/config.ts)、[Tauri 后端](https://github.com/dev2019zheng/alacritty-config-ui/tree/b76cd40/src-tauri/src)
- [旧版功能对照](https://github.com/dev2019zheng/alacritty-config-ui/blob/b76cd40/src-egui-legacy/app.rs)
- [0.17.0 标记版本正式配置手册](https://github.com/alacritty/alacritty/blob/v0.17.0/extra/man/alacritty.5.scd)、[上游更新说明](https://alacritty.org/changelog_0_17_0.html)、[IPC 文档](https://alacritty.org/cmd-alacritty-msg.html)，以及 [版本兼容审查](COMPATIBILITY.md)。实际实现按目标版本源代码、手册与原生行为复核。

- Driver.js：[Installation](https://driverjs.com/docs/installation) · [Configuration](https://driverjs.com/docs/configuration) · [Theming](https://driverjs.com/docs/theming) · [项目与 MIT 许可证](https://github.com/kamranahmedse/driver.js)。正式实现固定 npm 版本 1.14.0。

## 10. v1.3 配置工作台（Approved；已合并实现、完整验收仍有缺口）

### 10.1 为什么做
- **Config Doctor**：导入未生效、配置迁移告警等是真实痛点，[#6996](https://github.com/alacritty/alacritty/issues/6996)（29 条评论）、[#7546](https://github.com/alacritty/alacritty/issues/7546)、[#8781](https://github.com/alacritty/alacritty/issues/8781)。让用户知道正在使用哪个文件、为什么没有生效、如何安全恢复。
- **自动明暗终端主题**：[#5999](https://github.com/alacritty/alacritty/issues/5999)（36 条评论）、[#6578](https://github.com/alacritty/alacritty/issues/6578)（16 条评论）和 [社区脚本](https://github.com/shombando/alacritty-auto-theme)；维护者明确指出终端配色自动切换应由外部应用完成。减少用户自行维护脚本。
- **Profiles**：[外接屏字号](https://www.reddit.com/r/NixOS/comments/1fgvsma/)、[Windows Shell Profiles #8503](https://github.com/alacritty/alacritty/issues/8503)、[跨 OS #2142](https://github.com/alacritty/alacritty/issues/2142)、[区分窗口 #8355](https://github.com/alacritty/alacritty/issues/8355)。方便创建和启动不同场景的终端，而非伪造 Alacritty 内核 Profile。
- 这些为样本调查，不代表全社区排名；详见版本固定的[上游手册](https://alacritty.org/releases/0.17.0/config-alacritty.html)。

### 10.2 范围与产品原则
- 六页、统一工具栏、独立预览、Light/Dark 外壳、English/简体中文、可选五步引导原样保留。不新增第七页，不强制创建账号、Profile、导览、后台服务。
- 新增三项均需完整实际读写/回读与原生验证；配置安全优先于便利。默认无网络、遥测、远程上传及后台常驻；不执行未知配置命令。无 Alacritty 仍可做静态诊断和配置编辑；不能确认的功能明确显示未知或不可用。
- **配置文件是事实来源**。应用偏好、Profile 清单和外观策略独立于 TOML。现有 Root/Base/Theme、未知字段、注释、相对导入顺序及用户权限须保留；不改系统文件、不替换符号链接，不绕过只读/Nix 管理。
- 不做终端模拟器、跨平台标签/分屏、运行中终端命令执行器、云同步/账号、在线市场或全量规范编辑器。环境变量及 shell 参数的编辑仅限 Profiles 明确启动设置；不新增任意命令绑定编辑或 IPC 写入，不自动安装 shell/工具。复杂图不安全则提供独立副本或解释，不伪装为支持。
- **发布门槛**：v1.3 的 85 + 38＝123 项均保留各自验收 ID 和状态；v1.4 再增 68 项共 191 项。v1.3 的 38 项完整状态仍 Not run；R6 仅有专项原生与 CI 证据。未满足门槛不得宣布完成稳定发布。

### 10.3 三个主要流程

#### 10.3.1 Config Doctor：配置页
在 Configuration 上方增加紧凑检查摘要，显示当前 Profile、真实版本/平台、磁盘或草稿来源。点击「检查配置」展开结果，按严重性/文件筛选。无有效 root、坏 TOML 和 YAML 亦可从 Open 错误状态独立诊断。默认静态只读，不弹窗、不写配置、不启动终端。

检查项：语法、类型、范围、弃用与版本字段、缺失/只读/循环/超深导入、字段真正有效来源、平台限制、需要重启、已知未支持字段。说明普通覆盖不是错误；原生有效、编辑器计算、运行值分别标明。未安装/未知版本仅在已知规则覆盖内报告；不能保证整个配置正确。Unix 0.16+ 的运行比较沿用用户选择目标的只读 IPC；0.17 未报告绑定则显示未知。

明确修复仅允许已验证且无歧义的单键迁移进入草稿，先展示文件和差异，点 Save 才落盘；外部修改/草稿更换后旧报告与计划失效。无批量修复、无删除未知键。对于语法损坏/路径问题，定位源文件、重选或安全副本，不会假装能自动编辑全部 TOML。

旧 YAML：选择文件 → 只读扫描导入链 → 使用真实安装 Alacritty 官方工具对隔离副本 dry-run → 查看逐文件输出、语义/文本差异与损失警告 → 明确另存到全新目录 → 验证重读 → 可选打开副本。原 YAML 和原导入不改动；未经同意不设成默认配置。CLI 缺失、超时、不能安全迁移时不生成假成功。

#### 10.3.2 自动明暗终端主题：Themes 页
在现有主题筛选上方放「终端配色：手动 / 跟随系统」设置行。默认手动。跟随系统后选 Light & Dark 配色，独立试览、编辑颜色槽；选择时 Save 立即可用而外壳 Light/Dark 切换不触发 Save。第一次保存先展示精确受影响文件、差异、备份、管理范围。

每个可管理的配置根有独立策略与专用 color-only active 文件，原始主题、非颜色数据和绑定不变。默认严格模式下，系统事件只原子更新应用管理的 active 文件（已完成首次显式 import 保存后，Root 本身无写入或 mtime 变更）；Root 自身覆盖、共享路径或复杂/不可写图无法安全实现时给 Doctor 诊断，不强行覆盖。无 IPC 不影响磁盘切换，但不得宣称终端已确认；live reload 关闭提示完全重启终端进程，不擅改开关。非活动槽保存不改变当前终端。原主题未设置字段按实际继承/默认计算，不增量混色。

**2026-12-31 09:43 UTC 追加批准：首次导入后的原生热重载兼容。** 第一轮真实 Linux CI 表明 active.toml 与系统/应用状态可正确切换，但原先已运行的 Alacritty 窗口没有收到新来源的重载。Alacritty 0.15.1/0.16.1/0.17.0 上游 watcher 的路径集合重启判断存在缺陷；新增 import 后可能仍只监听旧文件。默认选择「严格（仅 active）」：首次保存时清晰提示完整退出并重新启动受影响的 Alacritty 进程一次（只新开同一进程的窗口不可视为重启），此后由正常文件监听生效。不能自动退出/杀进程或替用户重新启动。

可在高级项显式开启「兼容通知（Root mtime）」；默认关闭、按当前唯一可写 Profile 单独确认和持久化，旧策略/新 Profile/导入不隐式开启；展示准确 Root 路径、仅更新时间戳的副作用以及撤回入口。仅成功提交真实 active 色彩改变且 live reload 已开启、目标已核验时，在原文件上用安全文件句柄更新 Root 修改时间；严禁重写、替换 Root 或修改其内容、文件身份、权限、导入、预设和非颜色数据，不调用写入 IPC。前后校验 Root SHA256、真实文件身份/权限及策略归属；系统自身的 ctime 等元数据联动不等于内容修改。遇外部改动、未知/只读/链接或身份不匹配、忙碌草稿、失败等，拒绝/暂停通知，保留磁盘状态与最后成功数据，提示手动重启/修复。重复/无变化事件、预览或仅非活动槽变化不得更新 Root mtime。通知成功仅表示尝试触发原生文件监听，不能冒充已验证的终端颜色；只有实际选定终端的只读查询/观察证据才可确认。验收沿用 AUTO01–12，须真实覆盖严格模式一次完整重启后与兼容 opt-in 不重启的旧终端，覆盖 ≥10 次真实 OS 切换及准确目标窗口。

前台默认仅程序运行期间监听；后台托盘运行和登录启动各自显式启用，默认关，Quit 即停止。软件停用期间不写，重新启动读取当前 OS 状态。重复事件不写相同模式；存在未保存草稿、备份恢复、外部改动、权限/版本不确定则暂停，重新验证后只应用最新系统模式。暂停保持当前色；关闭时选择恢复启用前配色或保留当前配色并解除管理。系统信号不可用时明确手动兜底。应用明暗与系统实际外观与终端主题三者独立。

#### 10.3.3 Profiles：顶部选择器 + Configuration 管理
顶部当前文件入口增强为 Profile 选择器，第一项固定为 **Default / 系统默认（锁定）**，始终置顶且不可移除、改名或换绑为任意路径；用户可编辑实际可写配置、复制为独立 Profile。Default 含义是 Alacritty 自己的默认加载机制，不是把某个自定义 Profile 强制设为默认。搜索、最近、全部、Manage；单独 Launch。切换表示编辑目标，不会启动终端或强制替换默认配置。保留 Open 原有入口。首次不迁移/登记、不强迫新手学新概念；只读探测既有默认配置，Default 是内置逻辑入口而不是新建文件或外部登记。没有实际配置时显示「使用 Alacritty 内置默认值」，可主动选择创建配置（仅用户可写且符合原生发现规则的路径，列明目标和差异并确认）；不自动写文件。损坏、缺失引用、只读、权限异常由 Doctor 诊断；不静默重置、不偷偷换文件。

管理支持：新建空白、深复制当前已保存配置、登记已有 TOML；高级共享基线只在可安全表达的情况下创建独立 root/自有 overlay，共享源只读。名称、描述、实际 root、来源、状态可查看/重定位；改名只改清单，移除只取消登记并停止其自动策略，不删用户文件或关闭终端。缺失/只读/同路径别名明确阻止重复或提供修复。空白配置和复制需显式目录及确认；完整导入图复制、原文件哈希不变、失败不登记。

切换/重载/关闭使用全局保存、放弃、取消；目标加载失败保持旧会话，异步请求以 Profile/根路径/版本戳隔离。重新打开应用恢复最后成功加载的 Profile；初次启动或已登记的最后 Profile 被移除时回 Default（如果磁盘缺失/损坏，显示对应状态，保持 Open/Doctor 恢复入口，不伪造成功）。未保存草稿不偷偷持久化。独立预览仅显示当前 Profile 草稿。

Default 启动使用真实 Alacritty 可执行文件及原生默认发现规则（不带 --config-file）；自定义 Profile 明确使用独立 root 的 --config-file，二者均先显示启动参数，启动前复查发现结果，异常不得默默以 Alacritty 内置 fallback 冒充已加载自定义配置。工作目录可设置，实际探测可用的系统默认 shell 或不同 shell，例如 Zsh、Bash、PowerShell、Git Bash、WSL；机器未安装的不虚构。shell program/argv 和 env 高级设置显式编辑且在首次或变更/导入后复核，不通过 shell 拼接命令。Launch 的脏草稿处理为保存后启动 / 已保存配置启动（保留草稿）/ 取消。启动失败与进程发起、真实窗口确认分开显示；不承诺聚焦、终止或改变已有终端窗口。

跨机显式导出、导入自包含目录包（非账号同步，支持相对导入和 manifest）；源文件与目标碰撞不覆写，无法复制依赖则先诊断；环境变量敏感值默认排除、所有可能敏感项预览；不能声称检测所有秘密。导入不恢复自动运行授权或启动，需重新确认。

### 10.4 成功定义
1. 不懂 TOML 的用户能在三次以内的明确动作看到有效来源并预览安全建议；不自动修复。
2. 系统明暗变更可重复切换 ≥10 轮，无重复写、无原文件损失；在支持的 native OS 上验证实际终端；不支持环境有合理兜底。
3. 两个不同 Profile 独立保存、恢复、实际启动，经重复快速切换无串写、无错误窗口。
4. 标准验收：固定版本、临时配置树、真实 Tauri、真实 Alacritty、平台矩阵和哈希，不以浏览器示例通过代替 native 验收。

### 10.5 已批准产品决策
- 保持六页，把 Doctor 归入配置、Auto 归入主题、Profiles 归入顶部与配置管理。
- 默认手动、前台策略；托盘与登录启动是独立可选项、只有明确启用才持续监听。
- 原件零自动迁移，所有修复有差异与显式保存；Profile 移除不删除文件。2026-12-31 UTC 产品负责人确认新增固定 Default（系统默认）入口，不可移除；自定义 Profile 不改变系统默认。
- 独立 Profile 和明确共享基线、离线目录包、shell/cwd/env 启动设置都列入本次验收；如果决定删减，先调整 PRD 与验收矩阵，不能交付占位。
- 2026-12-31 09:43 UTC 产品负责人批准可选 Root mtime-only 兼容通知，默认严格模式；保留所有数据和权限保护及原 123 项验收 ID，见 §10.3.2。
- **2026-12-31 07:50 UTC 产品负责人明确批准全部 PRD，冻结范围并进入开发。先提交单独文档 PR；不直接推 upstream master。批准开发不等于批准合并、发布或确认原生验收。**


## 11. v1.4 已批准产品增量

### 11.1 本次目标与决策

让用户真正看见、理解并验证终端配置：从“编辑器预览看起来对”走向“自己安装的 Alacritty 实际显示、正确配置且能安全撤销”。为复杂配置提供可理解来源、实测范围和局部工具，不变成终端模拟器、命令执行平台或全量配置 IDE。

- P0 Native Preview Lab + Font Doctor：先解决原生视觉真实性与字体辨识；不替换原有实时 Web 预览，为其提供独立实际验证。
- P1 Theme Studio：改进阅读性、比较和可移植主题资源；配色功能按版本真实可用，原文件保持。
- P1 Shortcut Studio：在既有键鼠编辑能力上增加默认映射、键捕获和来源/冲突解释，不执行用户绑定。
- P2 Smart Hints：提供受限、安全、可解释的局部模板、规则匹配与原生行为核对，不执行任意命令。
- P0 延续性：完成 v1.3 安装/卸载、真实平台和剩余风险验收；不能以新增功能替代旧版缺口，尤其 AUTO10 原生卸载路径。

不新增账号、远程主题市场、云同步或遥测；不后台采集按键、终端输出或用户命令。不得静默安装字体、修改用户系统配置、删除配置文件、运行不受控脚本、伪装为已经实现 OS 安全沙箱。未支持字段保留原始表示，无占位按钮或模拟成功。本轮批准的明确扩展项从 v1.3 deferred 中移出；未实现前仍不显示其生产入口。其余 deferred 依旧保留。

### 11.2 当前证据与遗留门槛

Master 合并说明功能已进入上游，**不代表所有完整验收项通过或稳定发布已认证**。v1.3 原验收矩阵 123 项（既有85、新增38）保留全部实际状态，新增38完整状态仍 Not run；本轮批准新增 68 个不重复的验收 ID（NPL 14、FD 12、TS 20、SS 12、SH 10），验收总数为 **191 项**。新增状态全部 Not run，旧 ID 保留原先实际状态及证据。完整矩阵见 [全部验收标准](ACCEPTANCE.md)。

精确功能 head b9d9d1c 常规 CI [52950126915](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52950126915) 四 job 全绿；macOS 79、Linux 80、Windows 72 原生测试 Pass，各2 ignored；9 前端测试组、strict lint/typecheck/build、46+3 native-core（174/174 主题）通过。实际 [Linux X11 0.17 GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52950126931/job/163937448199) 主14范围/strict独立7范围均 PASS after cleanup：Guide、主题复制保存重载、只读 IPC、Manual、实际系统 10 次切换、Profiles 草稿切换/启动/深复制/共享/portable/Default 生命周期、Doctor 只读/取消/过期拒绝/显式修复/缺失导入和原图恢复；严格默认一次合成终端完整重启后 10 次真实切换，Root 内容/身份/权限/mtime/ctime 不变；显式 opt-in 兼容通知保持同原生进程/准确窗口，Root 仅 mtime/ctime 变化。实际包构建不是安装后真实 GUI、卸载、签名或公证。净化 R6 证据已归档于 [说明](evidence/v1.3-r6.md) 与 [结构化 JSON](evidence/v1.3-r6-native-evidence.json)，校验内容 SHA256，避免原始临时路径、环境、argv、日志或私有访问链接。

#### AUTO10 独立遗留风险验收（不是已复现 defect）

源代码审查发现登入启动注册位置在应用包外，目前尚无已核实的各包原生卸载清理证据；不能把 in-app opt-out 的结果当作卸载验证。
- 新建可丢弃的真实 OS 账户或 VM，独立 app 配置和 Alacritty fixture；记录 OS、包类型、head、版本、原配置 hash、起始注册与进程状态。
- Windows NSIS / MSI / portable ZIP；Linux deb / AppImage / tarball；macOS 应用删除分别验证。未启动应用时 baseline 无外部注册；tray-only 不登记；启用登录启动应只创建精确 app-owned ID，真实 logout/login 后仅一个正确进程。
- 独立从登录启动仍 ON 的状态卸载，再检查精确 app-owned 外部登记、真实下次 login、进程状态、原配置 hash；无未经授权的监听。另覆盖 in-app opt-out、Quit、外部撤销、重启恢复、错误注册/异名注册不被清除、Windows orphan StartupApproved 状态；不可只先 opt-out 再卸载。
- 无卸载 callback 的 portable/delete-only 方式如不能自动清理，应在独立风险方案中设计显式 cleanup 和可见限制，交负责人评审，不能声称所有平台自动清理。未经授权不更改真实用户环境。AUTO10 完整状态保持 Not run，直到实际证据。
- macOS/Windows GUI、Wayland、旧版本真实运行、权限/并发/失败矩阵、后台行为、安装离线、无障碍、签名和原85完整回归，仍需继续验收。

### 11.3 信息架构与设计：保留六页不扩张

| 页面 | v1.4 增量入口 | 保留 |
|---|---|---|
| Themes / 主题 | Theme Studio：Compare / 对比、收藏、导入与导出、明暗槽提示 | 搜索、筛选、选择即激活 Save、自动双槽及当前主题 |
| Colors / 配色 | Theme Studio 高级：局部对比度报告、受支持扩展颜色 | 原 ANSI/Dim/Vi/搜索/选区等 |
| Window / 窗口 | 无新一级入口；符合视觉 allowlist 的草稿供 Native Preview | 原全部窗口设置 |
| Font / 字体 | Font Doctor 折叠入口，四种字形检查/样例 | 原系统字体与字号/偏移 |
| Terminal / 终端 | Shortcut Studio 默认与来源视图、focused capture、Smart Hints 折叠入口 | 原光标、选区、滚动和键鼠编辑 |
| Configuration / 配置 | 原 Doctor/运行对比/Profiles，可显示本次支持版本、实际验证状态及错误 | 原路径/导入、显式保存、固定 Default |

全局保留顶部 Profile / Open / Reload / Save / Light/Dark / Help；右侧实时 Web 预览新增低打扰 Try in Alacritty，使用明示的真实启动审核，不放在每张卡中。A/B 与高级工具可用抽屉、单独窄屏面板或原有预览弹窗布局；不得伪装跨平台嵌入式原生终端（X11 才有特殊嵌入参数）。页面间共享当前 Profile、GraphRevision、draft、dirty gate、来源 path 和已保存状态。申请更多高级设置的入口只有在功能已实施并按版本适用时才出现。

视觉原则：两套统一 Light/Dark token、同一字体/间距/状态/焦点/表格/按钮/提示；应用色与 Alacritty 被编辑色、系统实际色三者独立。主题样例使用自身颜色，系统外壳不改变 YAML/TOML。English 默认与简体中文可切换、持久化、无混搭；新增真实工具统一翻译和简短错误提示。主操作只 Save 真实配置，Try/Compare/Check/Capture 等次操作不假装写入；取消、空态、错误、无 CLI、无权限、版本不支持、处理中/旧 revision 有清楚分层及可恢复状态。键盘可导航、可见 focus、无外部字体依赖，窄窗与系统字号调整仍有操作入口；不添加自动导览，已有 Driver.js 五步和随时 Help 保留，可在明确低负担时补独立工具提示。

### 11.4 全局跨功能工作流合同

1. 打开/选 Profile → 真实配置与 revision → 用户编辑草稿 → Web 模型同步更新；支持项可触发真实 native Try 或局部验证；不自动 Save。
2. Theme Studio 比较、字体检查、快捷键捕获、hints 样例都不得暗中修改有效 config。应用建议仅经明确接受生成可审查 draft；取消、丢弃后还原已有草稿；当前受管自动主题仅在对应槽/显式 Save 中正确写入，不允许预览改写 active、Root 或触发 mtime opt-in。
3. Native Preview Lab 用严格视觉 allowlist 从已解析有效值生成私有临时配置，无原始 imports、任意 command/hints、自定义 shell/init、环境变量或外部可执行路径。显式 Try 后由受控已知样例启动真实独立 Alacritty 子进程；不是执行用户 shell 或从原有终端采集敏感数据。只核验 owned instance/实际 window；失败/关闭仅清理其自己的产物；不得杀死用户原先终端；源文件 hash/inode/mode/mtime 保持。保留 Profile Launch 与运行中的只读 IPC 的原语义，禁止写 IPC。若 native 不可用依然可用原 Web 模型，明确区分 modeled/native actual。
4. Profile 切换、Reload、外部修改、Save 与原有 writer gate 保持统一。未保存保护 Save/Discard/Cancel 三分支，旧建议/旧预览明确过期并不能串到新 Profile；仅显示上次有效结果不能冒充当前真实结果。无效配置需要配置 Doctor，而非自动篡改真实图或绕过解析。
5. 跨功能互操作：Theme 建议、Font 检查后的显式选择、Shortcut/Hints 规则编辑复用已批准安全草稿与原始字段保留。用于测试快捷键的实际原生窗口只显示已知输入/过滤事件；不允许执行原有复杂 binding 或捕获用户真实终端。Hints 匹配预览仅测试本地固定/粘贴样例，不承诺与原生 wrap/post-processing 一致；不得读取实际用户终端内容。
6. 所有导入资源只按各模块明确允许的格式和字段解码；先显示转换损失/来源与目标文件，冲突/取消无写入，禁止导入可执行代码、env/命令或任意路径；应用后仅 Save 真配置。导出为独立显式操作，文件名冲突先确认，不泄露机器路径、秘密或复杂配置。

### 11.5 四项功能详细规格

#### P0 · Native Preview Lab + Font Doctor（Approved）

**基线：** 上游 master `ad01ee0a50ebb9826989ad434a897306fa3d14e0`（PR #4 已合并）；现有 v1.3 的 123 项验收 ID、状态、未完成项目全部保留。**范围与原型已获批准；生产实施和验收尚未执行。** 主目标 Alacritty 0.17.0 stable，0.16.1 / 0.15.1 回归；不以 0.18-dev 为支持基线。以下新增 26 项（NPL01–14、FD01–12）初始状态全部 Not run，与其他 v1.4 阶段累加，绝不替换既有 ID。

##### 一、用户价值与入口

现有 TerminalPreview（主窗和独立 Tauri Webview）仍然是高响应速度的外观模型，保持现有设计、六页导航、EN/简体中文、应用 Light/Dark、可选五步引导及 Save 全局唯一主保存按钮。用户可以快速试配色/字体，遇到字体替代、Unicode 图形、窗口装饰、透明度或实际字符网格的问题，需要用真正的 Alacritty 渲染来验证，而非盯着网页模型猜测。Native Preview Lab 不是终端模拟器、交互式 Shell 或现有 Profile Launch 的替代品；Font Doctor 不是字体安装器，也不是现有 Config Doctor 静态规则的替代品。

- 在 Preview 头部增加轻量次级动作「在 Alacritty 中试览 / Try in Alacritty」，保留折叠/独立窗口动作；窄窗中在可见的预览抽屉或同页二级入口呈现。默认仍显示「外观模拟 / Appearance simulation」。不自动启动进程或弹窗。
- 打开试览面板后选择来源：「已保存 / Saved」「当前草稿 / Draft」「主题试览 / Theme trial」（仅真正存在未应用的主题时出现）。自动明暗模式的活动/非活动槽分别被标注，当前预览槽与磁盘当前颜色不混淆。没有实际已保存配置时，已保存选项不可用；内置 Default 只标为「内置值模型」，不假称读取了实际磁盘。
- 可选择「对比已保存与草稿 / Compare saved vs draft」，用两份独立冻结来源和两个真实窗口并排观察，最多两个受管会话；不是嵌入两个假终端截图，不宣称可在 Wayland/macOS/Windows 自动定位或嵌入。两窗口的来源、版本、时间、限制和差异在编辑器内有清楚的 A/B 标签。
- Font 页在四种字形设置下加入一个「字体检查 / Font Doctor」折叠区域。首屏只呈现简洁摘要和 Check，展开后看四字形匹配、单码点覆盖、等宽指标和证据。Config Doctor 若发现字体相关异常，可导航到 Font Doctor，不能静默改字体。Native Preview Lab 提供字体样本页预设，Font Doctor 的「在 Alacritty 中试览」复用同一入口与安全机制。
- 所有新增状态源自真实探测或明确标注的评审演示样例；原型可交互但须常驻「设计样例 / 非原生运行」说明。正式版任何未支持、未探测、失败都给具体解释及可恢复路径，不显示占位成功。

##### 二、Native Preview Lab 详细流程

###### 2.1 生成试览计划，不写源配置

1. 用户显式点击试览；获取当前 Profile、RootIdentity、GraphRevision、来源类型（saved/draft/theme-trial/auto slot/builtin model）、对应版本化有效视觉字段。Saved 使用已保存快照，Draft 先安全冲刷当前编辑器内存草稿到原生图的**内存态**（不是 Save），主题试览仅计算视觉差异，绝不转成未确认的实际草稿。已有输入无效、文件/身份或来源解析不确定、导入图缺失/循环等情况，禁止启动与错误来源关联的原生试览，导航 Doctor 或保留模型。仅在显式选择「内置值模型」时可由新的受控默认视觉配置独立启动，仍不把它当用户配置的原生证明。
2. 严格新建视觉 allowlist DTO，不复制原 TOML 文本、不复制 import、不将完整 merged TOML 直接导出。按当前已批准字段及目标版本解析：colors（已支持 RGB / CellForeground / CellBackground、ANSI 8 色组及明暗、允许清除字段）；Font（四字形 family/style、字号和支持的 offset/glyph_offset、builtin_box_drawing）；Window（padding、dynamic_padding、opacity、decorations、显式可控 blur）；Cursor 的可视觉字段及必要的固定样本模式。P1 Theme Studio 实现后，额外视觉颜色字段仍须单独加入并验收 allowlist，不因原文件未知键存在而自动纳入。
3. 默认安全试览窗口有唯一醒目标题「Alacritty Preview · A/Saved / B/Draft · 会话号」，使用应用生成的、适当限制大小的普通 Windowed 窗口。用户配置的 title、dynamic_title、fullscreen/maximized、always-on-top、超大 geometry 等不得隐式造成桌面覆盖或影响其他窗口；在计划中标明被覆盖的值和原因。需要验证特殊窗口模式/尺寸/置顶时，单独明确选择受控测试场景及风险提示，限在本试览进程、不得操作其他窗口；平台实际不支持时保留值但不提供假按钮。
4. 计划明确列出来源、实际二进制路径/版本/平台、将发送给真实 Alacritty 的视觉字段、被忽略/强制安全替换字段、无法已知支持的字段和具体理由。先复查来源 revision（含有效路径身份、磁盘快照和当前草稿版本）再启动，切换 Profile、外部 hash 变化、自动主题槽变化、重新加载、版本/权限变化或异步迟到结果使原计划过期。用户选择来源和确认启动后才创建会话；取消零落盘（包括用户源），不影响原有 Save 状态。
5. 若已启动后草稿修改，窗口标为旧快照并显示「需要重新试览」，不会在用户背后联动进程/文件，也不会自动把旧试览值写入草稿。显式 Refresh 先关闭本模块拥有的旧会话，再基于新的 revision 创建新的隔离配置；A/B 原子计划或明确报告单侧失败并安全清理，不把一个窗口认作双侧成功。

###### 2.2 隔离目录、命令与原生行为边界

- 复用 v1.3 的可信二进制发现/实际 `--version` 探测与文件身份，真实执行前重新核验所选版本和绝对可执行文件；不从任意 TOML 路径、主题包、浏览器字符串推导可执行文件。不自动下载或安装 Alacritty、字体、脚本、扩展。只允许已经探测且通过能力表的正式版本。分别核对 v0.15.1/v0.16.1/v0.17.0 CLI；真实 help/版本不匹配、不确定的发行版行为直接说明，不用下一个未知 PATH 命令代替。
- 每个显式会话使用随机、权限最小化、独占的应用临时目录（不在用户 Root/Base/Theme、preset、自动主题管理目录之内）；生成仅包含合法视觉字段的全新 TOML 及固定的防护字段。按版本生成可接受语法（共同 TOML 1.0 安全子集优先），解析、读回、校验预期语义及有限大小；必要的官方 dry-run 仅针对临时文件，并标为迁移/解析证据而非完整 schema 验证。无 import、用户 shell/program/argv、env、工作目录、任意 command/chars bindings、hints、bell command、debug 外部路径、用户指定日志路径或未解析未知字段。用户目录/文件无内容、mtime、身份、权限、备份变化，连 Auto 兼容通知也不触发。
- 真实进程采用结构化 argv：选定 Alacritty 绝对路径、明确的 `--config-file` 临时路径、固定的 `--title`、`--working-directory` 私有目录、最后 `--command` 指向随应用分发且已验明身份的有限样本 helper。不得经 shell 拼接，helper 不来自 PATH/配置/下载。Windows ConPTY 内层再次拼接命令字符串，含空格/Unicode 的绝对 helper 路径须正确编码并验证 exact child identity，失败时拒绝（详见兼容性 §7）。安全生成配置也明确设置 helper 作为受控启动程序，避免 CLI 防御层一旦异常退回用户 shell。禁止 `--daemon`、`--hold` 持续后置保活、写入 IPC、连接既有终端 socket 或调用原生创建窗口 IPC。试览缺省 IPC 关闭；仅验证环境使用本次独有私有 IPC socket 读取实际配置（0.16+ Unix 支持时），绝不连接原有 socket。
- 环境变量默认最小化，明确允许平台图形会话、用户字体目录定位、语言和必要运行时系统变量；HOME 等可能影响 OS 字体解析的必要键需记录来源与限制，不能因此执行用户 init/profile。剔除用户 Profile env、终端已有 socket/window ID、动态加载注入变量（LD_PRELOAD、DYLD 注入等）、任意 PATH/程序参数、凭据与业务环境变量。若某机器的特殊动态库/字体环境依赖无法安全保留，明确不可用，不默默放宽白名单。程序不主动访问网络；这是应用级隔离试览，不是 OS 安全沙箱，不保证恶意/已篡改的 Alacritty 可执行文件或系统字体引擎无漏洞。
- 不仅过滤用户绑定，还要控制**上游默认绑定/提示**。不能假设空键鼠表就禁用了默认键，因为 Alacritty 将自定义绑定与未匹配默认绑定合并；平台/版本默认项逐一核对。试览生成器明确禁用可创建新进程/窗口、打开外部程序的默认触发（按键、鼠标、各模式），通过目标版官方 `None` action 等真实语义覆盖；显式空提示集合验证不会触发默认 URL opener，关闭 bell command、禁用 OSC52、关闭 selection.save_to_clipboard；禁用/隔离不需要的 clipboard 动作。允许安全切换搜索/Vi/滚动等确实验证过、无外部程序副作用的试览动作，并明确不是在测试用户自定义快捷键。若某目标版默认行为无法可靠封堵，原生试览在该能力组合不可用，不伪报安全。用户主动选择文本可能涉及平台原生 selection 机制，应说明，不自动读/写系统剪贴板。
- helper 为仓库自有、跨三平台、版本固定/许可证清楚的独立小二进制（不借助 Python、shell、Node、用户安装的工具）。随包发布并做架构/签名可用性检查；先验真实绝对路径、文件身份、发布资源完整性，拒绝路径逃逸、链接替换和未知二进制。仅支持离线固定场景 ID（配色/字体、ANSI 宽度网格、光标、搜索样本、安全视觉场景），以及可选的单个经允许的 Unicode 标量参数（例如以十六进制 code point 传递，不接受任意文本/终端逃逸）。样本固定字面 Prompt/Git 示例、四字形 SGR、ANSI Normal/Bright/Dim、CJK、Powerline/Unicode/box-drawing，允许的有限 SGR/必要光标定位序列明确审查；无 OSC/链接/剪贴板协议、shell eval、子进程创建、网络、用户文件或终端内容读取。helper 不接受交互式命令、不回显任意输入；超时、关闭、Ctrl-C 都不得变成 shell。固定输出有上限，无持续刷屏，默认 5 分钟会话 TTL，可显式重新试览（限并发）。
- 状态必须区分「计划待确认」「正在启动」「进程已发起」「helper 已就绪」「真实窗口已验证」「试览过期」「关闭/失败」。进程 spawn 成功不能证明窗口存在或字体/颜色确实生效。helper 确认只允许结构化的本次会话状态通道（例如受保护的单用途握手标记，不采集 PTY），验证 nonce/进程身份；平台可独立验证窗口归属才显示「窗口已验证」，否则显示「已启动，窗口待观察」。不读取用户终端内容、不后台截图、不采集全局输入。用户肉眼确认可记录为用户确认而非自动测量；原生测试在隔离 CI/实机 fixture 中另行采证。
- 进程管理只跟踪本次创建的进程句柄、启动时间/身份、所有者关系与随机会话 token。Unix 使用独立子进程组并校验子代归属（PTY child 可 setsid，须独立验证 helper TTL/hangup 与 owned exact identity，不能假定组 kill 清理全部）；Windows 用只包含试览后代的 Job Object 或等价可靠方式（必须跨平台实测），不得按进程名、标题或全局 PID 列表 kill。用户 Close、退出、切 Profile（可选提示关闭）、超时、启动失败、并发取消时只收回本模块拥有的会话；绝不结束原本的用户终端、Profile Launch 启动的终端或其他人的进程。崩溃遗留清理只作用于可再次可靠确认身份/归属的文件、进程；PID 回收/身份不确定不杀，仅提示。临时目录删除需验证所有权及不可跟随链接，无过期残留敏感日志；Windows 文件占用延迟清理可重试。不得为了「清理」删除用户路径或改现有配置。
- 日志与错误经过结构化来源过滤、大小限制、超时和脱敏，仅保留版本、受控诊断码、来源/会话必要信息，不持久化原始 TOML、env、用户终端输出。用户主动查看的明确文件路径仅本机 UI。原型、覆盖报告、保存状态与真实窗口证据严格分开，无遥测/上传/CDN。

##### 三、Font Doctor 详细流程

###### 3.1 四种字形与匹配证据

- Normal/Bold/Italic/Bold Italic 四张紧凑行，分别列出配置请求的 family/style、显式值或继承/系统默认、已探测候选的实际字体名/face、匹配状态（精确匹配、候选替代、不可确认、未安装/字体不可访问）、数据来源和探测时间。不要根据 Normal 推断其余三个 face 必然存在，不能只查 family 判断 style；正确处理原生未显式设置时 normal family 继承/默认样式。已配置但未安装的值始终显示并保留，绝不自动换成系统字体。
- 复用现有真实 font-kit 系统枚举，增量使用平台原生 API 或可靠字体文件解析器：macOS CoreText、Windows DirectWrite、Linux Fontconfig/FreeType（依赖固定版本并审查许可/体积）。锁定具体 face 身份（文件或系统 handle、TTC/OTC collection index、actual face family/style/PostScript name；变量字体 axes/命名实例只在真实 API 能确定时显示），不得仅用 basename 猜测。通用 family/OS aliases、相同名的多文件、本地化名称、合成粗斜体区分 exact/candidate/unknown；字体集变化、字体文件身份/内容变化、当前草稿/Profile/槽切换后旧报告失效。
- 字体文件仅从实际系统字体发现结果读取检查所需 metadata/coverage/metrics，不递归扫描用户文件，不执行字体文件，不自动下载安装、注册全局字体、修改 fontconfig/OS 字体偏好。受保护文件、坏字体、无法打开/解析时为 Unknown/Failed，可手动重试；大集合用异步限额、取消和缓存（仅 metadata/覆盖结果，以 face identity + 版本/字体目录代次标记，无字体副本或私密文本缓存）；普通编辑/页面切换不阻塞。

###### 3.2 覆盖、等宽与替代边界

- 首屏类别摘要依次为 ASCII 等宽示例、Powerline/Nerd Font 私有区、CJK、Emoji、Box drawing/Blocks；展开看固定且带版本的代表性 code-point 样本（如 U+0041、U+0030、U+E0B0/U+E0B2、U+F015、U+4E2D/U+6587、U+1F600、U+2500/U+2502/U+2588）。按四个已选 face 逐个检查 cmap 到 glyph index（非零/.notdef 区分）、记录可检查项的分母和失败/未知数，使用「选定字形覆盖 x/y」，**绝不称为字体支持百分比或全部 Nerd Fonts/CJK/Emoji 覆盖率**。PUA 映射随字体版本变化，命中不能证明图标形状正确/是 Nerd Font。
- 允许用户粘贴单个 Unicode 标量（显示 U+XXXX 与文本），只在本地用于检查；拒绝 C0/C1、ESC、DEL、未配对 UTF-16 代理项、双向控制/格式控制、行分隔符、任意命令/多行/超限输入；非安全原始字符只可显示码点编号，不发送到原生窗口。有效的 UTF-16 代理对可表示一个补充平面标量（如 U+1F600），须正确接受。组合标记、变体选择符、Emoji ZWJ/旗帜、通用 shaping 和 VS 列表另用受控固定样本视觉试览，明确「单码点覆盖不是 shaping / 字体合成 / 实际字符宽度证明」，未知不伪称失败或成功。Nerd Fonts、Powerline、Unicode 版本不以已存在 glyph 的数量推断。
- 等宽证据先列 API 的固定宽度 metadata，再取同一 face/相同坐标与尺寸下 ASCII 字符的 measured advance（如 i、m、W、0、@），以可复现的单位/容差比较；报告缺字、测量失败、变体实例未知。CJK 双宽、组合零宽、emoji 和 fallback face 不参加 ASCII 固定宽度判定，不把相同 advance 等同原生终端 cell grid。Font Doctor 不自动将 proportional 字体替换成 monospace；可提示明确选择已安装候选并预览。
- OS fallback 可用平台匹配 API 得到候选（每 code point/face 尝试），必须标为「系统候选 / OS fallback estimate」，不冒充 Alacritty 最终采用的 face、真实栅格器或准确 glyph 序列；没有可信 API 就 Unknown。若 Alacritty 的已知版本 log 能可靠提供特定字体匹配事实，仅显示过滤后可证明的字段和版本，不引用未经验证的通用日志行或用户路径/内容。严禁根据网页渲染、字体面板或 IPC 的配置值断言实际 glyph fallback 链。Native Preview Lab 样本供真实窗口观察，自动证明的仅是具体可采证字段（例如确实使用某已配置 family 的原生诊断证据）；观察到的缺字/混宽由用户明确记录为观察，不伪造算法证据。
- `font.builtin_box_drawing` 开启时部分 box drawing/blocks/Powerline 会由 Alacritty 内建绘制；字体文件缺少此 glyph 不等于终端也缺失，开启/关闭分别真实验证。0.17 扩展 Unicode 17 块状字符只按官方源表与实际窗口验证，旧版明确区别。字体面板在单项缺字时提示内建绘制及 fallback 影响；不声称全部 Unicode 内建绘制。
- 建议操作：刷新系统字体列表、查看本机已安装且诊断显示匹配的候选、试览 A/B、可显式选某 family/style 写入当前草稿（与 Font 页原设置同一 handler，正常 Save 后落盘）。无一键全改/批量修复，撤销还原原草稿。用户数据原值/未知 TOML 保留；切主题、扫描/测量、预览、换语言/应用明暗均不触发 Save。应用没有 font fallback 配置编辑器；除官方字段外不得新增虚构 `font.fallback` 等键。

##### 四、验收与交付边界

下面所有新增 ID 初始 **Not run**。现有 123 ID、v1.3 未完成的 AUTO10 安装/卸载与平台全量验收不消失，不被 P0 新增部分证据替代。每行记录目标操作系统/版本/架构、应用 commit、真实 fixture、步骤、时间、实际输出/必要截图与源文件 SHA256/mtime/身份/权限证据、成功和失败结果；离线 core/浏览器模拟/实际原生状态分别登记。正式发布须真实 Tauri 与真实 Alacritty 三个平台的支持矩阵，0.17 主验收，0.16.1/0.15.1 实际回归；未测平台标 Not run，不支持标能力限制并真实验证其兜底。CI 用隔离 HOME/XDG/APPDATA、固定临时文件和安全测试命令，macOS/Windows GUI、Linux X11/Wayland 分别真实观察。0.17 IPC 未返回字段仍 Unknown；不能用 IPC config 值证明像素或字体。签名/安装包与 helper 架构、授权分开验收。

| ID | 验收项与最关键失败分支 | 状态 |
|---|---|---|
| NPL01 | 默认即时模型保留；用户显式 Try 才进入原生，未安装/版本未知/二进制不符均可恢复；无配置显示模型或明确内置值试览，绝不自动创建 Default。 | Not run |
| NPL02 | Saved/Draft/Theme trial/Auto 非活动槽严格辨别来源、待保存状态不变；真实草稿的单项色/字号变化可试览，Saved 实际保持旧值，主题试览未应用。 | Not run |
| NPL03 | 生成实际版本可解析的视觉 allowlist TOML，完整复核源字段/强制安全替换；无原 import、shell/env、command/chars bindings、hints/bell/debug 外部路径；含恶意 fixture 仍不执行其命令。 | Not run |
| NPL04 | 真实已选绝对二进制、结构化 argv、固定 bundled helper、最小环境和唯一临时 cwd；含空格/Unicode 路径正确，链接/替换/版本变更/资源错误/缺依赖安全拒绝。 | Not run |
| NPL05 | 固定有限 ANSI 样本、四字形和 Unicode 样本在实际原生窗口展示；helper 不能变 shell、不会执行输入/子进程/网络；控制字符、超限标量/任意参数安全拒绝。 | Not run |
| NPL06 | 真实 macOS/Windows/Linux 目标版默认键鼠动作及 hints opener、默认新进程/新窗口路径已审计并实际测试禁用（空配置不能作证明）；无写 IPC/OSC52/自动剪贴板修改。 | Not run |
| NPL07 | 实际两个独立真实 A/B 窗口，标签/版本/来源正确、最大并发受控；一侧失败明确报告与清理，不将同一进程/网页窗口当双侧已启动。 | Not run |
| NPL08 | 0.17 三个平台及 X11/Wayland 实际视觉效果：颜色/透明度/字体/字符网格/内边距与安全窗口默认配置，特殊窗口模式经明确选择才试；不支持 blur/装饰等真实门控。 | Not run |
| NPL09 | 准备/刷新/停止时校验 RootIdentity/GraphRevision/外部变化、Auto 与当前草稿/Profile 的竞态；旧计划拒绝、新结果不串页、现有窗口标快照过期；未保存草稿不丢失。 | Not run |
| NPL10 | 用户关闭/窗口关闭/刷新/取消/超时/退出/失败收回所属子代与临时目录；同名其他进程/旧 PID/未知归属完全不动；Windows Job/Unix 子进程实际验证。 | Not run |
| NPL11 | 中断/崩溃恢复、路径替换和文件占用清理安全，旧会话目录身份不符拒绝删除；源 Root/Base/Theme/preset/自动主题哈希、mtime、文件身份/权限及备份不变。 | Not run |
| NPL12 | 进程发起/helper 就绪/真实窗口验证/观察/模型证据分级，原生失败、timeout、CLI output limit 不报假成功；无终端内容、键盘、env、原始日志采集或网络上传。 | Not run |
| NPL13 | 0.15.1、0.16.1 实际 CLI 与 native preview/helper 回归，Linux X11/Wayland、macOS、Windows 各注明实际支持与 Not run；包内 helper 架构/签名/权限/无外部运行时依赖、离线可用。 | Not run |
| NPL14 | 两种应用主题、两种语言、800×600 窄窗、键盘/焦点回退、关闭/过期/错误正常；不影响原独立 Webview、Guide、普通 Profile Launch 和原 123 项流程；不新增第七页。 | Not run |
| FD01 | 四个字形各自实际系统 face 查询、显式值/继承/默认及匹配来源正确；Normal 存在、Bold/Italic 缺失等分别识别，现有原值不改。 | Not run |
| FD02 | 同名/本地化/generic family/集合 index/variable font/合成样式区别，实际 face identity 与候选/未知准确；无法解析、安全权限拒绝可恢复。 | Not run |
| FD03 | 固定样本 ASCII、Nerd PUA、Powerline、CJK、Emoji、box drawing 按每 face 实际码点 cmap 查询，有/无/未知与 x/y 分母正确；参考具有已知覆盖的许可合规 fixture。 | Not run |
| FD04 | 自定义单码点本地检查，有效代理对表示单个补充平面标量时正确接受，未配对代理项、ESC/C0/C1/DEL/双向或格式控制/行分隔符/任意多行/超限拒绝；不执行/拼接输入，不保存用户文本或上传。 | Not run |
| FD05 | 真实母字形 advance/等宽 metadata 和测量容差、比例字体与固定宽度 fixture、双宽/零宽/缺失字符正确隔离；不能由 CSS 判定真实终端。 | Not run |
| FD06 | 实际平台 fallback API 可证时才列候选，版本化匹配日志只展示受控证据；无可用 API/真实最终 face 未确认时 Unknown，不伪报 Alacritty 最终 fallback 链。 | Not run |
| FD07 | Emoji ZWJ/组合和 VS 样本只能作原生视觉观察，单码点命中不等同完整 shaping；不同 Nerd Fonts 版本/PUA 字形差异不宣称通用支持。 | Not run |
| FD08 | `builtin_box_drawing` 真开关、0.17 内建字符与旧版差异在实际窗口验证，文件缺字但内建可见的分支不标错误；0.15.1/0.16.1 回归。 | Not run |
| FD09 | 用户显式采用已安装候选仅改变当前正确 face 草稿；取消/单项撤销/实际 Save 回读、未知字段及其他 face/Profile/主题原样保留；不创建虚构 font fallback 键。 | Not run |
| FD10 | 慢字体枚举/坏字体/字体集变化/路径身份改变/外部编辑/切 Profile/Cancel 均中止或过期，缓存有限且不会串 face，离线不阻塞正常页面。 | Not run |
| FD11 | Font Doctor 与配置 Doctor 导航、Native Preview Lab 复用实际样本；标清所选 face、系统候选、模型、真实用户观察、证据来源，未安装原生程序仍能做本地支持的静态检查。 | Not run |
| FD12 | 三平台原生字体查询与测试用许可字体覆盖证据；双语两主题键盘/窄窗/焦点，字体不自动安装/下载、无数据上传、扫描/试览不触发 Save；原 Font 功能完整回归。 | Not run |

##### 五、阶段任务与依赖

- **D14-P0**：范围/约束/两个入口的交互原型、明暗/双语、失败态评审，批准后合并 canonical 文档；无生产代码/依赖变更。建议评审原型默认以 Web 模拟说明，展示「已保存/草稿」差异、待确认计划、模拟状态卡；Font Doctor 展示每 face 相同字符的覆盖样例、系统候选与 Unknown。
- **S14-P0**：先定义冻结的来源版本戳（Saved/Draft/Trial/Slot/Builtin）及视觉 allowlist、版本/平台能力、session/resource ownership、错误 DTO、真实 fixture；复用 graph 单写者、源 hash 检查、原生探测，不把隔离输出放入普通 Save 事务。先审计 helper 与三版默认 bindings/hints 行为，保护契约通过后继续。
- **NPL-B**：原生进程创建、环境过滤、helper 打包与 ownership/cleanup、跨版本安全临时配置、真实启动/失败和 TTL；与 Font Doctor 的独立字体诊断后端并行。
- **FD-B**：字体枚举/确切 face/coverage/metrics/取消与缓存、OS fallback 候选适配、固定字符及测试字体许可，不依赖 NPL 才能提供静态诊断。
- **NPL-UI、FD-UI**：待共享 DTO 冻结并行；页面结构/Token/键盘与安全确认，严禁使用 mock 填生产工作流。FD 的原生试览入口依赖 NPL 受控 helper。
- **X14-P0、V14-P0**：交叉 Profile/Auto/Save/Guide/项目既有版本回归、完整 26 项增量验收、三平台真实窗口/进程安全/包与 helper 验证。通过本阶段验收再推进 P1；P1/P2 若增加视觉字段或试览场景必须单独更新 allowlist 和自动化证据。
- 每个实现任务独立 worktree、明确文件 ownership、验收 ID、日志命令；无工作区串写。维护者已批准 PRD/原型；先同步仓库 active docs，再按阶段开发单独功能 PR，未验收不合并/发布。

##### 六、可溯源依据（正式实现需按固定版本复核）

- [Alacritty 0.17 CLI](https://alacritty.org/releases/0.17.0/cmd-alacritty.html)：独立配置路径、明确命令、X11-only embed；采用独立 native 窗口而不是宣传跨平台嵌入。
- [0.17 配置手册](https://alacritty.org/releases/0.17.0/config-alacritty.html)、[0.16.1 CLI](https://github.com/alacritty/alacritty/blob/v0.16.1/extra/man/alacritty.1.scd)、[0.15.1 CLI](https://github.com/alacritty/alacritty/blob/v0.15.1/extra/man/alacritty.1.scd)。
- [0.17 UiConfig 原生默认 bindings 合并与默认 URL hints](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/ui_config.rs)：过滤自定义键不等于禁用上游默认行为；必须实测三个版本/平台的防护。
- [Nerd Font 缺字 #8050](https://github.com/alacritty/alacritty/issues/8050)、[Unicode glyph #6867](https://github.com/alacritty/alacritty/issues/6867)、[WezTerm 字体相关诊断思路](https://wezterm.org/config/fonts.html)：社区真实痛点和其他工具的设计参考，不推断 Alacritty 实际支持其他终端的配置键。
- [CoreText glyph API](https://developer.apple.com/documentation/coretext/ctfontgetglyphsforcharacters(_:_:_:_:))、[DirectWrite GetGlyphIndices](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritefontface-getglyphindices)、[Fontconfig 开发手册](https://fontconfig.pages.freedesktop.org/fontconfig/fontconfig-devel/)：各平台具体能力须落实到实际调用与 fixture，名义 cmap 对应关系不能等同实际渲染、shaping 和替代字体。

#### P1 · Theme Studio 配色工作台（Approved）

**基线**：上游 master `ad01ee0a50ebb9826989ad434a897306fa3d14e0`；继承 v1.3 已批准 PRD 与 123 个验收 ID、固定 Default、配置图来源/事务、Auto 两槽/授权规则。2027-01-02 产品负责人已批准本模块评审及分阶段开发。TS01–TS20 全部 Not run；本次冻结活跃文档，旧 ID 状态、真实证据不覆盖，未授权自动合并或发布。主验收 Alacritty 0.17.0，0.16.1/0.15.1 原生回归；0.18-dev 不作为支持承诺。

##### 1. 产品目标与边界

把 Themes / Colors 从“挑一个好看的主题”升级成离线配色整理工具：**收藏 → 同屏对比 → 检查可读性 → 按目标导入/编辑 → 审阅后保存**。新人仍可按熟悉的选择、预览、Save 流程完成；高级工作台按需出现，不新增导航页或引导步骤、不把专家控制堆在首屏。已有 174 套预设及来源筛选保持；应用明暗与终端配色、Auto 系统偏好仍独立。

不做在线市场、账号、网络下载/导入 URL、自动配色安装、任意脚本/命令导入、端侧最小对比度运行时拦截、强制自动纠色、任意 ICC 色彩管理器、终端模拟器、全量主题配置格式。博客/社区案例是痛点样本，并非全社区需求排名。软件界面 WCAG AA 要求保持；用户终端色板的对比度报告是建议，不拦截用户选用低对比度主题。主题的浏览器样例是模型，不冒充真实 Alacritty；Native Preview Lab 后续提供受控原生样例时复用其隔离合同，不自建 Shell 执行入口。

##### 2. 信息架构与交互

| 页面/区域 | 新增内容 | 状态与动作 |
|---|---|---|
| Themes：筛选条 | 收藏筛选（Favorites）、原有来源/排序、每张卡可切换收藏；单独 Compare 按钮；轻量 Import / Export 二级操作 | 收藏是应用本地偏好，不修改 TOML、不标为未保存；同名不同路径/来源独立，缺失收藏可取消或重新确认实际文件；不删原主题。保持原卡片选择→试览/Save 的 v1.2 语义。 |
| Themes：Compare 抽屉/并排 | 左右 A/B 分别选当前已保存、明确的当前草稿、实际主题文件或明确指定的 Auto 槽；相同固定终端样本、同样字号/场景，交换 A/B；差异数量、实际来源与缺失/继承标记 | Compare 纯读取/计算，不自动切换编辑目标或触发 Save；“采用 A/B”才进入当前目标草稿。关闭/切换 Profile 清除比较视图（保留普通草稿）；来源变更或读取失败标过期/不可用，不偷偷换同名主题。 |
| Colors：可读性 | 默认主背景上的前景文本、ANSI 颜色等简要状态，展开查看明确样例组合、比值及来源；可筛选低比值，跳到对应现有颜色字段。“试用建议”仅明确生成可审阅草稿，逐处撤销 | 无假分数、不批量自动修正，不阻止低比值 Save；透明背景/动态颜色在同组显示不确定原因。 |
| Colors：高级 | 256 索引色板（0–15 链接现有 ANSI Normal/Bright；16–255 显示默认/显式/实际来源，可逐项覆盖、还原继承），Hints 配色、行位置指示、底部栏配色及场景样例 | 高级默认折叠；数字/HEX 键盘输入与原有选色器统一；编辑具体字段、撤销、保存、回读；不增加虚假 Alacritty 颜色字段。 |
| Themes：导入导出 | 选择本地文件 → 安全解析 → 语义/映射/损失/未提供值 → 预览 → 明确新建本地 color-only palette；Export 选择来源/格式/新路径，损失审阅后另存 | 不自动应用到当前配置、不自动绑定 Auto 槽。任何活跃配置改动仍走唯一全局 Save；独立库文件创建/导出是另一个明确确认的文件动作且不清除已有草稿。 |

全部使用既有 4px 网格、语义 Token、52–56px 工具栏及紧凑设置行；收藏图标有可读名称/选中状态和焦点，颜色/对比度警告同时有文字与符号。明暗两套外壳及 EN/简体中文完整，800×600 比较视图纵向可切换/滚动而非横向溢出，Esc 关闭且焦点回到触发控制；Tab/Enter、系统减少动效偏好。任何用户选择的低对比度终端主题不影响软件控制本身的 AA。当前 Profile/槽目标仅在必要位置短标记，不重复头部信息。

##### 3. 色板合同：来源、版本、语义

###### 3.1 PaletteSnapshot（设计合同，非最终代码）

建议冻结后设 DTO：`PaletteSource{kind,id,canonicalPath?,fileIdentity?,profileId?,rootIdentity?,graphRevision?,slot?,sourceRevision?,sha256?,name}`，`PaletteSnapshot{source,version,explicitFields,values,resolvedFields,provenance[],validity,warnings[],losses[]}`。区分原始显式值、未知未编辑字段、继承/原生默认、有效值和实际运行时观察。收藏记录是 app-data 元数据，保留来源稳定 ID（内置/本地预设来源和规范化路径/实际文件身份；本地文件同名不合并），不保存原配置敏感内容，不把固定 Default 改成某个主题。合法的应用内原子 Save 可能替换 inode，收藏仍以同一已授权逻辑主题 ID 保留并更新身份；外部替换/别名变化标记来源已变更，比较与写入计划重审，不能悄悄绑定到不同归属文件。原子持久化 schemaVersion、有损坏恢复提示，别名/重定位必须明确解析/确认，不依赖 basename 猜测。

使用共用 GraphRevision、raw AST、路径与文件身份保护、单写者事务、草稿持有 gate；比较结果、对比度建议、导入/导出计划全部绑定来源/目标及 revision。用户切换 Profile、槽、重新加载或外部变化，异步旧结果、旧确认计划失效。根图不完整、只读、共享归属不明、多个 Profile 冲突，保护原件并可导出独立配色或引导 Doctor。禁止静默 flatten Root/Base/Theme 或未知 import。非目标文件原字节、mtime、身份、权限不变；精确复读后才 Saved。

###### 3.2 完整 256 色及索引字段（已核对三个目标版本源代码）

- 显示 0–255 共 256 项；0–7 normal、8–15 bright，编辑跳转原有 ANSI 控件，严禁把 0–15 写入 `colors.indexed_colors`。**仅 16–255** 可覆盖索引；官方手册文字称 16–256，但 Rust `ColorIndex(u8)` 拒绝小于 16 且 256 不能进入 u8，必须按代码及原生验证为准。拒绝 15、256、负数、小数、非数、无效 RGB；不截断、不 clamp。
- 无显式覆盖时 16–231 默认 6×6×6 RGB 立方体，单通道 {0,95,135,175,215,255}，索引 16+36r+6g+b；232–255 灰阶为 8+10(i−232)。标记“原生默认/计算”，不自动物化 240 项，不把 runtime OSC 动态值误认为持久化预设。
- 原生字段为 `colors.indexed_colors = [{index=16,color="#RRGGBB"}, ...]` 或等价 TOML 表数组；新写采用兼容目标版本的语法（0.17 TOML 1.1；旧版避免 1.1-only）。三版原生 display::color 中用 `iter().find`，**实际合并后重复 index 第一条胜出**，不同于一般标量最后覆盖。import 图数组按原生顺序拼接，不按名称/色值重排；重复同文件/跨文件显示所有行、位置与实际胜出来源。新建禁止重复 index；已存在重复/坏行/未来未知字段保留原始表示和顺序，Doctor 明确诊断实际覆盖/不确定，不以去重/重写整表修复。
- 更改有效项优先修改其可写原归属行；删除仅删除用户明确选定的可写行，审阅将回退到下一条同 index 或原生默认的结果。继承的首个有效行只读时，不得新增一个必定被遮蔽的“覆盖”而显示成功；提供安全独立副本。数组内已有无法解析的值可能使原生整项退回，显示“不确定/需 Doctor”，不猜测生效结果。
- `colors.hints.start/end.foreground/background`：固定 RGB 或 CellForeground/CellBackground；start 是 hint 标签首字符、end 是后续字符，不改变 hints.rules/regex 或动作；保留符号值并显示按固定样本单元格实际解析的效果（与 Smart Hints 共用只读样例）。默认由目标版本实际字段提供。
- `colors.line_indicator.foreground/background`：固定 RGB 或独立的原生未设置/明确 `"None"`（已核实手册）；None 前景=primary.background、背景=primary.foreground，表示搜索/Vi 历史位置指示，不能当作 CellForeground/CellBackground。
- `colors.footer_bar.foreground/background` 为独立 RGB 可选项；省略时源码分别取当前 primary.background/primary.foreground，**不是固定默认 RGB**；新输入“跟随反向 Primary”优先移除当前明确归属键使真实继承生效；只有原生三版验证后才使用显式 None 字符串作为写法，已存合法值保留。不是 hint label，也不是命令输入功能。实际来源有上层固定值遮蔽时，显示“当前实际值/取消覆盖将继承”，必要时拒绝无法表达的重置。
- 未知版本/未安装：可对已知色值做本地静态预览、收藏、纯色文件转换；新值的写回需用户明确目标版本（按已验证兼容语法/字段），未知版本限制保持 v1.3；损坏原配置不擅自修复。

###### 3.3 Contrast Advisor 透明度与终端动态边界

用 W3C WCAG 2.2 风格的 sRGB 相对亮度比：各 8bit 通道 c=C/255；c≤0.04045 时线性 c/12.92，否则 ((c+0.055)/1.055)^2.4；L=0.2126R+0.7152G+0.0722B；比值 (Lmax+0.05)/(Lmin+0.05)，1–21。内部精度判断阈值，展示例如 4.48:1，不四舍五入跨阈值。一般正文建议 ≥4.5:1；选择性展示 ≥7:1 更高目标；3:1 仅已知大文字/非文本场景的参考，不虚称任意终端文字符合 WCAG AA。既有软件界面自身 AA 验收不变。

固定组合：primary FG/BG，normal/bright/dim 及主 dim/bright foreground 对默认背景，明确 draw_bold_text_with_bright_colors 场景；普通/Vi 光标及选区、搜索匹配/焦点、hint start/end、行位置指示、footer 样例；用户选择两种索引色作为独立样例。符号 CellForeground/CellBackground 按选中样例单元格实际前/背景解析，动态关系不具唯一结果时标“示例/Unknown”，不把默认 primary 填成确定结果。区分前景文本可读性与装饰/空块颜色；不以 ANSI black 对黑背景一行低分给整个主题误报“不可用”。

`window.opacity` 低于 1 时，默认背景真实颜色还取决于桌面/compositor、blur、显示色彩空间；`transparent_background_colors` 决定非默认单元格是否也透明。报告默认区分“配置 RGB（假定不透明）”与“实际背景未知”；可选本地用户指定纯色测试背景用于标注的合成估算（不读取桌面、不抓屏、不宣称与真实 compositor 一致），不能据此保证真实对比度。终端应用可设置任意 24-bit true color/索引或 OSC 动态颜色、反相/字体样式/运行态覆盖，不在有限样例保证之内。用户可明确采纳一项建议色（展示旧值→建议值、目标比率、影响场景；默认只建议目标配色的固定前景色：在可确定的不透明 sRGB 样例上向 #000000 或 #FFFFFF 作离散 8bit 渐进搜索，取满足目标阈值且与原值 RGB 距离最近的候选（相同距离按确定性固定顺序）；显示可能的色相/饱和度变化，不保证视觉偏好，动态/透明未知或受保护值不生成可写建议），仅作为可撤销的草稿，非必要“自动修正全部”不在范围。没有任何虚构的 Alacritty `minimum_contrast` 选项，不改用户字体/透明度、不向终端发 IPC 配置写入。

##### 4. 离线导入导出：字段映射与损失合同

###### 4.1 安全解析/转换

只允许用户选中的单个本地文件，内容校验而非单凭扩展名；原文件始终只读，限制 2MiB/源（与现有图约束对齐）、深度 32、条数 4096，XML/plist 的重复键、二进制/对象尺寸上限、JSON/JSONC 重复键、数字范围/NaN/Infinity、TOML AST 解析错误定位；使用经过审查、锁版本的本地解析器，本阶段不实现。XML plist 接受标准 Apple plist 格式（官方 DOCTYPE 可识别；绝不解析外部实体/远程 DTD，不联网），拒绝自定义实体/递归扩展/异常嵌套、NSKeyedArchive 对象执行；支持普通 XML 和合法二进制 plist dictionary，解析器若不能证明安全则拒绝相应输入并说明如何导出标准文件。不执行内容、不访问文件中声明的路径/URL、不跟随未授权 imports、不自动联网/下载依赖。预览不写任何文件；源变化、目标路径存在或安全检查失败，计划失效。原件 hash/identity/mtime/权限不变，异常不覆盖/不创建空定义。

| 格式 | 支持的范围与确定映射 | 损失/冲突与明确处理 |
|---|---|---|
| Alacritty TOML | color-only `[colors]`（可含点键/inline/表数组）；实际选择的混合 TOML 可在“仅提取已知配色”后得到明确列出的颜色片段，RGB/符号、可选/默认、indexed 数组顺序，以及本版支持的 hints/indicator/footer 等。导出可选“显式配色”或“有效可携带快照”，明确两者不同；后者按已验证继承结果或原生默认物化必要字段，不保留依赖路径，不导出运行态动态值。 | 绝不复制/跟随 import、env、shell、键鼠/hints 动作、font/window 等非色字段；未知 colors 键保留在原文件且列为未支持/未转换，混合主题提取不替换原主题、非色内容不丢。独立快照若无法确证真实继承/非法数组则拒绝“有效导出”；不隐性补白/黑或覆盖当前。TOML 色片段可对支持字段往返等价，不承诺逐字或完整配置无损。 |
| iTerm2 `.itermcolors` | plist 颜色 dictionary；`Ansi 0 Color`... `Ansi 15 Color`→normal/bright；Foreground/Background Color→primary；Cursor Color、Cursor Text Color→cursor.cursor/text；Selection Color、Selected Text Color→selection.background/text（固定 RGB）。可选 Light/Dark 后缀实际存在则显式选中一个 variant，缺失项只回退无后缀通用值、列明来源，绝不默默取另一 variant；两槽分别明确导入。输出标准 XML plist，颜色字典 sRGB，R/G/B=byte/255，Alpha=1。 | sRGB 有限实数通道 0–1→确定 round(c×255) 的 8bit 值；缺失 Color Space/legacy Calibrated 只在明确选择“按 sRGB 近似解释”后转换并标损失；非 sRGB/P3/嵌入 ICC/未知色域无经验证本地变换时拒绝该 palette 或要求用户先提供 sRGB 版本，不能静默按 sRGB。Alpha 缺失按本次输出不透明明确标注未提供；Alpha≠1/精度压缩显示损失；仅用户明确同意丢弃 per-color alpha 时转换为不透明 RGB，绝不把某颜色 alpha 自动应用到 window.opacity。Bold Color（行为依赖 iTerm2 设置）、Link/Badge/Cursor Guide、接近似动态颜色等不做假映射。 |
| Windows Terminal JSON | 独立 scheme 对象、scheme 数组、或显式选择本地 settings.json 中 `schemes` 列表（只读解析，支持规范 JSON 及安全 JSONC 注释/尾逗号，不用 Regex 剥字符串）；多方案先选一个（显示文件内索引，重复名称区分）。官方 `name` 为显示元数据；foreground/background→primary、black/red/green/yellow/blue/purple/cyan/white→normal（purple↔magenta）、brightBlack/.../brightPurple/.../brightWhite→bright；可选 cursorColor→cursor.cursor，selectionBackground→selection.background；`#rgb` 扩为 `#rrggbb`。输出单一 scheme JSON 对象（便于用户手动加入 settings），不写真实 WT settings.json。 | 不读取/执行 profiles、commandline、actions、startingDirectory、env 等逻辑，不显示其中值，仅列未转换分类。可选字段缺失保持缺失/目标继承，不臆造 WT 选区文字或 cursor text；不接受未文档化 8 位 alpha HEX，说明目标可用格式。字体、透明度、主题模式、索引扩展等没有标准 scheme 映射，不转换。 |

跨格式导出采用**保守交集**：主色 + 16 色必须能从选定来源及确定的默认/继承中解析为有效 RGB；如果未给出必要颜色且不能确定，要求明确选“使用已验证目标默认”/补齐或取消，预览标清值的来源，绝不默默补齐。源与目标可明确选保存态、草稿或管理槽；导出具体固定 RGB 来取代动态 CellForeground/CellBackground 时，展示选定单元格样本与“符号语义丢失”，需要明确同意；不确定时省略可选字段，必要 iTerm/WT 字段无法有效表达则阻止导出。Dim、扩展索引、Vi 光标、search/hint/indicator/footer、透明背景策略、bold 行为、未来字段不在标准外部 scheme 交集中；列出每类的损失或近似，不宣称跨格式无损。导出独立文件不保存/清除活跃草稿，不改变 Profile 或 Auto 权限。

###### 4.2 文件事务及 Auto 槽合并

- Import → 只读映射清单（成功、未提供、丢失、近似、阻塞）→ 目标色板名称与独立**新文件**路径 → 用户确认创建；使用明确可写的现有自定义色板目录、唯一 ID/冲突后缀；拒绝 symlink/reparse/硬链接、Nix/store、系统/预设/别的 Profile 根等受保护目标；新建原子 no-clobber、失败清理本次新建，回读有效 TOML 后进入本地自定义库。若用户只要比较，可不创建任何文件。
- Export 先确认格式与新文件绝对路径，源/已有输出不覆盖；即使同名也提示新名称/其他位置，不自动改名覆盖。先生成安全暂存（同文件系统）、复验来源 profile/root/slot+hash/identity，原子创建、重新解析目标并对照映射。不得把导出当作 Profile 导入或运行授权；无网络，不落原始敏感配置日志。
- 采用比较/导入/建议颜色是对**当前目标**显式操作：手动模式走原归属及全局草稿 Save，必要时复制预设；Auto 模式明确 Light 或 Dark，不把 ordinary Theme/Colors 写入管理文件外的目标；非活动槽 Save 只更新该槽与其备份，active 和 Root 内容及 metadata 均不变。活动槽 Save/合法恢复仅在实际内容改变时以完整 color-only snapshot 原子替换 active；保持 v1.3 pause/resume/外部冲突、严格仅 active 及用户已确认的 Root mtime 兼容通知规则（后者仅显式 opt-in、live reload true、实际成功 active 变化，身份/权限/字节不变）。导入/复制不携带自动策略、后台和 mtime 权限，不改系统信号。共享/Root override/混合来源无法完全安全分离时拒绝，不作增量叠加或强行重排行为。槽色板中有效 16–255 索引与全部新增颜色字段都进入快照语义检查；未知 color 子字段原样保护旧用户文件，无法安全快照则提示原因。

##### 5. 实施与验证拆解（文档冻结后启动）

依赖：S14 共用版本/来源/事务与错误 DTO 冻结；P0 Native Preview Lab 独立的视觉-only安全样品合同（可并行但不是 Theme Studio 基础功能的阻塞项）。P1-TS-A 后端索引与新增字段 + provenance（先核对三版本 parser/runtime、数组合并）；P1-TS-B 离线 parser/mapping/import-export 事务与 loss DTO；P1-TS-C Favorites/Compare/Contrast 前端可独立，只使用冻结 DTO 与统一 Token；P1-TS-D 整合当前 Profile/Auto slot/全局 Save/Doctor，禁止其他 UI 绕 native 写入；P1-TS-V 真实多版本与平台测试、文档与回归。可分工作树并行，公共模型/保存入口单一集成负责人。

自动化验证：色值与 W3C 公式边界、sRGB/8-bit 往返、颜色来源/重复项/缺失、JSON/JSONC/plist/TOML 序列化与未知字段、恶意/损坏输入、源目标碰撞与回滚、快速切换 root/slot、Auto dirty/backups。真实 native Tauri：实际文件选择、审阅、创建/保存、重读、生效；固定隔离合成配置与真实 Alacritty 0.17/0.16.1/0.15.1；本地固定且有边界的 ANSI 256 色/truecolor 样品验证实际像素或可信原生行为（非生产代码生成随意用户命令，复用 Native Preview Lab 底座/只读证明）。原生 0.16+ 可读取选定运行中配置（部分字段缺失不当默认或成功），实际渲染不能仅以 get-config 或浏览器样式通过代替。真实 hint/search/Vi/footer 样品只使用固定内置安全动作，不打开链接或执行命令。macOS/Windows/Linux X11+Wayland 按能力；外部目标格式可在实际 iTerm2/Windows Terminal 安装的临时测试账户中手动导入验证，无则记录 Not run（不能称已跨应用原生验收）。哈希/大小/身份/权限/mtime 明确检查（如 v1.3 opt-in root metadata，单列合法 mtime 例外）。保留原 123 项状态，回归 AUTO01–12、现有颜色/主题/导入/Save/备份，不能降门槛。

##### 6. 新增验收矩阵（TS01–TS20；全为 Not run）

| ID | 可测验收条件（定义为全部满足） | 状态 |
|---|---|---|
| TS01 | 原主题来源/筛选/搜索与选择 Save 行为保留；收藏实际主题，跨重启本地持久，收藏/取消/筛选无 TOML 或草稿/Save 修改，同名不同源独立。 | Not run |
| TS02 | 路径别名/移动/缺失/损坏收藏可见且不猜同名、不删文件；本地偏好损坏可恢复、切 Profile 不串数据。 | Not run |
| TS03 | A/B 同固定样品/字体，明确 saved/draft/candidate/slot 来源、有效值/继承，交换/关闭/窄屏均不改现有草稿及磁盘；明确采用才启用 Save。 | Not run |
| TS04 | Compare/Contrast/转换旧结果在 source hash、root/profile/slot/revision 变化后失效，异步返回不能覆盖别的目标；外部内容读取错误明确。 | Not run |
| TS05 | W3C sRGB 比率黄金测试黑白=21:1、同色=1:1、阈值使用未四舍五入数；正常/高亮/暗色与 foreground/background、样例 cursor/selection/search/hint/indicator/footer 明确配对。 | Not run |
| TS06 | 透明度 <1、transparent 背景策略、动态 Cell*、truecolor/OSC/用户自设色时报告“配置/示例/未知”边界；不声明 WCAG 终端认证，不采集桌面、不假最小对比度；软件 UI AA 不回归。 | Not run |
| TS07 | 单处建议展示前后色值、实际目标与样例比率；取消零写入，采纳仅明确草稿且可撤销；用户低对比度仍可正常保存。 | Not run |
| TS08 | 0–15 映射现有 Normal/Bright；16–231 默认 6×6×6、232–255 灰阶和 16/255 边界准确；阻止 15/256、负数、非整数/无效 RGB 的 indexed 写入，缺失值不物化。 | Not run |
| TS09 | 真实三版 indexed 覆盖/清除回退及重复索引首项胜出（含两级 imports）；保护原顺序、注释、非法/未知行；共享只读有效来源不能假覆盖，安全副本可行。 | Not run |
| TS10 | hint start/end 独立固定 RGB/Cell* 保存与回读，真实标签首/后字符；indicator 两个独立 None/显式色及实际反向 primary；footer 独立明确定义/省略回退；都用真实三版终端样例验收。 | Not run |
| TS11 | 本地 TOML 色片段与混合配置显式提取，TOML 1.0/1.1 版本回归；不跟随 import/执行其他字段/改原件；支持色值往返且未知/非颜色损失可见。 | Not run |
| TS12 | iTerm2 标准 XML/普通二进制 plist：ANSI 0–15/主色/光标/选区正确映射，Light/Dark variant 与通用回退明确；导出合法 sRGB 8-bit 映射可复读。 | Not run |
| TS13 | 非 sRGB/ICC、legacy/无色域、alpha、超范围/NaN、精度压缩及不支持 iTerm2 字段真实报错或显式接受损失，不能静默近似/改变 opacity。 | Not run |
| TS14 | Windows Terminal 单 scheme/多方案/明确本地 settings schemes，JSON/JSONC、#rgb/#rrggbb、purple/brightPurple 映射与可选字段，实际导出单 scheme；从不改真实 WT settings 或执行 profile/action。 | Not run |
| TS15 | 导入/导出准确映射表及不支持/缺失/动态符号/目标默认/扩展字段损失；取消、出错、无有效源、必要颜色未知均零写入；有效跨格式 round-trip 用明确交集验证，不称完整无损。 | Not run |
| TS16 | 本地文件 size/深度/数量、XML 外部实体/远程 DTD/重复键/损坏二进制、JSON/JSONC/TOML 重复键与恶意命令/path 数据安全拒绝；无网络请求，原件不变，敏感非颜色字段不进入输出/日志。 | Not run |
| TS17 | 原子 no-clobber 新建/导出与源 revision、目标权限/别名/系统/预设/已有路径碰撞、并发改动、失败清理、重新解析成功才提示；导出草稿不写当前 Root、不清除 Save 状态。 | Not run |
| TS18 | 手动采用明确 Save/复读、原归属/未知字节/备份不回归；Auto 目标 Light/Dark 明确且无串写，非活动槽保存不改变 active 或 Root metadata；活动槽完整快照及恢复、strict/已授权 mtime-only 边界、dirty/外部冲突等均维持 AUTO01–12。 | Not run |
| TS19 | 双语、明暗外壳、键盘/焦点/屏幕阅读器、800×600 窄窗、警告不只颜色、真实 256-grid/对比可操作；现有 174 套预设实际读取/应用与源文件保护复验。 | Not run |
| TS20 | 真实 Tauri+固定 Alacritty 0.17.0 和 0.16.1/0.15.1 原生对照，安全临时 fixture 及实际渲染/配色来源证据；macOS/Windows/X11/Wayland 按实际支持执行，外部目标 iTerm2/WT 真实验证独立记录，未运行项明确 Not run；原版本 123 个 ID 保留。 | Not run |

##### 7. 官方依据（版本化源代码优先）

- [Alacritty 0.17.0 config 颜色](https://alacritty.org/releases/0.17.0/config-alacritty.html)，[0.17 config/color.rs](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/color.rs)，[0.17 display/color.rs](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/display/color.rs)，[0.17 line indicator 实现](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/display/mod.rs)。0.16.1 [config/color](https://github.com/alacritty/alacritty/blob/v0.16.1/alacritty/src/config/color.rs) / [display/color](https://github.com/alacritty/alacritty/blob/v0.16.1/alacritty/src/display/color.rs)，0.15.1 [config/color](https://github.com/alacritty/alacritty/blob/v0.15.1/alacritty/src/config/color.rs) / [display/color](https://github.com/alacritty/alacritty/blob/v0.15.1/alacritty/src/display/color.rs) 对照同样的合法索引与 first-match、hint、可选 indicator/footer；生产实现必须实际三版验证。
- [iTerm2 Colors / preset 导入导出](https://iterm2.com/documentation-preferences-profiles-colors.html)，[iTerm2 官方 ColorPresets plist](https://github.com/gnachman/iTerm2/blob/master/plists/ColorPresets.plist)（字段字典、后缀 variants、色域/Alpha 样本）；不调用远程图集、不复制第三方配色内容。
- [Microsoft Learn: Windows Terminal color schemes](https://learn.microsoft.com/en-us/windows/terminal/customize-settings/color-schemes)（标准颜色字段及格式），[W3C WCAG 2.2: Contrast Minimum](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html)（比率、阈值；作为建议计算依据，非终端认证）。
- [Alacritty #6213 可读性讨论](https://github.com/alacritty/alacritty/issues/6213) 为真实痛点样本，并非官方已支持强制 minimum contrast；iTerm2 相应能力不代表 Alacritty 有该运行时配置。

#### P1/P2 · Shortcut Studio + Smart Hints（Approved）
状态：Approved（2027-01-02）；文档先行，分阶段实施；禁止将规划当成实现。基线：上游 master ad01ee0a50ebb9826989ad434a897306fa3d14e0（PR #4）。继承六页、独立明暗外壳、EN/简体中文、可选引导、全局显式 Save、Default/Profile/GraphRevision/单写者/备份保护；保留既有 123 个验收 ID 及实际状态。本模块新增 SS01–SS12、SH01–SH10 共 22 项，全部 Not run。

##### 1. Shortcut Studio（Terminal 页 · 快捷键工作台）

###### 1.1 为什么与目标
现有 BindingEditor.tsx、binding-rules.ts 处理合并后的 TOML 自定义键鼠 bindings，允许搜索、简单行编辑、排序、撤销、冲突提示；EditorConfig 对复杂行保留 JSON maps 并限制改写。它不是原生默认键表：TOML 无自定义不代表原生无快捷键，且 0.17 IPC 未完整序列化 bindings。本次增强已有编辑入口，不替代现有真实功能。让用户查「某个键在本版本/平台/模式为什么触发」，做可逆默认覆盖，识别合法多动作，避免重配全部按键。依据 [默认绑定需求 #8773](https://github.com/alacritty/alacritty/issues/8773)、[0.17 Windows scancode #8919](https://github.com/alacritty/alacritty/issues/8919)、[迁移映射 #8127](https://github.com/alacritty/alacritty/issues/8127)。

###### 1.2 页面与操作
- Terminal 保留既有设置。快捷键区分「全部（有效模型） / 原生默认 / 用户配置 / 冲突」，键盘 / 鼠标两个子标签，搜索键、动作、模式、来源、版本。紧凑行包括按键、mods、条件、动作/行为、来源、状态（默认/自定义/被覆盖/有序多动作/潜在冲突/不支持/未确认）；详细来源可定位 Configuration/Doctor。默认行只读。明确当前 Profile、实际安装版本；无安装或未知版本时显示未确认，可显式阅读一个支持版本的参考目录；跨版本/平台参考只读，不自动假定为本机或授权保存。
- 「按键录入」只有明确启动且聚焦的录入区才监听，显示按键组合、位置（标准/Numpad/不区分）、字符/NamedKey/物理键/数字扫描码、mods。Esc、失焦、取消/关闭时停止；支持手工选值、无障碍输入、鼠标和滚轮只在指定控件捕获。用户确认拟写的实际 TOML 值，捕获不执行任何动作。Web KeyboardEvent.key/code/location 仅为 Web 观察，不可推断 Windows/X11/Wayland/macOS native scancode；AltGr、IME、Dead、组合输入、OS 保留键、重复事件、左右修饰键显示实际限制，允许手工选择，不猜码。不记录文本输入、全局键盘或其他窗口。
- 「原生按键核验」进阶且单独授权，复用 Preview Lab 自有隔离真实 Alacritty 窗口、临时干净配置、固定有界样例 helper，不导入用户 shell/config/env/bindings command/chars/hints，不连接现有终端。仅在明确开始且核实拥有焦点的自有窗口运行实际支持的 --print-events 并过滤指定 KeyEvent/MouseButton/Wheel 元数据，排除文本、粘贴、密码、焦点外事件；不保存原始日志，更不启动全局监听。展示 native logical/physical/位置/mods 与已可确证的数字扫描码来源；仅同平台同版本 Winit scancode 往返证据才能给数字，不从 Code(KeyA) 猜值。原生安全过滤/输出不可依赖时停止，明确手工录入及未核验。超时、Esc、失焦、完成、关闭、切 Profile 均停止采集、清理本应用拥有的进程，不杀用户进程。
- 默认行「覆盖」产生明确拥有者/模式的单行草稿，列出会移除的原生默认行及影响范围；「取消覆盖/恢复默认」只删除用户选中且可写的覆写行，恢复原生默认，不删除系统绑定、import 或 preset。选择两种停用行为（见下），过宽影响多模式、冲突、保护/未知行时先解释差异，提供建议；无确认不生成草稿。不设虚构的 disable-all 开关。复杂原有 command、未知项、不支持动作/模式、无法安全表达者保持只读原样；既有简单 chars 编辑能力不扩张，不由 Studio 或 Preview Lab 执行用户字符序列，不新增任意命令/宏。
- 编辑弹层选择键鼠事件、精确修饰、required/excluded mode chips、受支持动作，展示次序与源归属。重复触发若属有意多动作，明确「保留并按顺序执行」、可见组内次序/条件，不自动去重或排序。重排仅在可写源边界内，不越过未知/保护行；继承数组不能假装被 root override，必要时建议独立复制。撤销仅本次草稿且 revision 未变；显式 Save 后原子回读，外部编辑/切 Profile/备份恢复使旧 diff 失效。无配置/坏配置/只读不写。

###### 1.3 真实目录与有效模型合同
- **0.17.0** 主验收（94e7c8874e526b1e67b349d9ba30ddf81669119e）、**0.16.1 / 0.15.1** 回归（42f49eebfd2ee1b164e773950d47e019f456e6b7 / 0c405d53e74ace2980fc5e6c6d5b710c144bc075）。源码 alacritty/src/config/bindings.rs 的 default_key_bindings、default_mouse_bindings、platform_key_bindings 是事实；手册交叉检查，不仅抓表格、不引用 0.18-dev 为稳定版。以确定性生成版本化本地资源目录、来源行/commit、顺序、动作、条件、KeyLocation/触发表示、平台、内部不可写动作标志，CI 对照对应版本的**非 test 配置分支**（上游 test cfg 特意返回无平台 bindings）、目录规模和 hash；随应用发行，运行时无网络。Linux/BSD 共用、Windows 通用+Alt+Enter、macOS Command 常用与标签动作。F5–F20/PageUp/PageDown 等运行时编码的协议行为不得伪造为静态默认表，标记动态协议；不把终端内应用键误称原生快捷键。
- DefaultBinding{version,platform,kind,order,trigger:{logical|named|nativeScancode|mouse,location},mods,requiredModes,excludedModes,internalAction,configAuthorable,sourceRef}；ConfiguredBinding{rootIdentity,revision,sourceFile,sourceSpan?,occurrenceId,rawRow,parsedTrigger?,ownerWritable,sourceOrder,parseStatus}。自定义数组按真实 import 顺序拼接（重复引用保留），不是 root 替代全部数组。保持现有 GraphRevision、AST/provenance、有界扫描；写回只改拥有者目标行、注释/未知行/原数组形态保留；图不完整或无法安全写入明确诊断。
- **两个不同判定必须区分**：上游 deserialize_bindings 先过滤无法解析的用户行，按原始顺序保留用户行；每个用户行调用 triggers_match 删除匹配默认，剩余默认追加。默认删除条件并不等于运行重叠：同 trigger/精确 mods，任一 required mode 为空按 all 参与比较，非空 required 集须相交，且互斥条件不得相撞。原生实际 is_triggered_by 判定是 mode 包含所有 required、不与 excluded 相交。按版本实现/验证这两个谓词，不能共用一个集合相交算法。如 AppCursor 与 AppKeypad required 集不相交但两状态可同时存在，默认删除和实际共同触发可能有不同结论，用两列「默认被替换」/「同状态共同触发」表达。literal 字符大小写归一、legacy aliases（Return/Enter、Up/ArrowUp 等）与 location 通配、mods 精确匹配（Command/Super、Option/Alt 同义）；内部 mode 含 kitty 协议位只读解释，不开放手工字段。logical 与 physical 对应、未知状态组合标潜在，不断言无冲突。鼠标在终端应用 mouse reporting mode 时需 Shift 才触发普通 bindings；0.17 input/mod.rs 先精确 mods 匹配，只有 Shift 允许且未命中时才去掉 Shift 尝试 fallback；该层事件路由与默认删除谓词亦不同，原生测试须覆盖。
- EffectiveBindingView{scope,revision,catalogVersion,origin,dispatchOrder,defaultRemoval,modelOverlap,observedNative?}。切换模拟 mode 状态能展开有序触发行，明确静态模型，不读取现有终端当前状态。0.17 alacritty msg get-config 排除键鼠 bindings；0.16+ IPC 只用现有只读查询，不能假称读到运行键表，0.15.1 无此能力。真实验证用自有隔离终端观察实际动作或固定样例 helper 收到字节；不读用户终端内容，不以模型替代原生证据。
- **ReceiveChar vs None**：均为合法显式覆盖（不是删除全部 TOML 行）。ReceiveChar 允许普通字符继续上游输入处理；None 无自身动作，通常抑制字符；同触发组任一行 ReceiveChar 时字符可穿透，同时其他匹配动作仍按序执行。None 不自动阻断其他行；恢复默认应移除明确拥有的覆盖，不是将 None 换 ReceiveChar。实际 Ctrl+L 清日志并 ReceiveChar、macOS Command+K 等默认有意多行作验收样例。0.17 WheelUp/Down，旧版不得作者化；0.16+ ParagraphUp/Down、SemanticSearchForward/Backward，旧版保留未知原值并诊断。Windows scancode 只是当前平台的 native 数字码，须实际 parser/同版 Winit 往返核验。三版本上游鼠标数字 visitor 接受 0..=65536 后 cast u16（65536 回绕成 0）；本产品新写入严格限制 0..65535，对已有 65536 标出转换歧义、原样保留，不能将其自动更正为 0。macOS-only 标签不能在其他平台生成。其他未知/预发布版本均明确未验证。

##### 2. Smart Hints（Terminal 页 · 智能提示）

###### 2.1 目标与交互
在 Terminal 另一折叠卡片管理原生 [hints] / [[hints.enabled]]，不是新增终端全局搜索。v1.3 将 hints 作为未知字段原样保留；新增轻量配置、匹配估测及 native 验证。依据 [原始需求 #2536](https://github.com/alacritty/alacritty/issues/2536)、[文件路径 #8667](https://github.com/alacritty/alacritty/issues/8667)、[0.17 TUI hang #8948](https://github.com/alacritty/alacritty/issues/8948)。简单说明「在终端中快速定位匹配、复制或选中」，不强制新建。原生 URL 默认项/原有配置自动只读查看，未选择模板不写。
- 列表规则名（本地模板名，不私加 TOML 字段）、来源、regex/hyperlinks、触发键与模式、鼠标选择、动作/状态；搜索、定位源、添加模板/空白规则、预览、编辑可表达的自有简单行、移除明确选中的自有行、撤销。alphabet 原生至少两个单显示格字符；新增值产品校验字符唯一、不含控制，原有不符补充规则的值原样保留/诊断，不强行转换。复杂 command/unknown 字段、保护路径、未知版本、无有效 root 只读。
- 离线内置模板：URL（明确 HTTP/HTTPS 范围，示例平衡括号、末尾标点，不是 URL 安全解析器）；文件路径（POSIX 与 Windows 独立模板，示例带/不带引号和空格，纯候选匹配不确认文件存在、不打开或执行）；Git SHA（40/64 位与可选经过边界约束的 7–12 位短串，不能证明仓库对象）；UUID（8-4-4-4-12 十六进制结构，不证明实体真实性）。每项提供匹配/不匹配、多行、Unicode、边界示例；正则须经过实际固定版本 validator 才称可用。默认 **Copy**，也可选 Select / MoveViModeCursor（注 Vi 场景）/ Paste（原生写入 PTY 或搜索，额外风险提示；不由预览发送用户文字）。不新增 command/bash/外部 open 命令，不编辑已有命令参数；现有 URL/复杂命令型 hint 原样只读保留，未经另行确认不能删除。
- 编辑字段：regex 或 hyperlinks（至少一个）、post_processing、persist、4 种 action builtin（不能同时 command）、binding（key/mods/mode 可选）、mouse（enabled/mods 可选）。建议新规则至少有可发现的输入通道，原生允许但不可达的旧规则不判损坏。键位录入/模式冲突复用 Shortcut Studio，显示普通键绑定与每条 Hint 共同触发的顺序，而非误以为普通默认覆盖等于禁用 Hint。鼠标修饰/terminal app 捕获差异按模式/平台诊断。每个控件必须实际写回/读回，无占位。
- 正则输入给「编译通过 / 不兼容 / 超限 / 无法核验」；样本区仅固定或用户主动粘贴短文本、内存本地，有清空/恢复示例；命中数、逐个范围/高亮、未命中、截断原因，键盘可导航及 Unicode 边界正确。真实 Rust/Alacritty 兼容 engine，不用 JS RegExp 冒充。hyperlinks 匹配 OSC8 metadata，不等于普通文字中的 URL，不在纯文本样本虚报。post_processing 仅原生终端网格 regex 的启发式（平衡括号/方括号、裁掉可能的末尾标点）；样本显示「原始 regex 匹配」，另可展示明确不完全的后处理示意；原生跨软换行/Unicode 宽字符/OSC8/滚动/鼠标/标签/persist 需真实隔离验证。
- 写入前呈现精确来源、文本/结构 diff、原生默认 URL 是否变更、共享源影响、冲突与版本能力。**隐式默认 vs 显式数组**：若整个图没有显式 hints.enabled，原生使用默认 URL command；首次加入显式数组会替换隐式列表（不是自动追加）。提供两种明确决策：①保留原生默认 URL 行，仅在所选版本/平台固定官方默认可精确序列化时，经用户确认 diff 后将先前隐式默认动作原样物化为只读行，再加入新规则（不得改 command/args；明确跨平台迁移风险）；或者②仅自定义，明确告知原有隐式 URL 动作将不存在。无法确证精确默认则不得伪造保留动作。原来存在显式空/非空数组的图按原生导入合并，不额外注入默认命令、不自动激活命令；删除最后可写行时，仅能证明全图不再有 enabled 键才可单独确认「恢复默认」；enabled=[] 是显式禁用，不是恢复默认。共享源/复杂图/不明确版本无法表达时拒绝危险写入并给独立复制方案。
- 接受 diff 形成 dirty 草稿，Save 量仅目标源，复用 GraphRevision/单写者/备份/原子回读；数组顺序、未知键、原 command、env、注释保留。regex 缓存/样本绑定 Profile+revision+pattern，切 Profile/外部修改/关页/超时销毁 worker 及预览；无样本持久存储、日志、遥测。预览/诊断不执行 command、不将匹配内容发到实际终端、不开 URL/文件。

###### 2.2 原生正则与安全合同
- 对照三版本 alacritty/src/config/ui_config.rs 的 Hints/Hint/HintContent/HintsAlphabet/LazyRegex，alacritty_terminal/src/term/search.rs 的 RegexSearch::new/LazyDfa 及 display/hint.rs。原生使用 regex_automata hybrid DFA、正反向、匹配优先策略、Thompson NFA/cache 限额；不是 PCRE/JS。**smart case：正则文本中任何大写字符即默认 case-sensitive，否则 case-insensitive；**显式 inline flags 保持实际编译语义。不得仅 regex::Regex::new 成功就称原生可用，须固定所选 native 版本 parser/compile 配置，优先复用官方兼容核心并记录依赖许可版本。Lookaround/backreference、超复杂状态、非法转义、边界等由目标 native 兼容编译器判断，明确错误。不作者化可匹配空串/零长的危险新规则，既有规则只读保留；TOML literal/basic/multiline 处理转义，0.17 TOML1.1，旧版不主动写其不支持语法。
- 建议明确上限：pattern ≤4 KiB UTF-8、sample ≤64 KiB UTF-8、显示≤200 命中、单次≤2s 可取消 worker、实际 native NFA/cache 限额及有界进程/任务；冻结后只允许收紧，不静默提高。编译失败、匹配超限/取消有明确部分结果，不冻结 UI、不执行内容、不传网络。历史超大规则不截断/重写，显示只读或无法预览。实际 TUI 与软换行不能由纯文本推断；#8948 的 hang 是上游报告，实际隔离复现并记录，不能宣称编辑器已修；有界真实自有终端固定样例 helper，timeout 清理 owned child，绝不运行用户命令或读取实际终端。
- Hints 无损 DTO HintState{scope,revision,alphabetSource?,enabledSourceOrder,implicitDefault,entries:[entryId,raw,sourceFile,span?,readOnly,parsedFields,parseStatus]}，HintPlan{expectedRevision,affectedSources,exactDiff,defaultBehavior,validation,keyboardConflicts}，RegexPreview{engineVersion,compileStatus,matches[],truncated,coverage,rawMatchOnly}。复用原 AST/source graph；不能全量写 root 以假装覆盖继承数组。样本及本地模板名不进入 TOML、遥测/历史，共享同一 native binding normalizer/冲突模型。
- 0.15.1 通过 generate_hint_bindings 将 Hint 加到 key bindings 末尾，0.16.1/0.17.0 通过 input/keyboard.rs 普通绑定后遍历 hints.enabled；鼠标提示另按 display/hint.rs highlighted_at 顺序寻找首个可用匹配（required mods 为 contains，不是普通键鼠 bindings 的精确 equals；应用 mouse mode 需要 Shift，单规则 OSC8 hyperlink 优先于 regex）。因此多个鼠标 Hint 同一位置不等于所有规则执行，显示先匹配优先和后续遮挡。Studio 不能让普通默认覆盖错误删除 Hint 或忽略多 Hint 顺序。原生序列化还省略部分 hint.binding/mouse.mods 字段，IPC 仅确认有真实证据的字段，不断言全部实时触发设置。
- 原生支持 Copy/Paste/Select/MoveViModeCursor；剪贴板/PTY 输出验证仅显式自有测试会话、固定合成样本、隔离 clipboard 与环境，不覆盖用户真实 clipboard/文件/terminal。版本未知或本地 regex 兼容验证不可用时允许只读查看/诊断/取消，不冒称兼容。无账号/市场/在线下载/自动外部命令；历史 command 型 hint 永不在编辑器预览诊断运行（用户正常 Alacritty 原有行为不被悄改）。

##### 3. 新增验收（全部 Not run）
| ID | 验收步骤和真实证据 | 状态 |
|---|---|---|
| SS01 | 版本/平台目录精确 SHA、order、位置、内部动作与原生非 test 分支对照；Windows Alt+Enter/macOS Command/Linux 共用，动态协议不假作静态表。 | Not run |
| SS02 | 无安装/未知/0.18-dev/跨平台参考只读，WheelUp/Down 0.17、0.16 Vi 新动作兼容门槛，历史未知行不改。 | Not run |
| SS03 | 真正多层 import、重复引用、数组合并、默认/custom/继承/覆盖 provenance、未知源不可编辑，稳定源内行身份。 | Not run |
| SS04 | 独立测试 native triggers_match 默认删除与 contains(required)/notmode 运行匹配，大小写/同义 mods/特殊键/位置；disjoint required 可共存、互斥模式均覆盖，两结果清楚区分。 | Not run |
| SS05 | Ctrl+L 与平台多动作真实顺序、有意重复不自动去重，实际隔离终端多条件/模式行为；跨文件重排拒绝。 | Not run |
| SS06 | 覆盖/取消覆盖/恢复、None vs ReceiveChar 单行及有序同组行为，真实自有 helper 接收字节与原生动作。 | Not run |
| SS07 | 聚焦键鼠捕获、release/repeat/IME/Dead/AltGr/位置、手工录入，Esc/失焦/取消清理、不可识别不猜；无全局记录。 | Not run |
| SS08 | 显式 native 自有窗口诊断，三平台实际 --print-events 与 Winit scancode 往返能力、焦点过滤/限额/进程清理；不可用明确手工兜底。 | Not run |
| SS09 | 精确 diff、撤销、显式 Save 往返，限定目标源变更；inline/AOT/Unicode/注释/未知/command/既有 chars 原样或必要语义保留，保护源 hash 不变。 | Not run |
| SS10 | 外部修改、快速录入、切 Profile、保存失败、备份恢复、Auto 事件使旧 plan 失效，单写者隔离、草稿不串、无配置/只读不写。 | Not run |
| SS11 | 与 Hint 触发冲突/三版本 dispatch 差异；0.17 IPC 缺失显示未知、模型标签，不伪称运行键表；无用户命令、宏、shell 执行。 | Not run |
| SS12 | macOS/Windows/Linux X11/Wayland 可用组合真实 UI 明暗双语、焦点、键盘、窄窗、筛选、可恢复错误与旧版本 native 回归。 | Not run |
| SH01 | 默认隐式 URL 与显式空/非空 enabled 区分，平台实际默认只读；首次新增两种明确决策，取消零写，恢复正确，不重写既有 command。 | Not run |
| SH02 | URL、POSIX/Windows path、SHA、UUID 模板真实目标引擎编译，命中/不命中/边界/Unicode 例，默认 Copy，不断言路径存在或链接安全。 | Not run |
| SH03 | Native hybrid DFA/smart-case、inline flags、转义、lookaround/backreference 错误、空匹配/复杂度/worker 限额/取消/超时、Unicode offset/命中限制，不冻结 UI/不持久上传样本。 | Not run |
| SH04 | 实际 alphabet/regex/hyperlinks/post_processing/persist/action/binding/mouse 合法配置往返，旧版作者化验证，command/unknown 与未编辑源 hash 保留。 | Not run |
| SH05 | 原生 Copy/Select/MoveViModeCursor/Paste 在隔离终端固定样例实际观察，Paste 风险提示，任意命令无执行；样本 raw match 与真实 OSC8/网格软换行及后处理分别展示。 | Not run |
| SH06 | 快捷键共享捕获/模式冲突/多 Hint 顺序，真实 0.15.1/0.16/0.17 dispatch 对照，标签/鼠标修饰、mouse reporting Shift fallback、mouse Hint 首个命中及 OSC8 优先、persist 留证。 | Not run |
| SH07 | 嵌套 import/数组拼接、shared/readonly/无法归属、复杂 command/未知版本保留，仅自有行改；不能跨文件伪装删除，默认行为变化清楚确认。 | Not run |
| SH08 | Diff/取消/撤销、外部改动/过期拒绝、Save 失败/备份恢复、切 Profile/并发 Auto 不串写、源与非目标 hash 对照。 | Not run |
| SH09 | 普通文本、软换行、OSC8、隔离 TUI/alt-screen 键鼠与 0.17 已报告 hang 风险有界真实测试；timeout 清理 owned child，不宣称修复上游；0.15/0.16 回归。 | Not run |
| SH10 | 可用平台真实 UI 明暗/双语/无障碍/键盘/窄窗，无 Alacritty/未知版本/编译失败/失焦/取消时可用降级；无占位，不以预览代替 native。 | Not run |

##### 4. 任务、依赖和依据
- D14：整体 PRD/设计/验收批准与 canonical docs 升级；S14：共享 revision/provenance、无损 arrays/source identity、本地任务/进程 envelope、Preview Lab 安全接口冻结。SS-B：目录生成/来源校对、默认删除/运行 overlap、共享 key normalizer、写入计划及受控诊断；SH-B 复用 SS-B normalizer，regex validator、Hints DTO/无损写入、bounded worker、隐式默认决策。SS-UI/SH-UI 在合同冻结后并行，复用 Terminal 和 Token；SS-V/SH-V 真实三版本/平台 fixture（合成文件/输入/进程、hash、隐私），再 X14/V14 交叉验证与原有 123 项持续验收。所有未运行/不支持/上游问题留证。
- 官方固定 tag：[v0.17.0 bindings](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/bindings.rs) · [0.16.1](https://github.com/alacritty/alacritty/blob/v0.16.1/alacritty/src/config/bindings.rs) · [0.15.1](https://github.com/alacritty/alacritty/blob/v0.15.1/alacritty/src/config/bindings.rs) · [0.17.0 UiConfig](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/ui_config.rs) · [0.16.1 UiConfig](https://github.com/alacritty/alacritty/blob/v0.16.1/alacritty/src/config/ui_config.rs) · [0.15.1 UiConfig](https://github.com/alacritty/alacritty/blob/v0.15.1/alacritty/src/config/ui_config.rs) · [0.17.0 keyboard dispatch](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/input/keyboard.rs) · [0.17.0 native regex](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty_terminal/src/term/search.rs) · [0.17.0 post-processing](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/display/hint.rs) · [配置手册](https://alacritty.org/releases/0.17.0/config-alacritty.html) · [默认绑定手册](https://alacritty.org/releases/0.17.0/config-alacritty-bindings.html) · [CLI](https://alacritty.org/releases/0.17.0/cmd-alacritty.html)。为设计依据，真实 native 证据待测试。

### 11.6 分阶段实施与并行合同（Approved）

| 阶段 | 前置门槛 | 交付与退出条件 |
|---|---|---|
| D14-Review | 已完成设计评审 | 完整中文 PRD、真实可交互双主题双语原型、四组规格、明确非目标及风险。2027-01-02 已批准。 |
| D14-Freeze | 用户明确范围/方案批准 | 独立 docs PR；PRD 升 Approved，版本/UX/模型/API/验收/兼容/任务与证据更新一致，保留 R6 净化实际记录；旧 deferred 仅明确覆盖批准项，无重复规范；确认后进入开发。 |
| F14-Core | D14 冻结 | 复用 GraphRevision/write gate、类型 DTO、真实能力检测、isolated fixture、进程所有权/cleanup、输入及文件安全共用合同；先单元、原生级合同测试。 |
| P0-Preview / Font | F14-Core | Native Preview Lab + Font Doctor 真实端到端；原型上的所有已批准操作均真实连接；当前 Web preview 保留；权限/无 CLI/取消/外部改动/资源清理；首个阶段真实 Linux 与目标平台适用测试。 |
| P1-Theme | D14-Freeze，共用合同冻结；可与 P0 后端独立并行 | Theme Studio 颜色、格式、对比、转换、保存、自动槽隔离；真实 fixture 读写、原生验证联动待 P0 接口。 |
| P1-Shortcut | D14-Freeze，共用合同冻结；实际 capture 依赖 owned native process | 版本/平台默认映射、来源、聚焦捕获、安全冲突/ordered multi-action、显式 Save；不执行用户绑定。 |
| P2-Hints | Shortcut capture/规则表安全合同及原生 fixture；可先独立验证 parser | 模板和本地规则、实际匹配/支持行为、原生 Copy/Select 回归，禁止任意命令；全套含未知/复杂原始结构保留。 |
| Q13 / Q14 | 各阶段可持续并行，集成后 Q14 核对全套 | Q13 独立 legacy 风险含 AUTO10 disposable OS 实测；Q14 真实目标版本/平台、真实 GUI 与 IPC、全部适用新 ID 和旧123回归；每阶段证据和未验证项明确。 |
| I14 / Review | 每阶段的合同、测试与文档同步 | 小范围工作树、独立提交、合并后跑真实完整套；功能 PR 在 Fork，保持 Draft 或按负责人明确批准进入 Review；不自动合并/发布。 |

不以表格阶段名作为验收 ID，正式验收 ID 仅从模块规格与旧矩阵映射生成。代码共享由集成负责人协调（App/toolbar/state store/config_graph/commands/types/tokens/locales/tests）。模块代理各自 worktree、任务范围、测试与本地提交，按批准阶段并行；集成检验跨功能单写者、进程所有权和版本门控。不得为通过测试降低断言、用 mock 代替真实路径、用直接 invoke 绕过 GUI、自动重试可能写入事务、将错误隐藏为成功。

### 11.7 验收方法与发布门槛

- 测试分层：规则/模型单测 → 文件/图 fixture 与精确哈希 → 真实 Rust/Tauri 命令和 CLI → 实际 WebDriver 生产 UI 操作 → 实际目标 Alacritty 进程/窗口与只读证据 → 各平台包安装、OS 生命周期和无障碍验证。浏览器原型/Mock 只能设计评审，不计正式功能通过。
- 原生用独立合成 HOME/文件/私有 display 与真实系统服务，记录 OS、版本、head、命令、结果、精确 window/PID（如适用）、原文件内容/身份/权限/时间、清理状态。云沙箱缺 AF_UNIX/display 时记录阻碍、在实际 CI/VM 完成，不冒充本地原生 GUI。
- 真实视觉差异标注证据层级：Web 模型、实际 native 已启动、准确窗口 read-only 结果、实际目视样例、字体文件覆盖或 fallback 估计；未确认不写“已生效”。校验日志最小披露且只收受控样例、不收用户 terminal data。
- Alacritty 0.17 主验收；0.16.1 与0.15.1 回归。版本/平台明确不可支持时符合审批规则的禁用、原因与保留值才可成为该项证据。对不支持/未知/缺 CLI/无权限/损坏配置有真实测试。不把 0.18-dev 功能当稳定。
- 旧 123 ID 与验证表按原要求一一对应，新增 68 个已批准 ID（合计 191）已冻结；本轮不改旧状态。状态严格 Not run / Pass / Fail / Blocked；每行仅完整步骤与全部适用环境有证据才 Pass；局部/单元/平台打包不升级完整状态。真实运行失败须记证据与修复、重跑准确 head。
- CI 常规 lint/types/tests/build/package，真实 native smoke 固定目标版本、前置真实 baseline、每模块新增端到端；辅助技术、跨平台系统行为、签名、公证与卸载另列关卡。无占位、损坏路径、未处理错误，不遗漏本次批准 P0/P1/P2 功能。发布前由用户明示是否合并/发布，不将 CI 全绿推断为授权。上游 master 自动 rolling prerelease，一旦合并即可能触发发布。

### 11.8 文档规范与接力交付

2027-01-02 已批准独立 docs PR，先冻结规范，再按阶段实施。文档不伪造已运行测试或新增未经批准的功能规则。Canonical 文件与责任：
- README（用户实际功能与限制、安装/使用/版本说明，旧 egui 仅历史）；AGENTS（已批准文档、共用契约与接力流程）；docs/README 索引。
- docs/PRD.md 为唯一批准范围，v1.4 替换非现行规则、原 v1.3 仍有效功能原样保留，标明明确扩展/非目标、批准时间与版本。设计附页不得另设矛盾要求。
- docs/DESIGN_SYSTEM.md 为双主题 token、六页 UX/组件、四组新增状态、窄窗/bilingual/可访问性。原型 docs/prototype/v1.4.html + README，清楚识别模拟，不承诺实际写入/启动。可交互动作均可演示但不使用真实用户配置。
- docs/COMPATIBILITY.md 为正式版本/实际 OS/CLI capability/限制，使用官方各版文档、源代码、真实实测与社区需求出处，注明证据日期/待核实。社区问题是需求线索，不是流行度排名。
- docs/ACCEPTANCE.md 为保留原 123 + 已批准新增 ID 完整步骤/优先级/状态，docs/VERIFICATION.md 为准确 ID→测试环境、head、复现命令、证据、实际结果与缺口。两者通过唯一 ID 对照与链接检查；不得移除旧失败证据。
- docs/IMPLEMENTATION_PLAN.md 为阶段、任务 ID、依赖、文件所有权、分支、验收关联/真实结果。新合并的代码/文档规范一致，历史用 Git 与明确历史段追踪。
- docs/HANDOFF.md 顶部最新真实 head/PR 状态、已完成与剩余、下次最小可执行任务；每代理交接任务 ID、SHA/tree、实际改动、命令/结果、不可验证内容、风险/依赖/下一步。把真实 R6 已验证 evidence 与净化结构化记录在 docs/evidence 内（无私有 Library 路径/凭据），保留证据而非只留即将过期的临时链接。危险或敏感真实配置一律不得提交。
- 审批后检查 docs 内相对链接、验收 ID 唯一性/一一对应、无争议过时规范、原型交互和样式 smoke，先提交文档 PR，再按批准阶段开发；功能分支和文档基线对齐，不直接写 master。所有开发与文档通过 Fork 分支/PR，禁止直接改 master。

### 11.9 已批准评审要点与后续变更控制

确认四项的优先级与阶段边界；真实 Native Try 明确单独安全样例窗口与非沙箱边界；Theme/Shortcut/Hints 工具不扩大主导航；两套应用主题、双语一致性；现有功能、草稿、自动槽及 Default 的保护；哪些扩展仍 deferred；逐项验收与 v1.3 遗留风险不被覆盖。以上为 2027-01-02 已确认的范围与 UX；后续实质性范围变化须重新取得产品负责人批准。
