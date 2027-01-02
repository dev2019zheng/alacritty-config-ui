# 功能追踪与验收标准

状态：PRD v1.4 Approved；原有 85 项 + v1.3 38 项 + v1.4 68 项＝191 项。新增 68 项全部 Not run；历史 123 项及完整状态保留，见 [VERIFICATION.md](VERIFICATION.md)。v1.3 R6 常规 CI 四 jobs 通过、实际 Linux X11 Alacritty 0.17 主 14 范围与独立 strict 7 范围通过，精确窗口只读 IPC 确认加载配置（不是直接渲染像素），文件哈希/身份/权限与授权 mtime 证据见 [R6 净化证据](evidence/v1.3-r6.md)。v1.3 的 38 项完整验收仍 Not run，不将专项结果代替全量验收。表中“现有/退化”来自重构前 v0.2.2 源码及 legacy 对照，不是今日实现状态。P0/P1/P2 为批准交付顺序，所有本次项目须完成而非占位；测试用真实隔离 fixture，禁止真实用户配置写入。

## 1. 全局与主题（P0）

| ID | 功能 / 来源 | 验收步骤与结果 |
|---|---|---|
| G01 | 默认 TOML 探测 | Mac/Linux/Win 有效默认目录可加载；显示实际路径及当前配置，不硬编码演示用户；无配置→打开/创建/重试。 |
| G02 | Open Config | 选择有效 TOML→加载→切页→保存；取消无变化。无效 TOML、YAML、不可读文件有原因及恢复，不覆盖有效旧会话。 |
| G03 | Reload | 外部改动后重新加载显示磁盘值；有草稿先给保存/放弃/取消，取消保持草稿。 |
| G04 | Save | 改多页字段→标记未保存→Save/快捷键→实际写入→重载与重启仍一致；无改动不重复写；半失败不能显示成功。 |
| G05 | 文件安全 | 带额外字段、注释、未知 imports、相对路径的 fixture：只改目标字段，字节或语义差异限于期望位置；非目标文件不动。混合 Base（font + cursor 等）及带其他设置/嵌套 import 的文件不可作为可替换主题；新增/切换主题必须保留这些直接导入及其顺序，路径别名按物理文件身份校验。 |
| G06 | 未保存保护 | 切换配置、重载、关闭窗口时正确提示；保存/放弃/取消逐一测试；切普通页面不丢草稿。 |
| G07 | 外部变更/恢复 | 打开后模拟外部编辑，保存前检测冲突，不静默覆盖；磁盘满/只读/失败维持 dirty + 备份可恢复。 |
| G08 | 草稿一致性 | 连续拖动滑杆/快速选择/跨页面编辑，最后一次有效输入为准，不出现异步响应回滚。 |
| G09 | 应用主题 Light/Dark | 每页、弹层和错误态切换无冲突；重启保持用户偏好；TOML 内容、终端颜色完全不因应用外壳切换而改变。 |
| G10 | UI 语言 | English/简体中文 切换和重启保持一致；所有页面、对话框和错误信息同步，不出现占位词条或重复混搭；终端配置不变。 |
| T01 | 主题目录 | 内置官方 submodule、themes/themes、themes、themes/custom 四种来源正常列出、分类；空/损坏文件只影响相关项并可恢复。 |
| T02 | 搜索和过滤 | 名称、来源与路径关键词可命中；四源、All、计数、名称排序一致；无匹配可清空条件。 |
| T03 | 真实缩略图和 Current | 每一主题的实际配色示例准确；同名主题不同路径不会误标 Current；部分配色明确继承来源，不虚构主题原色。 |
| T04 | 选择与预览 | 连续选择多个主题不落盘；选择不同主题即启用全局 Save，返回当前草稿且无其他改动则禁用；离开主题页丢弃未应用试览。对比真实颜色和字体/窗口片段（存在时），选中与实际激活状态区分。 |
| T05 | 复制预设 | 内置/本地 preset 复制到可写 custom 路径；名称冲突安全处理，原始文件哈希不变，保存后新主题可搜索、重启仍激活。 |
| T06 | 激活本地/自定义 | 选择正确路径→应用草稿→明确 Save；再次读盘匹配目标文件与 import。主题页全局 Save 与 Apply & Save 等价，内置/预设需确认复制名称（取消无写入）；本地/自定义直接应用并保存；仅有已应用草稿修改时 Save 不重复应用或覆盖手动配色；错误/只读禁用，失败保留草稿。 |

## 2. Colors、Window、Font

