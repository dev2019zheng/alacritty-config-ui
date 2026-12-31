# v1.2 实施验收记录（CI 修复轮与合并发布）

更新：2026-12-31 UTC。对应 [验收矩阵](ACCEPTANCE.md) 全部 85 项；实现分支 `feat/ui-redesign`，功能集成基线 `30fa357`。本记录区分已运行的部分证据与每项完整验收，不能用单元测试或浏览器示例当作真实 Alacritty GUI 通过。

## 最终 R4 与发布结果（2026-12-31 UTC）

- R4 head `392e97b1d915bbb484b15eea4c90b7c6ed43b744`，tree `a31bf37abe87658d39c098983a4e2d4dbedf4045`；[常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52892257790) 成功（npm ci/typecheck/build、7 组前端测试、26 对比度检查、Rustfmt/严格 Clippy、macOS/Linux 各 45 native Pass/1 ignored，Windows 41 Pass/1 ignored、41 核心测试 Pass、174/174 主题回写及源哈希，以及 macOS/Windows/Linux package smoke）。[原生 Linux GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52892257727/job/163746863761) 成功：首次邀请、可选五步引导无写入、实际主题选择 Save、复制/保存/重载、真实导入与 preset hash、Alacritty 0.17 Unix 全局 socket 实际只读 IPC（运行字号与草稿不同、未报告键鼠字段，原配置不变）。[诊断产物](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52892257727/artifacts/18299547705)。
- 上游 PR #2 于 03:39 UTC 合并 `b7fd7d3cb593bb32f0f8475f2145edd0cec0bb07`，与测试 head 无源码差异；[master CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52895406496)、[master publish](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52895406500) 成功，[rolling prerelease](https://github.com/dev2019zheng/alacritty-config-ui/releases/tag/master-latest)（不是稳定发布，macOS arm64 未签名，版本号仍 0.2.2）。发布不等于 85 项全部 Pass；旧表中的部分证据和 Blocked 含义保持不变。
- v1.3 是[待评审的新提案](proposals/v1.3/PRD.md)；38 项新增验收独立标 Not run，原型不计作 native Pass。

## 已实际取得的历史证据

- **L（实际构建及编译）**：`npm ci`、`npm run typecheck`、`npm test`、`npm run build`。用真实 Debian GTK/WebKit 开发包解包到私有工作区、真实运行库链接，`cargo check --locked`、`cargo clippy --locked --all-targets --all-features -- -D warnings`、`cargo fmt --all -- --check` 均通过；未修改系统安装。真实 Tauri 原生测试代码成功编译、链接、执行；`cargo build --locked --features tauri/custom-protocol` 成功构建 Linux ELF（动态库解析无缺失），启动失败 Failed to initialize GTK（云端无图形显示）。此为实际带嵌入前端的 debug binary，不是已打包 release。
- **N（实际 Tauri 链接 Rust 单测）**：`cargo test --locked --all-targets --all-features` 41 Pass、1 Fail（UnixListener::bind 沙箱 EPERM）、1 ignored（需显式指定真实二进制）；`-- --skip explicit_socket_read` 41 Pass、0 Fail、1 ignored、1 filtered。3 个实际安装版本另以 ignored 测试明确传路径/版本，各通过。沙箱限制没有绕开。
- **C（真实临时配置核心测试）**：`cargo test --locked --manifest-path tests/native-core/Cargo.toml` 37 Pass（35 核心单测 + 2 目录/全主题测试）；四源真实目录分类、同名精确路径与坏文件恢复，174/174 内置主题实际阶段化、Save、重读；0 诊断、0 失败、原始预设字节不变。核心 Clippy 无警告。该测试重复覆盖 N 的核心模块，不叠加成独立验收项。
- **A（真实 Alacritty CLI）**：0.15.1、0.16.1、0.17.0 实际二进制版本探测/能力检查均通过；`check_alacritty_parser` 示例对三个版本实际执行 `migrate --dry-run`，editor 生成的临时 TOML 被解析且文件字节不变。0.17 单独多行 inline TOML 1.1/导入 fixture parser 通过。不是实际终端启动、有效配置或运行 IPC 验收。
- **F（前端回归）**：`npm test`包含 Token (24 项)、主题/配色、F2 数值/字体/绑定规则、草稿/失败恢复/直接保存、IPC 对比、设计原型；通过。
- **B（实际 React 开发入口 Chromium）**：开发示例数据，明确不写真实文件。实测六页导航、主题 Save 启用/取消/确认、HEX 非法阻止保存/合法实时预览、跨页透明度、保存后禁用、明暗切换不激活保存；独立浏览器窗口同步主题/透明度、关闭保持草稿；实际 5 步引导走完仍为 Saved。
- **D（真实 Driver.js React fixture）**：首次邀请、1/5–5/5、Back、Done、Skip、关闭、Escape、遮罩退出、重开、焦点恢复、切页回原位置、偏好重载、折叠预览备用锚点通过；未触发 fixture 写入。