| ID | 现有字段 / 恢复项 | 验收标准 |
|---|---|---|
| C01 | colors.primary.background、foreground | 分别输入/选择合法 HEX，预览、TOML、重启三者一致。粘贴大/小写与非法字符串按规则处理。 |
| C02 | dim_foreground、bright_foreground（旧版可编辑；当前退化） | 两个 optional 值均支持添加、改值、清除；清除不残留原 TOML 键；正确显示继承默认。 |
| C03 | normal ANSI 8 色（当前仅展示） | black/red/green/yellow/blue/magenta/cyan/white 逐个编辑；预览对应样本改变，写入 normal 单独字段。 |
| C04 | bright ANSI 8 色（当前仅展示） | 8 个 bright 独立编辑，不能串改 normal；重载保持所有 16 色。 |
| C05 | colors.cursor.text、cursor（旧版） | 两项分别选择 #RRGGBB / CellForeground / CellBackground；符号语义与序列化正确。 |
| C06 | colors.selection.text、background（旧版） | 两项模式与 C05 一致；选区预览明确展示。 |
| C07 | colors.draw_bold_text_with_bright_colors | 开/关，正确改变可示范的粗体样例及配置。 |
| C08 | colors.dim 八色 | 与 Normal、Bright 和 primary.dim_foreground 独立设置、清除整组恢复自动计算；原生 ANSI dim 样例与复读一致，不生成错误默认字段。 |
| C09 | colors.transparent_background_colors | opacity 小于 100% 时分别比较默认与显式 cell background，切换真实 0.17 效果及写回。 |
| C10 | colors.vi_mode_cursor | 独立编辑 text/cursor 的三种合法 RGB/Cell 别名，主光标不被覆盖，在真实 Vi 模式中验证。 |
| C11 | colors.search.matches / focused_match | 各组 foreground/background 四项独立编辑（RGB/Cell 别名），真实普通匹配和焦点匹配样式及重启回读。 |
| W01 | window.opacity | 0%、1%、20%、100% 可用且写入 0.0、0.01、0.2、1.0；边界不截断既有合法值；预览在对照背景上表现变化。 |
| W02 | padding.x/y 与 dynamic_padding | X、Y 独立输入非负整数及真实边距；动态 padding 开关落盘；无效负数、超范围、非整数不提交。 |
| W03 | decorations | Full/None/Transparent/Buttonless；不适用平台说明且保留已存在的合法值；macOS 专属样式在 macOS 验证。 |
| W04 | blur、dynamic_title | 独立开关真实写入并重载；支持的平台验证模糊，其他平台注明预览/存储边界。 |
| W05 | option_as_alt | None/OnlyLeft/OnlyRight/Both 逐一回读，macOS 真终端验证，其他平台无错误承诺且保留配置。 |
| W06 | window.dimensions | 0/0 自动，合法非零字符列/行（至少 2 列、1 行）手动，禁止非法负数、溢出、小数；提示重启，原生新窗口尺寸验证。已有半零值按原生含义保留。 |
| W07 | window.startup_mode | Windowed/Maximized/Fullscreen/SimpleFullscreen 可用值按平台，保存后另开新 Alacritty 进程验证；macOS 专属项在其他平台保留但不新增。 |
| W08 | window.title | 含空格、引号、Unicode 的标题独立写回，与 dynamic_title 开关配合验证真实初始标题与动态标题。 |
| F01 | 系统字体发现 | 实际查询本系统字体和真实 face style，不使用 demo 字体清单；失败有恢复，旧值不会丢失。 |
| F02 | normal、bold、italic、bold_italic family | 四项逐个设置并回读，不能互相覆盖；一键统一 family 后可独立改。 |
| F03 | 四组 font style（当前只读/旧版支持） | 四项真实样式可选、可读写；未安装值明确提示并保留；模拟和真实终端对比可验证字体。 |
| F04 | font.size | 滑杆/数字输入/合法超常用区间均正确；保存以 pt 计，不发生 px→pt 错写。 |
| F05 | builtin_box_drawing | 开关读写且在真实 Alacritty 测试样例的 box drawing 中检查；无法模拟时不假称已生效。 |
| F06 | font.offset.x/y | 独立合法有符号整数（正/负/0）；非法值不截断，真实字符格字距/行距与写回确认。 |
| F07 | font.glyph_offset.x/y | 格内 x、y 独立合法有符号整数（正 y 向上）；不改变 offset 值，真实字形位置和复读确认。 |

## 3. Terminal 与 Configuration

| ID | 功能 | 验收标准 |
|---|---|---|
| R01 | cursor.style.shape | Block/Underline/Beam 选择，预览形状匹配，TOML/重启匹配。 |
| R02 | cursor.style.blinking | Never/Off/On/Always 保存、恢复，预览注明并验证真实光标行为。 |
| R03 | cursor.thickness、unfocused_hollow | 0–1 厚度边界，窗口失焦空心开关真实生效；Block 之外样例能看出厚度。 |
| R04 | cursor.vi_mode_style | UI 仅 Follow/Independent；None 和缺失都映射跟随，不触碰时保留表示，独立 shape/blinking 正确 round-trip；独立→跟随后真实 Vi 光标回退，不被其他光标操作覆盖。 |
| R05 | selection.semantic_escape_chars | 原始字符串含引号、反斜线及 Unicode 正确序列化和复读；不因格式错误吞字符。 |
| R06 | selection.save_to_clipboard | 开关前后在真实 Alacritty 对测试文本选区验证，不能只观察 UI toggle。 |
| R07 | scrolling.history | 0（禁用）、10000、100000边界正确写入；超上限提示且不静默丢值。 |
| R08 | scrolling.multiplier | 常用 1–20 可调、有效整数精确输入，边界与当前实际 Alacritty/模型限制一致；不允许 NaN/小数/溢出；真实滚动验证。 |
| R09 | cursor.blink_interval / blink_timeout | ms/s 分别校验并保存，s 取 0–255，0 秒表示不超时；ms 实际最短 10；在可闪烁模式真实测量间隔及停止行为，不能只测试动画。 |
| R10 | mouse.hide_when_typing | 真实终端输入时鼠标隐藏、移动后恢复，开关单项回读。 |
| R11 | keyboard.bindings 编辑 | 搜索、添加、编辑、删除、排序、撤销；键（含命名键/合法 scancode）、修饰键、含/排除模式、内建动作/字符可实际绑定且正确落盘，含常用 Vi/search 动作；真实快捷键触发、ReceiveChar/None 区别、同键多动作原生有序，不误删合法重复；保留未知/command 表项（不执行外部命令）。 |
| R12 | mouse.bindings 编辑 | 鼠标按键/合法数字事件、修饰键、模式、常用动作/字符的添加、修改、搜索、删除、排序真实写回；原生支持的鼠标动作触发且复杂已有项无损；0.17 滚轮新增见 V02。 |
| K01 | general.live_config_reload | 开/关均真实写入；开状态在原生终端实际修改并观察自动重载，关闭时不会误称即时生效。 |
| K02 | Root/Base/Theme 路径及文件选择（旧版） | 显示真实文件和所属角色；打开、取消、缺失、只读、损坏路径各有结果；重新选择按草稿流程。 |
| K03 | general.import 完整链 | 读入实际全部导入，添加/移除/调整必须有明确动作；额外导入、顺序、相对路径、不认识字段和注释不被无故丢弃；主题切换后实际重读仍须保留混合 Base 和其他导入。 |
| K04 | 单文件/缺少图层/复杂图层 | 无 import 的 root 保持正常编辑保存；缺失 Base/Theme 时可选择或创建；嵌套/循环/重复/跨目录路径按 Alacritty 语义处理或解释并阻止不安全写入。 |
| K05 | 归属与变更预览 | 保存前能查看实际受影响文件和字段；未知字段及其他文件保持原样；Root、Base、Theme 更新正确，不能仅清掉 dirty。 |
| K06 | 保存备份、恢复 | 对临时 fixture 实际产生备份；恢复流程明确确认，复读原文件；失败报告实际受影响路径，不假成功。 |
| K07 | 真实版本检测与能力门控 | 使用安装的 Alacritty 可执行文件版本输出，显示路径/平台；0.17.0、0.16.1、0.15.1、未安装/未知/探测失败场景正确。版本或平台禁止新增不兼容项，原值保留；未知时不显示假版本，不阻断合法基础配置，重试可恢复。 |
| K08 | 高级组配置 | 每种语言/主题均能打开高级组并用键盘完成操作；折叠前后草稿一致，非法输入状态可定位，窄窗没有绑定表横向溢出或无法操作行。 |

## 4. Preview、异常、可用性与发布

| ID | 功能 | 验收标准 |
|---|---|---|
| P01 | 内嵌预览 | 各页共享同一草稿，颜色/字号/字形/字符格间距/偏移/内边距/透明度/装饰/标题/光标/选区/搜索高亮即时可见，标明哪些只是模拟；无假命令输出变化。 |
| P02 | 独立预览（旧版有、当前退化） | 创建真实独立 Tauri 窗口；主窗口编辑、换主题、加载同步，关闭再开状态正确、不产生多余窗口或事件监听泄漏。 |
| P03 | 折叠/拖动/窄屏 | 800×600、1024×768、1480×900、1920×1080、1x/2x DPI；可到全部控件，无横向溢出、遮挡或焦点陷阱；展开、折叠、改变宽度真实可用。 |
| P04 | 实际 Alacritty | 用临时真实 TOML 启动官方 Alacritty；验证保存→live reload（需重启项另开窗口/进程）→颜色、字体、窗口、键鼠/Vi 交互及有效配置对比；按平台记录限制与截图/日志。 |
| E01 | 加载/异常/空状态 | 无配置、损坏 TOML、权限不足、主题无结果、主题目录错误、字体错误、网络不可用分别可诊断并恢复；界面仍可使用其他不依赖功能。 |
| E02 | 输入与键盘 | Tab/Shift+Tab/Enter/Esc、平台 Save/Open 快捷键、HEX/数字/下拉/颜色选择器、错误反馈、可访问焦点逐个测试。 |
| E03 | 双主题视觉 | 六页×2、重要弹层×2、窄窗×2、高级组/键鼠表及版本和 IPC 状态截图对照设计系统；无残留旧渐变、线框套娃、叙述 filler、文案混搭、硬编码颜色冲突。WCAG AA 目标用工具验证。 |
| E04 | 真正的生产态 | Release 构建由真实 Tauri 命令驱动，mock 开发适配器不能在正常生产 App 被调用。每个按钮有可观察结果，无 TODO、空处理器、假 toast、原生错误栈泄漏或永恒 spinner。 |
| E05 | 性能 | 174+ 主题加载、滚动、搜索和页面切换测量；目标按 PRD，不能仅滚动一张手工 demo。 |
| E06 | CI 与打包 | npm ci/typecheck/build；cargo fmt/clippy/test；本地开发启动、平台 smoke；macOS DMG/tar、Windows setup/MSI/zip、Linux AppImage/deb/tar 检查应用、主题、许可证；只有真实签名/公证才标注。 |

## 5. 0.17.0 兼容与原生回归（P0）

下列 V ID 与兼容性审查相同（不另创重号）；以该表的实际验收为准。

| ID | 功能 | 验收标准 |
|---|---|---|
| V01 | TOML 1.1 无损往返 | 0.17 fixture 含合法多行 inline table、尾逗号、未知键、注释、数组顺序及额外 import；只改目标字段，重新解析/真实 0.17 启动无错。旧版 0.15.1/0.16.1 输出用其实际 parser/启动验证，既有高级语法不做静默重写。 |
| V02 | 0.17 WheelUp/WheelDown | 在 0.17 编辑两个事件的合法修饰键和动作，用实际滚轮触发并再次加载；0.16/0.15 不新增此事件，已有不支持项仍逐项保留并提示。 |
| V03 | window.resize_increments | macOS/X11 和 0.17 Wayland 原生调整测字符格增量，保存/复读；旧 Wayland、Windows 等不适用环境提示且保留已有字段。 |
| V04 | 0.16+ IPC get-config | 启动隔离 Alacritty 会话、确定目标 socket/窗口，用户动作只调用 get-config；实际运行值与文件/草稿对比、时间与差异正确；0.17 返回未报告键鼠项标缺失，不能伪称一致；旧版、Windows、IPC 不可用（含错误 socket/无窗口、解析失败）可诊断。验证未写入文件、未改变草稿或发送 config/reset/启用 IPC。 |
| V05 | 系统配置 fallback | Unix 真实发现逻辑按上游路径优先级验证，含无用户配置、系统目录存在/缺失/只读；选择用户目录创建副本的动作需明确确认，系统原件哈希不变；Windows 不伪造 /etc 路径。 |
| V06 | Vi 动作与 Unicode 回归 | 0.16+ 已支持的新增 Vi 动作按版本可选、绑定后原生触发；Unicode 17、0.17 内建块状字符/box drawing 真实样例，旧版本限制清楚；不过度声称所有字形由浏览器精确模拟。 |
| V07 | window.level | Normal/AlwaysOnTop 实际写回，0.17 原生受支持窗口管理器验证置顶行为；不支持平台保留字段并说明，不能以 Web 预览作为通过。 |

## 6. 自愿新手引导（P0）