- **R1（第一次实际 GitHub PR CI，2026-12-30）**： [PR #2](https://github.com/dev2019zheng/alacritty-config-ui/pull/2) 初始 head `355b7fae908077a17491e14873bb03b6d6e36b5a`。[常规 CI / macOS verify](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52784009964/job/163398076206) 的 npm 安装、版本检查、typecheck、前端回归、build 和 Rust fmt 均通过；Clippy 因 `runtime.rs:378` macOS 条件编译后 `unused_mut`（`-D warnings`）失败，后续 cargo test 和三平台 package smoke 跳过。[Linux GUI smoke](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52784010073/job/163398100395) 成功构建实际 production Tauri release binary，真实窗口载入隔离配置与全部 174 预设；五步引导完成且文件哈希/草稿不变，选择主题即启用 Save。随后旧断言直接比较容器 `innerText` 失败，下载的诊断 `page.txt` 显示 `Theme not saved`（具体瞬时差异未记录）；真实复制/保存、重载、Alacritty IPC 未执行。以上是部分证据，不能视为整项 Pass。
- **R2（修复轮）**：修正 macOS socket 目录迭代，保持各平台扫描规则和 `-D warnings`；Linux 烟测从精确状态 label 的 `textContent.trim()` 与 Save 状态联合轮询，超时输出实际 DOM/窗口信息，保留全部哈希、直接保存、重载、真实 IPC 检查；补充首次邀请与 Guide 入口可见性、邀请消失的检查。实现 PRD 的上次页面偏好（过滤非法值，仅用户主动导航、非导览临时路由；不恢复草稿），独立预览的双语等待状态、文档语言和标题（原生标题权限仅限 `terminal-preview`），以及亮色主题卡悬停小字使用既有 secondary token。修复轮 `npm ci --cache /tmp/alacritty-npm-cache`、`npm run typecheck`、`npm test`（7 组，26 项对比度检查、页面偏好回归）、`npm run build` 均通过；Python smoke AST/CLI 和状态轮询正反例、Rustfmt、提取的真实 socket 目录构造在 Linux/模拟 macOS cfg 的严格 Clippy 与目录规则专项验证通过。当前工作环境缺失原生依赖/图形后端与完整 Chromium 可执行文件，未重跑真实 GUI 或 macOS Tauri crate；真实重启、预览窗口标题、悬停视觉仍待原生检查。修复提交 `dd635066f43a1d377e58f7564f7d5643f01a4ade` 在 [macOS CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52889879784/job/163739032816) 的 npm 全套、Rust fmt 和严格 Clippy 均通过；Rust 单测试 38 Pass、4 Fail、1 Ignored，四个失败均是 `/var/...` 与规范化后的 `/private/var/...` 路径比较（同一物理文件），其中实际 socket 测试通过，后续核心/打包 job 跳过。[Linux 原生 smoke](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52889879820/job/163739033119) 实际生产构建、首次内联邀请与 Guide 标签可见、五步导览无文件变动、选择主题立即启用 Save 与精确状态、确认复制及真实保存均已执行；但是保存后 root import 由 `base.toml, extra.toml` 错变成 `themes/custom/ci-native-theme.toml, extra.toml`，保留 Base 的断言失败。这是实际数据保留缺陷（混合 font + cursor 的 Base 被误判为主题），不是测试误报；后续哈希/Reload/IPC 未跑。修复必须阻止丢失导入，而不是放宽测试。

- **R3（数据保留修复轮）**：只有独立的外观配置文件 (window/font/colors，排除 Base 专属字段和其他顶层设置/嵌套导入) 才能成为可替换主题；明确命名的 Base、其他混合文件、未知配置与嵌套导入继续参与真实合并，新增主题保持非目标 import 顺序。再次选择时复核旧角色，目录发现时混合文件给出配置管理诊断而不是可点击的危险主题。4 个 macOS 路径断言使用实际存在的 canonical 文件/目录，新增真实 Unix symlink 路径身份回归。`cargo test --locked --manifest-path tests/native-core/Cargo.toml` 41/41（38 单测 + 3 集成），覆盖复现的混合 Base/extra 两次真实 Save → Reload、未知字段/嵌套 import、原文件字节、真实 alias，174/174 bundled 复制/保存/重读；`cargo clippy --locked --manifest-path tests/native-core/Cargo.toml --all-targets --all-features -- -D warnings` 及 Rustfmt 均通过。Linux smoke 保持全部 import/哈希和真实 IPC 断言，进一步等待 Reload 可用、Current 标记及无错误，IPC 字号比较精确值；Python AST/CLI、状态门控专项通过。R3 提交 `6a2670726073eaa4c7cb01b3ef775ec4053451ea` 的 [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52890937374) **通过**：macOS verify 前端、fmt、严格 Clippy、45 个 Rust tests（1 ignored）及 41 个 core tests；macOS、Windows、Linux 三平台 package smoke 全绿（Windows/Linux 目标平台 native 回归及三个包构建/检查/上传通过）。这些是 CI 包验证，而不是签名/公证或所有平台 GUI 全验收。[实际 Linux smoke](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52890937372/job/163742496114) 确认首次邀请和五步导览、主题试览/实际复制/Save/Reload、全部非目标 import/preset 文件哈希通过；旧 Base 丢失缺陷在原生 fixture 中未复现。随后独立 Alacritty 进程在创建 socket 前退出；[诊断归档](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52890937372/artifacts/18300056025) 中 `alacritty.log` 明确报告 `Library libxkbcommon-x11.so could not be loaded.`，故真实 IPC 未执行；此为 runner 运行依赖问题而非已经测得的编辑器 IPC 功能失败。

- **R4（真实 IPC runner 依赖）**：补充 Ubuntu 24.04 上的 `libxkbcommon-x11-0` 与 `libxkbcommon-x11-dev`，编译前用 `ctypes.CDLL` 验证 versioned/unversioned 动态库可加载，保留此前所有真实 GUI/导入/哈希/IPC 断言。此修复仅调整 PR 专用 CI 与测试诊断；不重写已通过的编辑器逻辑，不把缺失库视作软件功能 Pass。新增早期 Alacritty 退出码与隔离日志最后 8192 bytes 的诊断，已用上轮真实失败日志和正反例验证；workflow YAML/只读权限、Python AST 和 CLI 入口通过。新 head 仍须完成 CI。

## 阻塞与下一步

第一次原生 Linux CI 已真实启动生产应用；本地云环境此前无 DISPLAY/WAYLAND 且 socket 创建 EPERM。R3 混合导入的 Linux 原生保存/重载及 macOS/三平台常规 CI 已通过；当前主要阻塞是 R4 真实 Alacritty 0.17 IPC 与后续验证，macOS/Windows/Linux X11/Wayland 的实际终端交互、800×600/DPI、辅助技术、性能、断网安装包和签名/公证等仍需逐项验证。文档 [PR #1](https://github.com/dev2019zheng/alacritty-config-ui/pull/1) 已合并；当前代码只在 Fork 的 [Draft PR #2](https://github.com/dev2019zheng/alacritty-config-ui/pull/2) 提交。master push 会自动触发 rolling prerelease，不能在原生和发布门槛未完成时合并。

## 完整验收状态

下表逐项登记部分可复查证据；Pass 表示该项定义的实际 fixture 已通过（不延伸到其他平台或 GUI）；Blocked 表示完整验收需要目前不可用的实际桌面、IPC 或多平台 CI，Not run 表示完整测试本轮尚未执行。部分验证通过不替代 Full Pass。

| ID | 功能 | 本轮部分证据及未覆盖项 | 完整验收 |
|---|---|---|---|
| G01 | 默认 TOML 探测 | N 默认路径 Unix/Windows、TOML/YAML 优先级；R1 真实 Linux 隔离启动并读取根配置，其他实际用户环境未验收。 | Blocked |
| G02 | Open Config | N 单文件/复杂导入读取；原生文件选择器、取消和权限错误未验收。 | Blocked |
| G03 | Reload | N 真实临时文件重读；F 草稿失败恢复，实际窗口重载未验收。 | Blocked |
| G04 | Save | N/C 显式保存和实际文件回读、F 失败重试、B 模拟选择后直接保存；Tauri 前端调用与实际重启未验收。 | Blocked |
| G05 | 文件安全 | N/C 原隔离 fixture 通过；R2 原生混合 Base 在主题保存后丢失直接导入；R3 精确 fixture、第二次切换/重读、未知/嵌套导入 core 测试及原生 Linux 混合 Base/extra 保存重载、非目标文件哈希均通过；仍需其余完整原生场景，不把单一 smoke 当全覆盖；跨平台权限另见 G07。 | Blocked |
| G06 | 未保存保护 | F save/retry/revert、B 页面草稿；原生关闭窗口与取消保护未验收。 | Blocked |
| G07 | 外部变更/恢复 | N/C 外部冲突、备份恢复、文件写权限 fixture；真实磁盘满和事务故障未验收。 | Blocked |
| G08 | 草稿一致性 | F 即时草稿与串行 native draft、B 跨页联动、R2 页面偏好白名单/导览排除回归；真实页面恢复、输入竞态/性能仍待验证。 | Blocked |
| G09 | 应用主题 Light/Dark | F 24 项 Token 对比、B 明暗切换保持保存禁用；原生重启偏好与所有弹层未验收。 | Blocked |
| G10 | UI 语言 | F 双语组件、B 中英文/暗亮偏好；R2 独立预览等待文本/标题与文档语言同步实现，真实 native 标题及全页原生重启未验收。 | Blocked |
| T01 | 主题目录 | C 174 个实际子模块文件均加载，四来源同名 path 分类及坏/空恢复测试通过；R1 原生 Linux 目录加载 174 个主题，其他来源原生 UI 未验收。 | Blocked |
| T02 | 搜索和过滤 | F 主题搜索/筛选组件，设计原型回归；实际 174 项原生搜索性能未验收。 | Blocked |
| T03 | 真实缩略图和 Current | F 颜色样例、精确路径、部分字段继承；C 174 个实际主题读取；全部原生缩略图视觉未验收。 | Blocked |
| T04 | 选择与预览 | B 选中→Save 可用、取消无写入；N/C 阶段化；R1/R2 原生选择主题即启用 Save，R2 精确待保存状态与确认复制之前文件哈希不变；R3 修复后真实 Linux 主题切换、保存/重载与文件哈希通过，其他原生场景待验收。 | Blocked |
| T05 | 复制预设 | C 174/174 预设复制→Save→重读且原件字节不变，N 放弃副本/冲突；R3 Linux 原生副本保存、源 preset 和额外导入哈希、精确 import 与重载均通过；其他平台/重启未验收。 | Blocked |
| T06 | 激活本地/自定义 | N/C 实际 import 与主题文件回读、B 应用后状态；真实 Tauri 激活/重启未验收。 | Blocked |
| C01 | colors.primary.background、foreground | F HEX 校验、B 无效禁用/合法立即预览、N 数据回写；原生颜色未验收。 | Blocked |
| C02 | dim_foreground、bright_foreground（旧版可编辑；当前退化） | F 可选值校验/撤销，N 扩展字段 round-trip；实际终端原色未验收。 | Blocked |
| C03 | normal ANSI 8 色（当前仅展示） | F 色板控件渲染，N/C 实际预设数据；实际终端色位未验收。 | Blocked |
| C04 | bright ANSI 8 色（当前仅展示） | F 色板控件渲染，N/C 实际预设数据；实际终端亮色未验收。 | Blocked |
| C05 | colors.cursor.text、cursor（旧版） | F Cell/RGB 别名，N 实际颜色字段；实际终端光标未验收。 | Blocked |
| C06 | colors.selection.text、background（旧版） | F Cell/RGB 别名，N 实际颜色字段；实际终端选区未验收。 | Blocked |
| C07 | colors.draw_bold_text_with_bright_colors | F 开关、N 字段模型；实际粗体呈现未验收。 | Blocked |
| C08 | colors.dim 八色 | F 自动 Dim，N 显式 Dim 与自动值切换，C 174 主题；实际暗色未验收。 | Blocked |
| C09 | colors.transparent_background_colors | F 组件、N 扩展字段回读；Alacritty 实际透明背景未验收。 | Blocked |
| C10 | colors.vi_mode_cursor | F 别名控件、N 扩展字段回读；真实 Vi 光标未验收。 | Blocked |
| C11 | colors.search.matches / focused_match | F 别名/高亮控件、N 扩展字段回读；实际搜索未验收。 | Blocked |
| W01 | window.opacity | F 数字校验、B 即时透明度、A CLI parser；原生窗口透明未验收。 | Blocked |
| W02 | padding.x/y 与 dynamic_padding | F 数值/控制，A CLI parser，N 回读；真实 padding 行为未验收。 | Blocked |
| W03 | decorations | F 选项，B 浏览器页及预览；OS 装饰行为未验收。 | Blocked |
| W04 | blur、dynamic_title | F 开关、N 模型；OS blur/dynamic title 未验收。 | Blocked |
| W05 | option_as_alt | F 版本/平台限制；原生 macOS Option 键未验收。 | Blocked |
| W06 | window.dimensions | N 独立尺寸从 0 编辑，F 数值校验；真实窗口启动尺寸未验收。 | Blocked |
| W07 | window.startup_mode | F 平台选择、N round-trip；真实三类启动模式未验收。 | Blocked |
| W08 | window.title | F 字段、N round-trip；真实窗口标题未验收. | Blocked |
| F01 | 系统字体发现 | N font-kit 真实 Linux 字体族检测；其他 OS 与原生选择器未验收。 | Blocked |
| F02 | normal、bold、italic、bold_italic family | F 四字形选择规则，N 模型与实际 font-kit；真实四字形渲染未验收。 | Blocked |
| F03 | 四组 font style（当前只读/旧版支持） | N 真实 Linux 字体样式检测与名称测试，F 样式规则；真实四种字形匹配未验收。 | Blocked |
| F04 | font.size | F 数值校验，A editor-generated TOML parser；真实字号未验收。 | Blocked |
| F05 | builtin_box_drawing | F 开关/样例、N 模型；真实 box drawing 未验收。 | Blocked |
| F06 | font.offset.x/y | N 扩展字段 round-trip，F 数值规则，A CLI parser；真实字距/行距未验收。 | Blocked |
| F07 | font.glyph_offset.x/y | N 扩展字段 round-trip，F 数值规则，A CLI parser；真实位移未验收。 | Blocked |
| R01 | cursor.style.shape | F 组件、B 预览，A CLI parser；真实光标未验收。 | Blocked |
| R02 | cursor.style.blinking | F 选择、N 字段模型，A CLI parser；真实闪烁未验收。 | Blocked |
| R03 | cursor.thickness、unfocused_hollow | F 数值、B 预览控件，N 字段；真实厚度/焦点未验收。 | Blocked |
| R04 | cursor.vi_mode_style | F Follow/Independent、N 字段；真实 Vi 模式未验收。 | Blocked |
| R05 | selection.semantic_escape_chars | F 编辑字段，N 模型；实际选词未验收。 | Blocked |
| R06 | selection.save_to_clipboard | F 开关、N 模型；真实复制到剪贴板未验收。 | Blocked |
| R07 | scrolling.history | F 数值、A CLI parser，N 真实文件；真实滚动历史未验收。 | Blocked |
| R08 | scrolling.multiplier | F 数值范围、N 真实文件；实际滚动倍率未验收。 | Blocked |
| R09 | cursor.blink_interval / blink_timeout | N 上游 10ms/0–255s 边界和无损保存、F 校验；真实闪烁周期未验收。 | Blocked |
| R10 | mouse.hide_when_typing | F 开关、A CLI parser，N 真实文件；实际隐藏鼠标未验收。 | Blocked |
| R11 | keyboard.bindings 编辑 | F 绑定规则/冲突/只读，N 多导入数组拼接、行归属/复杂绑定；真实键盘触发未验收。 | Blocked |
| R12 | mouse.bindings 编辑 | F 鼠标事件/版本门控、N 跨文件归属，A 0.17 WheelUp parser；实际鼠标触发未验收。 | Blocked |
| K01 | general.live_config_reload | N legacy/general 优先级与安全 patch、A 三版本 parser；实际 live_reload 未验收。 | Blocked |
| K02 | Root/Base/Theme 路径及文件选择（旧版） | N 路径、真实存在与权限，B 配置页；Tauri 对话框取消及真实路径选择未验收。 | Blocked |
| K03 | general.import 完整链 | N 递归导入顺序、重复/缺失/循环、旧顶层别名及数组拼接；R2 真实 native 混合 Base 导入丢失（Fail）；R3 精确混合文件及嵌套 import 的 core 回归通过，原生 Linux Base/extra+custom 顺序及重载哈希通过；实际 Alacritty 有效配置仍待 IPC/其他场景。 | Blocked |
| K04 | 单文件/缺少图层/复杂图层 | N 单文件、缺少图层/复杂导入；真实窗口加载未验收。 | Blocked |
| K05 | 归属与变更预览 | N owner 安全 patch，B 配置页摘要；真实路径/字段 diff 端到端未验收。 | Blocked |
| K06 | 保存备份、恢复 | N 真实备份/恢复及冲突测试；真实 Tauri 恢复 UI 未验收。 | Blocked |
| K07 | 真实版本检测与能力门控 | N/A 三个真实版本探测及门控、B 未安装演示；各真实 OS 门控未验收。 | Blocked |
| K08 | 高级组配置 | F 组件与输入规则，B 高级窗口/终端，D 引导；全部窄屏及键盘流程未验收。 | Blocked |
| P01 | 内嵌预览 | B 主题、HEX、透明度即时预览；其余配置样例未逐项原生验证。 | Blocked |
| P02 | 独立预览（旧版有、当前退化） | B 真实浏览器独立窗口同步换主题与透明度、关闭保留草稿；R2 补齐标题双语，本地构建通过；原生 Tauri 独立窗口仍待验收。 | Blocked |
| P03 | 折叠/拖动/窄屏 | D 折叠预览替代锚点；800×600 等窗口尺寸/DPI/拖宽未实际测量。 | Not run |
| P04 | 实际 Alacritty | A 三版本真实 parser/探测；R3 启动实际 0.17 进程因缺少 X11 键盘库退出，待 R4 复验真实终端交互。 | Blocked |
| E01 | 加载/异常/空状态 | N 诊断、F 输入异常/失败恢复，B 浏览器原型；真实文件/GUI 恢复路径未验收。 | Blocked |
| E02 | 输入与键盘 | F 输入校验及 D Escape/Back/Next；所有平台快捷键/焦点未验收。 | Blocked |
| E03 | 双主题视觉 | F 24 项核心 Token 对比，R2 扩充为 26 项（含卡片悬停 secondary/hover），B 双主题与页面；实际悬停及 12 张原生图/弹层/窄窗仍待验证。 | Not run |
| E04 | 真正的生产态 | L 生产构建及真实 native link；R1 Linux production Tauri 实际启动且确认不是浏览器 demo，其他平台未验收。 | Blocked |
| E05 | 性能 | C 174 主题临时文件测试通过；未测原生 UI 性能，不能当指标达标。 | Not run |
| E06 | CI 与打包 | L 本地 npm、cargo check/clippy/fmt、原生编译链接；R1 macOS 前端和 fmt 通过、Clippy 失败、三平台打包跳过；Linux 原生构建通过但 smoke 失败。R2 macOS 全部前端与严格 Clippy 通过，38 原生测试通过、4 路径断言失败；Linux 生产构建通过、真实保存遇导入保留缺陷。R3 常规 CI 全绿，45 native+41 core 测试、三平台打包 smoke 通过；原生 Linux GUI 保存重载通过，独立 Alacritty 启动缺库，R4 IPC smoke 待复验。 | Blocked |
| V01 | TOML 1.1 无损往返 | N/C TOML 1.1 inline/comment/未知字段；A 三版本真实 parser 与 0.17 多行临时 fixture；真实启动未验收。 | Blocked |
| V02 | 0.17 WheelUp/WheelDown | N/F 版本门控和扩展绑定回写，A 0.17 WheelUp parser；两个滚轮事件原生触发未验收。 | Blocked |
| V03 | window.resize_increments | N/A 版本门控，F 选择开关；真实 macOS X11/Wayland resize 未验收。 | Blocked |
| V04 | 0.16+ IPC get-config | N 真正链接的版本/参数/JSON 缺失/超时逻辑，socket 单测沙箱 EPERM；R3 macOS 实际 socket 单测通过，Linux 真 Alacritty 启动缺动态库、尚未执行真实 CLI IPC。 | Blocked |
| V05 | 系统配置 fallback | N 真实只读 fixture/副本原件不变、Unix/Windows 路径顺序；真实系统安装路径未验收。 | Blocked |
| V06 | Vi 动作与 Unicode 回归 | N/A 版本门控，F 绑定/Unicode 样例；原生 Vi/Unicode 17 渲染未验收。 | Blocked |
| V07 | window.level | N 扩展字段 round-trip、F 控件，A 0.17 parser；实际置顶未验收。 | Blocked |
| O01 | 首次内联邀请、无可用配置 | D React 初次邀请、关闭重挂载及偏好；R2 原生新鲜配置首次邀请及 Guide 标签可见、无自动导览、完成后消失；完整无配置/实际保存和重启尚未验收。 | Blocked |
| O02 | 五步可选教程、无副作用 | D/B 真实 Driver.js 五步；R1 Linux 原生五步 1/5–5/5、完成无草稿修改且隔离文件 SHA 不变；其他平台及完整原生命令记录未验收。 | Blocked |
| O03 | 无负担退出和本地持久化 | D Back/Skip/关闭/Escape/遮罩/重开持久化；原生重启及每步各退出方式未验收。 | Blocked |
| O04 | 生命周期及锚点 | D 页面还原/焦点/遮罩清理/折叠备用锚点；真 Tauri 窗口关闭及内存监听未验收。 | Blocked |
| O05 | 双主题、键盘、响应式与无障碍 | D/F 英中/明暗/键盘退出/对比度；800×600、辅助技术与真实原生焦点未验收。 | Not run |
| O06 | Driver.js 正式依赖及离线运行 | D/F 真实 npm 1.14.0（锁定、MIT 许可）、本地包及无 CDN；真实安装包断网路径未验收。 | Not run |