| ID | 功能 | 验收标准 |
|---|---|---|
| O01 | 首次内联邀请、无可用配置 | 清空应用偏好，首次可用配置进入 Themes 仅出现一条短、可关闭的邀请，不自动启动 tour。在用户决定前，预览重新挂载或刷新不会让邀请提前消失；主动跳过、开始、完成或首次成功保存后停显。无可用配置/加载失败时没有邀请或 overlay，仍可 Open/Create/Retry，随后配置可用才有资格显示一次。其他页及普通操作无阻塞。 |
| O02 | 五步可选教程、无副作用 | 用户明确 Start 才通过真实 Driver.js 打开 tour，逐步核对 1/5 打开配置、2/5 主题、3/5 预览/应用草稿、4/5 左侧设置和配置页入口、5/5 明确 Save 写入；Next、Back、Done 正常，不要求点击真实配置控件来完成。比较前后草稿、文件哈希、写入/应用原生调用记录，跑完或退出均不改配置、不触发 Open/Apply/Save；用户主动编辑/保存仍走 G04/G06/T04–T06。 |
| O03 | 无负担退出和本地持久化 | 紧凑邀请可关闭/Skip/Later；tour 每一步分别测试关闭、Skip、Esc、遮罩点击，立即结束且无确认弹层。完成/跳过/退出后重启、切换配置/语言不重复邀请，仍可通过工具栏 Help / Quick start 重开；确认偏好持久化且用户 TOML 未更改。 |
| O04 | 生命周期及锚点 | 连续启动/关闭、多次重开、窗口/配置/界面改变、目标缺失、卸载场景，安全定位到当前可见目标或退出；无残留 overlay、高亮、监听器、滚动锁，恢复焦点到入口或可用备选；无多实例冲突，实际控件持续可用。 |
| O05 | 双主题、键盘、响应式与无障碍 | English/简体中文、Light/Dark、800×600 和普通窗口五步可读可操作，样式一致、不会溢出或挡关闭操作。Tab/Shift+Tab/Enter/Esc、屏幕阅读器标签/进度、焦点恢复、减少动画偏好均通过实际 UI 测试。 |
| O06 | Driver.js 正式依赖及离线运行 | 固定 driver.js@1.14.0 及 lockfile、使用正式 JS/CSS 库和 MIT 许可证随包分发；不自写引擎、不走 CDN/遥测、无网络请求。断网启动应用和原型各执行完整引导、退出、重开；检查真实 bundle、许可及网络日志。原型本地 bundle 的通过不替代正式 Tauri 引导验收。 |

## 7. v1.3 三项新增验收（P0；38 项）

| ID | 功能验收（成功和失败分支） | 状态 |
|---|---|---|
| DC01 | 正常/无 root/坏选中文件/旧有效会话独立诊断；不影响草稿与磁盘，行列精确或明确未知。 | Not run |
| DC02 | TOML 语法、类型、范围、枚举、Unicode、重复键、dotted/inline/AOT；三版本真实解析器对照 1.1 差异。 | Not run |
| DC03 | 合法但 UI 不支持、env、复杂数组、未知字段保留；未知版本/无 CLI 明确有限覆盖。 | Not run |
| DC04 | 来源链、同文件重复引用、legacy precedence、数组拼接、字段有效来源；真实 0.17 IPC 对照可报告字段。 | Not run |
| DC05 | 缺失/坏/非字符串/cycle/depth>5/symlink/只读；原生跳过或不完整图明确，禁止危险修复。 | Not run |
| DC06 | 三版本及各平台/restart 规则与真实探测，WheelUp/Down、Wayland、macOS-only/blur；既有值保留。 | Not run |
| DC07 | 白名单修复 diff、取消零变更、接受仅 dirty、Save/重读、非目标 hash 不变；冲突/预设/只读拒绝。 | Not run |
| DC08 | 外部编辑/并发扫描/保存/Profile 切换使旧计划失效；半失败回滚，草稿保留。 | Not run |
| DC09 | 隔离真实三版本 .yml/.yaml CLI 迁移；嵌套、相对/~/绝对、混合 TOML、重复引用、null/注释差异；原件 hash 不变，新 root 实际加载。 | Not run |
| DC10 | 迁移取消、碰撞、路径逃逸、不可读、CLI 缺失/异常/超时/输出坏/中断，原件目标不变，重试另存成功，只有明确 Open 才激活。 | Not run |
| DC11 | 原生 Light/Dark×EN/ZH、键盘/窄窗/空态/取消/过期/加载/错误及辅助技术。 | Not run |
| DC12 | 离线、配额、取消、安全日志；实际携带敏感 env/命令，证明检查不执行配置脚本；原生 CI 和三平台验收。 | Not run |
| AUTO01 | 默认手动关闭监听，跟随系统默认为严格模式（兼容 Root mtime 关闭），UI 明暗不触发 Save/终端文件写入；升级旧策略/新建/导入 Profile 不继承 opt-in。 | Not run |
| AUTO02 | 两槽选择、预览、草稿、取消零磁盘变化；非活动槽保存不更新 active。 | Not run |
| AUTO03 | 首次授权准确路径/diff/备份，事务只写管理文件及精确 import；原 base/theme/preset/绑定/非颜色 hash 不变。兼容通知须独立明确确认已验证 Root 路径及仅 mtime 副作用，默认不触碰 Root。 | Not run |
| AUTO04 | 真实 OS Light↔Dark ≥10 轮；默认严格模式首次设置后完整退出/重启受影响 Alacritty 进程一次，后续每次只替换 active、Root SHA/身份/权限/mtime 不变；兼容 opt-in 分支须证明启用 import 前已运行的同一实际目标进程/窗口不重启并真实切换 ≥10 轮，每次仅 Root mtime 通知、其 bytes/身份/权限等不变；重复/同色去重，无额外通知。0.16+ 仅准确目标窗口只读 IPC/可复核观察，0.15.1 实际终端观察；不以全局或其他窗口值冒充。 | Not run |
| AUTO05 | 无 IPC、live reload 关闭、CLI 未安装；区分系统/磁盘/兼容通知/准确终端确认，未经证据不宣称生效。live reload off 无 mtime 通知、不擅改开关；首次严格模式完整重启指引，不仅新开同一进程窗口，不自动关闭或启动终端。 | Not run |
| AUTO06 | Root 颜色覆盖、legacy imports、混合主题、相对路径、循环/缺失/Nix symlink/只读/多 Profile 共用冲突安全拒绝，Doctor 可定位；兼容通知前必须核验 Root 所有权、规范路径、真实文件身份与安全权限，任何危险链接/歧义拒绝。 | Not run |
| AUTO07 | dirty/Save/恢复操作期间暂停最新系统事件，恢复后只应用最终期望，草稿不丢失；未成功提交 active 内容变化、仅预览/非活动槽/重复事务不触碰 Root mtime。 | Not run |
| AUTO08 | 外部编辑、权限失败、中断、并发实例/重复事件不抢写，保留最后成功颜色，可恢复；兼容模式 Root 已变/身份冲突/通知失败时不重写、不替换不安全路径，清晰区分 active 已保存与通知失败/原生未知，不伪成功。核对 Root SHA256、inode 或文件 ID、权限及 mtime。 | Not run |
| AUTO09 | 暂停保持 active，恢复复验；恢复启用前配色/保留当前并解除管理两分支、外部冲突保护；撤回兼容通知后继续严格模式，下次真实变化只更新 active，不更新 Root mtime。 | Not run |
| AUTO10 | 前台默认、托盘与登录启动独立 opt-in、Quit/禁用/卸载清理、重启补偿，不残留未经授权监听。 | Not run |
| AUTO11 | macOS/Windows/Linux X11 与 Wayland 各真实系统信号和终端生效；严格/兼容通知 0.17 主验收、0.16.1/0.15.1 回归；使用真实准确目标终端而非模拟、全局或未确认窗口值；不可支持的环境明确降级。 | Not run |
| AUTO12 | 双语、两种外壳主题、键盘、状态/错误/取消，真实系统/期望/磁盘/兼容通知/准确终端已验证状态区别；兼容开关明确仅 mtime、默认关闭与可撤回；无网络/遥测/写 IPC。 | Not run |
| PRF01 | Default 固定置顶且不可移除/改名/任意换绑（UI 与后端双重保护，清单损坏/restart 仍保留）；按三版本/平台发现实际路径；无文件显示内置值，只有显式确认才创建；只读/损坏交 Doctor、不自动修复；选择器搜索、键盘、明暗双语、窄窗、重启恢复。 | Not run |
| PRF02 | 新建空白、登记既有、重名/别名/缺失/权限异常处理，外部 hash 不变。 | Not run |
| PRF03 | 复杂图深拷贝（嵌套、相对/绝对、重复、特殊字符、TOML1.1/旧版、未知/注释）；只改副本；失败清掉 staging 不注册。 | Not run |
| PRF04 | 共享基线真实优先级；标量 overlay 生效且 Base 不变；继承数组删除/不可表达拒绝；外部变更冲突。 | Not run |
| PRF05 | 自定义改名/移除/重定位不删移原文件，不停止已有终端；全部自定义移除后 Default 仍存在；移除当前项时遵循草稿保护并回 Default；清单损坏、保存失败、重启恢复。 | Not run |
| PRF06 | dirty/主题试览/无效输入切换三分支；Save/目标读失败、快速切换与过期异步事件无串写。 | Not run |
| PRF07 | 各 root Save/备份恢复隔离、外部修改保护、独立预览不显示已切走数据。 | Not run |
| PRF08 | 实际 shell/cwd/env 编辑回读，空格/Unicode/argv、缺 shell/目录、旧键和权限冲突，日志不记录 env 值。 | Not run |
| PRF09 | 三平台实际启动 Default（无 --config-file、正确默认发现/无文件时内置值）与不同 root 的自定义 Alacritty 0.17 窗口、两色/标题/cwd/shell；自定义启动不改全局配置，发现路径变化或坏文件不可虚报；0.15.1/0.16.1 回归，失败不虚报。 | Not run |
| PRF10 | 首次或参数变更授权、外部命令/环境审查不自动 launch；无 CLI/版本未知, dirty 启动三分支及保存失败不会启动。 | Not run |
| PRF11 | 目录包 export/import round-trip、相对导入、机器依赖、敏感排除、不带授权；路径逃逸/链接/碰撞拒绝。 | Not run |
| PRF12 | Doctor scope/过时计划拒绝，路径身份哈希不串。 | Not run |
| PRF13 | Auto 与 Profile 唯一路径/默认关闭/移除停监听；Default 无真实可写文件不可启用自动主题，实际根变化暂停策略；跨 Profile 并发/共享基线冲突，其他源原 hash。 | Not run |
| PRF14 | 现有六页/五步引导/主题选中 Save/已有 85 项回归；新增项真实功能无占位，缺证据不得标通过。 | Not run |

### 7.1 新增验收执行顺序
1. 每个 Rust 核心 fixture 的失败分支及文件哈希；TOML 1.1/1.0、原生实际解析/导入顺序对照。
2. TypeScript/设计 Token 与 EN/ZH 测试；开发 mock 仅验证交互状态。
3. 实际生产 Tauri + 目标 Alacritty 版本；Linux Xvfb 真 GUI/IPC；macOS/Windows 实机（Intel 与 Apple Silicon 如有对应包）、Wayland，平台实际生效。未验证的功能不得标 Pass。
4. 权限、恢复、后台退出和安装卸载；签名、公证及稳定版本门槛分开记录。禁止以跳过断言解决失败。

记录格式：`ID | SHA | 平台/版本 | fixture/步骤 | 实际结果 | 日志/哈希 | Not run/Pass/Fail | 待验收说明`。原型只记录设计交互测试，不填入真实验收列。

## 8. 证据记录与 DoD（Definition of Done）

当前实际进展与逐项结果见 [VERIFICATION.md](VERIFICATION.md)。

**每个 ID 单独验收**，不能用“页面完成”代替功能。每次测试应在 HANDOFF.md 或阶段验收报告中写清：ID、 commit SHA、系统/Alacritty 版本、步骤、预期与实际、截图/日志/文件 diff、Pass/Fail/Blocked/Not run、复测日期。

最少测试集：
- UI 组件/状态测试（两种主题、变化后草稿、快速输入、错误和键盘、新手引导首次资格与持久化、显式启动/退出、清理与焦点）。
- Rust 单元/集成测试（TOML 1.0/1.1 fixture、inline table、字段归属、保存、重载、额外 imports、单文件、冲突、备份、非法值、可选字段、无权限、绑定顺序、版本/平台能力门控和真实 IPC 查询的失败边界）。
- Tauri 真实运行端到端：主题从搜索到保存再打开，全部设置组 round-trip；独立窗口；真实系统字体；真实 Alacritty 临时配置，0.17.0 主验收，0.16.1/0.15.1 回归；macOS、Windows、Linux X11/Wayland 分清适用能力及真实结果。浏览器开发 mock 仅用于视觉/前端流程验证，不能代替原生验收。
- Driver.js 引导离线原生验证，检查安装包依赖/许可证、无网络或遥测、无写入副作用；浏览器视觉测试单独记录。
- CI 现有完整检查与三平台打包，至少在可用原生环境执行对应平台 smoke。没有实际执行的项如实标 Blocked/Not run，并列出运行步骤；不视为通过。

最终交付门槛：表内所有本次 ID 完成且有可核验结果；正常操作无未处理错误，已知真实异常有设计的恢复路径；产品负责人验收完整视觉与功能；如无法满足某一项，不发布、不隐藏，不降级为占位，先解决或取得明确范围变更批准。


## 9. v1.4 新增验收（68 项，Not run）

2027-01-02 范围及评审原型已批准，正式冻结；全部新增步骤须真实验收。

| ID | 模块 | 完整验收条件 | 状态 |
|---|---|---|---|
| NPL01 | Native Preview Lab | 默认即时模型保留；用户显式 Try 才进入原生，未安装/版本未知/二进制不符均可恢复；无配置显示模型或明确内置值试览，绝不自动创建 Default。 | Not run |
| NPL02 | Native Preview Lab | Saved/Draft/Theme trial/Auto 非活动槽严格辨别来源、待保存状态不变；真实草稿的单项色/字号变化可试览，Saved 实际保持旧值，主题试览未应用。 | Not run |
| NPL03 | Native Preview Lab | 生成实际版本可解析的视觉 allowlist TOML，完整复核源字段/强制安全替换；无原 import、shell/env、command/chars bindings、hints/bell/debug 外部路径；含恶意 fixture 仍不执行其命令。 | Not run |
| NPL04 | Native Preview Lab | 真实已选绝对二进制、结构化 argv、固定 bundled helper、最小环境和唯一临时 cwd；含空格/Unicode 路径正确，链接/替换/版本变更/资源错误/缺依赖安全拒绝。 | Not run |
| NPL05 | Native Preview Lab | 固定有限 ANSI 样本、四字形和 Unicode 样本在实际原生窗口展示；helper 不能变 shell、不会执行输入/子进程/网络；控制字符、超限标量/任意参数安全拒绝。 | Not run |
| NPL06 | Native Preview Lab | 真实 macOS/Windows/Linux 目标版默认键鼠动作及 hints opener、默认新进程/新窗口路径已审计并实际测试禁用（空配置不能作证明）；无写 IPC/OSC52/自动剪贴板修改。 | Not run |
| NPL07 | Native Preview Lab | 实际两个独立真实 A/B 窗口，标签/版本/来源正确、最大并发受控；一侧失败明确报告与清理，不将同一进程/网页窗口当双侧已启动。 | Not run |
| NPL08 | Native Preview Lab | 0.17 三个平台及 X11/Wayland 实际视觉效果：颜色/透明度/字体/字符网格/内边距与安全窗口默认配置，特殊窗口模式经明确选择才试；不支持 blur/装饰等真实门控。 | Not run |
| NPL09 | Native Preview Lab | 准备/刷新/停止时校验 RootIdentity/GraphRevision/外部变化、Auto 与当前草稿/Profile 的竞态；旧计划拒绝、新结果不串页、现有窗口标快照过期；未保存草稿不丢失。 | Not run |
| NPL10 | Native Preview Lab | 用户关闭/窗口关闭/刷新/取消/超时/退出/失败收回所属子代与临时目录；同名其他进程/旧 PID/未知归属完全不动；Windows Job/Unix 子进程实际验证。 | Not run |
| NPL11 | Native Preview Lab | 中断/崩溃恢复、路径替换和文件占用清理安全，旧会话目录身份不符拒绝删除；源 Root/Base/Theme/preset/自动主题哈希、mtime、文件身份/权限及备份不变。 | Not run |
| NPL12 | Native Preview Lab | 进程发起/helper 就绪/真实窗口验证/观察/模型证据分级，原生失败、timeout、CLI output limit 不报假成功；无终端内容、键盘、env、原始日志采集或网络上传。 | Not run |
| NPL13 | Native Preview Lab | 0.15.1、0.16.1 实际 CLI 与 native preview/helper 回归，Linux X11/Wayland、macOS、Windows 各注明实际支持与 Not run；包内 helper 架构/签名/权限/无外部运行时依赖、离线可用。 | Not run |
| NPL14 | Native Preview Lab | 两种应用主题、两种语言、800×600 窄窗、键盘/焦点回退、关闭/过期/错误正常；不影响原独立 Webview、Guide、普通 Profile Launch 和原 123 项流程；不新增第七页。 | Not run |
| FD01 | Font Doctor | 四个字形各自实际系统 face 查询、显式值/继承/默认及匹配来源正确；Normal 存在、Bold/Italic 缺失等分别识别，现有原值不改。 | Not run |
| FD02 | Font Doctor | 同名/本地化/generic family/集合 index/variable font/合成样式区别，实际 face identity 与候选/未知准确；无法解析、安全权限拒绝可恢复。 | Not run |
| FD03 | Font Doctor | 固定样本 ASCII、Nerd PUA、Powerline、CJK、Emoji、box drawing 按每 face 实际码点 cmap 查询，有/无/未知与 x/y 分母正确；参考具有已知覆盖的许可合规 fixture。 | Not run |
| FD04 | Font Doctor | 自定义单码点本地检查，有效代理对表示单个补充平面标量时正确接受，未配对代理项、ESC/C0/C1/DEL/双向或格式控制/行分隔符/任意多行/超限拒绝；不执行/拼接输入，不保存用户文本或上传。 | Not run |
| FD05 | Font Doctor | 真实母字形 advance/等宽 metadata 和测量容差、比例字体与固定宽度 fixture、双宽/零宽/缺失字符正确隔离；不能由 CSS 判定真实终端。 | Not run |
| FD06 | Font Doctor | 实际平台 fallback API 可证时才列候选，版本化匹配日志只展示受控证据；无可用 API/真实最终 face 未确认时 Unknown，不伪报 Alacritty 最终 fallback 链。 | Not run |
| FD07 | Font Doctor | Emoji ZWJ/组合和 VS 样本只能作原生视觉观察，单码点命中不等同完整 shaping；不同 Nerd Fonts 版本/PUA 字形差异不宣称通用支持。 | Not run |
| FD08 | Font Doctor | `builtin_box_drawing` 真开关、0.17 内建字符与旧版差异在实际窗口验证，文件缺字但内建可见的分支不标错误；0.15.1/0.16.1 回归。 | Not run |
| FD09 | Font Doctor | 用户显式采用已安装候选仅改变当前正确 face 草稿；取消/单项撤销/实际 Save 回读、未知字段及其他 face/Profile/主题原样保留；不创建虚构 font fallback 键。 | Not run |
| FD10 | Font Doctor | 慢字体枚举/坏字体/字体集变化/路径身份改变/外部编辑/切 Profile/Cancel 均中止或过期，缓存有限且不会串 face，离线不阻塞正常页面。 | Not run |
| FD11 | Font Doctor | Font Doctor 与配置 Doctor 导航、Native Preview Lab 复用实际样本；标清所选 face、系统候选、模型、真实用户观察、证据来源，未安装原生程序仍能做本地支持的静态检查。 | Not run |
| FD12 | Font Doctor | 三平台原生字体查询与测试用许可字体覆盖证据；双语两主题键盘/窄窗/焦点，字体不自动安装/下载、无数据上传、扫描/试览不触发 Save；原 Font 功能完整回归。 | Not run |
| TS01 | Theme Studio | 原主题来源/筛选/搜索与选择 Save 行为保留；收藏实际主题，跨重启本地持久，收藏/取消/筛选无 TOML 或草稿/Save 修改，同名不同源独立。 | Not run |
| TS02 | Theme Studio | 路径别名/移动/缺失/损坏收藏可见且不猜同名、不删文件；本地偏好损坏可恢复、切 Profile 不串数据。 | Not run |
| TS03 | Theme Studio | A/B 同固定样品/字体，明确 saved/draft/candidate/slot 来源、有效值/继承，交换/关闭/窄屏均不改现有草稿及磁盘；明确采用才启用 Save。 | Not run |
| TS04 | Theme Studio | Compare/Contrast/转换旧结果在 source hash、root/profile/slot/revision 变化后失效，异步返回不能覆盖别的目标；外部内容读取错误明确。 | Not run |
| TS05 | Theme Studio | W3C sRGB 比率黄金测试黑白=21:1、同色=1:1、阈值使用未四舍五入数；正常/高亮/暗色与 foreground/background、样例 cursor/selection/search/hint/indicator/footer 明确配对。 | Not run |
| TS06 | Theme Studio | 透明度 <1、transparent 背景策略、动态 Cell*、truecolor/OSC/用户自设色时报告“配置/示例/未知”边界；不声明 WCAG 终端认证，不采集桌面、不假最小对比度；软件 UI AA 不回归。 | Not run |
| TS07 | Theme Studio | 单处建议展示前后色值、实际目标与样例比率；取消零写入，采纳仅明确草稿且可撤销；用户低对比度仍可正常保存。 | Not run |
| TS08 | Theme Studio | 0–15 映射现有 Normal/Bright；16–231 默认 6×6×6、232–255 灰阶和 16/255 边界准确；阻止 15/256、负数、非整数/无效 RGB 的 indexed 写入，缺失值不物化。 | Not run |
| TS09 | Theme Studio | 真实三版 indexed 覆盖/清除回退及重复索引首项胜出（含两级 imports）；保护原顺序、注释、非法/未知行；共享只读有效来源不能假覆盖，安全副本可行。 | Not run |
| TS10 | Theme Studio | hint start/end 独立固定 RGB/Cell* 保存与回读，真实标签首/后字符；indicator 两个独立 None/显式色及实际反向 primary；footer 独立明确定义/省略回退；都用真实三版终端样例验收。 | Not run |
| TS11 | Theme Studio | 本地 TOML 色片段与混合配置显式提取，TOML 1.0/1.1 版本回归；不跟随 import/执行其他字段/改原件；支持色值往返且未知/非颜色损失可见。 | Not run |
| TS12 | Theme Studio | iTerm2 标准 XML/普通二进制 plist：ANSI 0–15/主色/光标/选区正确映射，Light/Dark variant 与通用回退明确；导出合法 sRGB 8-bit 映射可复读。 | Not run |
| TS13 | Theme Studio | 非 sRGB/ICC、legacy/无色域、alpha、超范围/NaN、精度压缩及不支持 iTerm2 字段真实报错或显式接受损失，不能静默近似/改变 opacity。 | Not run |
| TS14 | Theme Studio | Windows Terminal 单 scheme/多方案/明确本地 settings schemes，JSON/JSONC、#rgb/#rrggbb、purple/brightPurple 映射与可选字段，实际导出单 scheme；从不改真实 WT settings 或执行 profile/action。 | Not run |
| TS15 | Theme Studio | 导入/导出准确映射表及不支持/缺失/动态符号/目标默认/扩展字段损失；取消、出错、无有效源、必要颜色未知均零写入；有效跨格式 round-trip 用明确交集验证，不称完整无损。 | Not run |
| TS16 | Theme Studio | 本地文件 size/深度/数量、XML 外部实体/远程 DTD/重复键/损坏二进制、JSON/JSONC/TOML 重复键与恶意命令/path 数据安全拒绝；无网络请求，原件不变，敏感非颜色字段不进入输出/日志。 | Not run |
| TS17 | Theme Studio | 原子 no-clobber 新建/导出与源 revision、目标权限/别名/系统/预设/已有路径碰撞、并发改动、失败清理、重新解析成功才提示；导出草稿不写当前 Root、不清除 Save 状态。 | Not run |
| TS18 | Theme Studio | 手动采用明确 Save/复读、原归属/未知字节/备份不回归；Auto 目标 Light/Dark 明确且无串写，非活动槽保存不改变 active 或 Root metadata；活动槽完整快照及恢复、strict/已授权 mtime-only 边界、dirty/外部冲突等均维持 AUTO01–12。 | Not run |
| TS19 | Theme Studio | 双语、明暗外壳、键盘/焦点/屏幕阅读器、800×600 窄窗、警告不只颜色、真实 256-grid/对比可操作；现有 174 套预设实际读取/应用与源文件保护复验。 | Not run |
| TS20 | Theme Studio | 真实 Tauri+固定 Alacritty 0.17.0 和 0.16.1/0.15.1 原生对照，安全临时 fixture 及实际渲染/配色来源证据；macOS/Windows/X11/Wayland 按实际支持执行，外部目标 iTerm2/WT 真实验证独立记录，未运行项明确 Not run；原版本 123 个 ID 保留。 | Not run |
| SS01 | Shortcut Studio | 版本/平台目录精确 SHA、order、位置、内部动作与原生非 test 分支对照；Windows Alt+Enter/macOS Command/Linux 共用，动态协议不假作静态表。 | Not run |
| SS02 | Shortcut Studio | 无安装/未知/0.18-dev/跨平台参考只读，WheelUp/Down 0.17、0.16 Vi 新动作兼容门槛，历史未知行不改。 | Not run |
| SS03 | Shortcut Studio | 真正多层 import、重复引用、数组合并、默认/custom/继承/覆盖 provenance、未知源不可编辑，稳定源内行身份。 | Not run |
| SS04 | Shortcut Studio | 独立测试 native triggers_match 默认删除与 contains(required)/notmode 运行匹配，大小写/同义 mods/特殊键/位置；disjoint required 可共存、互斥模式均覆盖，两结果清楚区分。 | Not run |
| SS05 | Shortcut Studio | Ctrl+L 与平台多动作真实顺序、有意重复不自动去重，实际隔离终端多条件/模式行为；跨文件重排拒绝。 | Not run |
| SS06 | Shortcut Studio | 覆盖/取消覆盖/恢复、None vs ReceiveChar 单行及有序同组行为，真实自有 helper 接收字节与原生动作。 | Not run |
| SS07 | Shortcut Studio | 聚焦键鼠捕获、release/repeat/IME/Dead/AltGr/位置、手工录入，Esc/失焦/取消清理、不可识别不猜；无全局记录。 | Not run |
| SS08 | Shortcut Studio | 显式 native 自有窗口诊断，三平台实际 --print-events 与 Winit scancode 往返能力、焦点过滤/限额/进程清理；不可用明确手工兜底。 | Not run |
| SS09 | Shortcut Studio | 精确 diff、撤销、显式 Save 往返，限定目标源变更；inline/AOT/Unicode/注释/未知/command/既有 chars 原样或必要语义保留，保护源 hash 不变。 | Not run |
| SS10 | Shortcut Studio | 外部修改、快速录入、切 Profile、保存失败、备份恢复、Auto 事件使旧 plan 失效，单写者隔离、草稿不串、无配置/只读不写。 | Not run |
| SS11 | Shortcut Studio | 与 Hint 触发冲突/三版本 dispatch 差异；0.17 IPC 缺失显示未知、模型标签，不伪称运行键表；无用户命令、宏、shell 执行。 | Not run |
| SS12 | Shortcut Studio | macOS/Windows/Linux X11/Wayland 可用组合真实 UI 明暗双语、焦点、键盘、窄窗、筛选、可恢复错误与旧版本 native 回归。 | Not run |
| SH01 | Smart Hints | 默认隐式 URL 与显式空/非空 enabled 区分，平台实际默认只读；首次新增两种明确决策，取消零写，恢复正确，不重写既有 command。 | Not run |
| SH02 | Smart Hints | URL、POSIX/Windows path、SHA、UUID 模板真实目标引擎编译，命中/不命中/边界/Unicode 例，默认 Copy，不断言路径存在或链接安全。 | Not run |
| SH03 | Smart Hints | Native hybrid DFA/smart-case、inline flags、转义、lookaround/backreference 错误、空匹配/复杂度/worker 限额/取消/超时、Unicode offset/命中限制，不冻结 UI/不持久上传样本。 | Not run |
| SH04 | Smart Hints | 实际 alphabet/regex/hyperlinks/post_processing/persist/action/binding/mouse 合法配置往返，旧版作者化验证，command/unknown 与未编辑源 hash 保留。 | Not run |
| SH05 | Smart Hints | 原生 Copy/Select/MoveViModeCursor/Paste 在隔离终端固定样例实际观察，Paste 风险提示，任意命令无执行；样本 raw match 与真实 OSC8/网格软换行及后处理分别展示。 | Not run |
| SH06 | Smart Hints | 快捷键共享捕获/模式冲突/多 Hint 顺序，真实 0.15.1/0.16/0.17 dispatch 对照，标签/鼠标修饰、mouse reporting Shift fallback、mouse Hint 首个命中及 OSC8 优先、persist 留证。 | Not run |
| SH07 | Smart Hints | 嵌套 import/数组拼接、shared/readonly/无法归属、复杂 command/未知版本保留，仅自有行改；不能跨文件伪装删除，默认行为变化清楚确认。 | Not run |
| SH08 | Smart Hints | Diff/取消/撤销、外部改动/过期拒绝、Save 失败/备份恢复、切 Profile/并发 Auto 不串写、源与非目标 hash 对照。 | Not run |
| SH09 | Smart Hints | 普通文本、软换行、OSC8、隔离 TUI/alt-screen 键鼠与 0.17 已报告 hang 风险有界真实测试；timeout 清理 owned child，不宣称修复上游；0.15/0.16 回归。 | Not run |
| SH10 | Smart Hints | 可用平台真实 UI 明暗/双语/无障碍/键盘/窄窗，无 Alacritty/未知版本/编译失败/失焦/取消时可用降级；无占位，不以预览代替 native。 | Not run |


精确版本与特殊 fixture 合同见 [兼容性](COMPATIBILITY.md) §7 和 [实施计划](IMPLEMENTATION_PLAN.md)；不是新增 ID。
