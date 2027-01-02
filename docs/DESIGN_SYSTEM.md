# 界面与设计系统

版本：与 PRD v1.4 Approved 对齐（2027-01-02）。六页、明暗、双语与既有交互不变，v1.3 已合并但完整原生验收仍不足；v1.4 尚未实现。§1–8 保留既有批准合同，§9 为已批准增量。
本设计系统描述统一的应用外壳；Alacritty 终端的用户配色不归外壳 Token 管理。

## 1. 视觉方向：克制的桌面设置工具

以内容为中心，以正常比例的设置行代替仪表盘。界面有原生桌面应用的紧凑、秩序和安静感；不是重装饰的 landing page，不模仿某个品牌的标识或素材。两套主题采用相同的组件尺寸、布局与信息层级。

- **结构**：侧栏、连续工作区、预览区三块。区域靠背景层次和一条分隔线区分，禁止每块内容再套数层线框。
- **文字**：系统无衬线（macOS SF 思路、Windows Segoe UI、Linux system-ui）；路径、数字、代码用系统等宽。无大号衬线标题、强制全大写、超宽字距、空泛 eyebrow。
- **颜色**：以中性色为主，仅蓝色作为选择/主动作强调，错误/成功/警告用语义色。预览保留用户任意终端颜色，不用应用色替换。
- **细节**：平面、低对比区域分隔、轻盈的弹层阴影。内容卡片仅在主题缩略图等确实具有独立视觉单元时出现。禁用光晕、玻璃、胶囊标签堆叠、大面积渐变、连续阴影、无意义图标和 filler。
- **文案**：简短名词或确定动作，描述仅说明必要约束。界面语言统一：English/简体中文 两套完整词条（默认 English）；可在应用偏好中切换并持久化，不写终端 TOML。不出现「链路」「拉起工作台」「当前链路有异常」等内部术语。不要用“预览始终同步”等营销句填充终端画面。

## 2. 明暗主题 Token（已批准，统一集中定义）

| 语义 Token | Light | Dark |
|---|---|---|
| app/background | #F5F6F8 | #121417 |
| surface/content | #FFFFFF | #1A1D21 |
| surface/sidebar | #F0F2F5 | #171A1E |
| surface/raised | #FFFFFF | #22262B |
| input/background | #FFFFFF | #22262B |
| text/primary | #20242B | #EEF0F3 |
| text/secondary | #505B6B | #B3BCC8 |
| text/muted | #646F7E | #919EAF |
| divider | #E2E6EB | #30353D |
| input/stroke | #8994A3 | #6F7B89 |
| interactive/hover | #E9EDF3 | #2A3038 |
| interactive/selected | #EAF0FF | #26354D |
| accent | #2857D7 | #8DAAFF |
| accent/on | #FFFFFF | #111925 |
| focus/ring | #2857D7 | #A0B9FF |
| success/text | #187348 | #79D5A6 |
| warning/text | #8C510B | #F5C278 |
| danger/text | #BA303B | #FF9EA7 |

这组值为设计方向，实施时对每个真实前景/背景组合做对比度测试；正常正文 ≥4.5:1、较大字号 ≥3:1、必要控件边界与明显焦点 ≥3:1。错误/警告/成功使用图标＋文字；浅色错误不能出现浅粉字配白底。Focus 有 2px 明显环与 2px 间距。高对比或减少动画偏好须保留可用性。

**主题规则**：根节点统一设置 data-theme（light/dark）及 color-scheme；组件只读取语义变量，禁止散落的固定 white/black/rose class（终端内容自身颜色除外）。Light 不得出现暗黑外壳残留，Dark 不得出现未着色白色弹层。选中状态必须在两个主题清晰显示。系统偏好只作为第一次初始值，手动切换保存到应用 UI 偏好，不写入 alacritty.toml。

## 3. 尺寸与布局

- 4 px 基础网格；常用间距 4/8/12/16/24/32 px。页面标题 22 px/28，分组标题 14–15 px、设置名 13–14 px，正文 13–14 px，辅助文字 12 px。数字用等宽或 tabular-nums。
- 全局工具栏 52–56 px；侧栏 208 px（窄屏 56 px 图标栏或菜单）；内容区 padding 24 px（窄窗 16）；设置行 44–48 px；输入/按钮 32–36 px，最小可交互高度 32 px，列表行可点击区域 ≥40 px。
- 圆角：输入/普通按钮 6 px，面板 8 px，预览终端外框 9–10 px，弹层 10 px。非主要按钮为透明/轻填充；避免圆形药丸按钮。Icon 使用统一的 16–18px 线性图标、同一视觉重量。
- 原生窗口建议默认 1480×900，最小 800×600；≥1280：左栏＋内容＋宽 340–420px 可拖动预览；1000–1279：预览变窄或默认折叠；800–999：预览独立抽屉/窗口。页面与预览区各自滚动，顶部固定。Tab 顺序按工具栏、导航、当前页、预览。长文件路径截断但 tooltip/复制提供完整值。不得使用 body min-width:1180px 强制溢出。

### 布局草图（不是可运行应用）

```text
┌ Alacritty     alacritty.toml   • 未保存        Open  Reload  [Save]  ☀/☾ ┐
│ Themes      │ Themes                  Search...   Source ⌄ │ Preview    │
│ Colors      │ All  Bundled  Local preset  Local  Custom   │ [弹出] [收起]│
│ Window      │ ┌ Tokyo Night ┐  ┌ GitHub Light ┐             │ ┌ shell ─┐  │
│ Font        │ │ $ git status│  │ $ git status │             │ │ $ ls    │  │
│ Terminal    │ │ actual ANSI │  │ actual ANSI  │             │ │ 正常/B/I│  │
│ Configuration│ Tokyo Night        GitHub Light              │ │ ANSI …  │  │
│              │                           [复制并应用]       │ └────────┘  │
│              │ 主题列表                                    │ 当前草稿    │
└──────────────┴─────────────────────────────────────────────┴─────────────┘
```

明暗模式的布局完全相同。每个页面标题只出现一次；预览不是每页重复生成的大卡片。

## 4. 组件协议

| 组件 | 规则 |
|---|---|
| Navigation | 选中用浅填充＋强调条或图标，未选中无单独线框；工具提示即使缩起也可用 |
| Toolbar | Save 唯一实心主动作；禁用条件可解释；Open/Reload 中性，Tooltip 给快捷键 |
| SettingRow | 左侧 label，右侧控件；必要说明最多一行，长说明在帮助入口中 |
| QuickStartStrip | 首次可用配置的 Themes 内联邀请（未操作前重新挂载仍可见，主动决定或完成首次保存后停显），单行或自然换行、小尺寸、无需阅读即可关闭；主文案 + Start + Skip/Later 不形成第二主工具栏，不留无用空白 |
| GuidedTour | Driver.js 真实高亮与弹层，统一明暗 Token；五步进度、上一/下一/完成与始终可见的关闭/Skip，背景点击或 Escape 立即退出；任何步骤不强制设置变更 |
| AdvancedSection | 有语义标题、展开状态清楚、键盘可操作，默认折叠；展开不改草稿，错误/修改状态可定位；不重复整页标题 |
| BindingTable | 搜索、键盘/鼠标切换、触发键/事件、修饰键、模式、动作/字符、行操作与顺序；保留未知/command 行为只读，冲突警告不误判合法多动作 |
| CompatibilityHint | 版本/平台限制、需要重启、未安装、IPC 不可用与未知有清晰文字；禁用控件旁保留现存值，支持/未验证状态严格区分 |
| RuntimeCompare | 只读：实际版本/路径/目标窗口、文件/草稿与运行值、差异/缺失标识和查询结果；不能用运行结果覆盖用户文件 |
| Input/Slider | 数值有单位、直接输入、步进；编辑时保持合法草稿，不跳值，错误紧贴控件；焦点明确 |
| ColorField | 同一原生可访问颜色选择器、HEX、别名切换、色块名称；不把颜色作为唯一提示 |
| Select | 菜单使用当前主题 Token，键盘筛选、上下键选项、Esc、Enter、滚动边界 |
| ThemeTile | 一个真实终端示例、名称、来源、Current 标记；无多层包框；选中/应用区分；宽度自适应 |
| Dialog/Popover | 轻遮罩、单层弹层、标题+必要说明+明确按钮；焦点陷阱，Esc 取消，不展示装饰卡片 |
| Toast/Inline error | 成功短消息、错误给具体原因和恢复；长技术细节可展开/复制，禁止假成功 |
| Empty/Loading | 保留布局骨架，短文案与真实下一步；无无限 loading、no-op 按钮或假数据 |
| Preview | 真实配置样式，文字、ANSI、光标/选区、font face，外壳独立于终端内容；只有已支持的模拟能力 |

## 5. 六页页面设计重点

**Themes**：使用搜索＋轻量筛选栏，首次可用配置可显示可关闭的快速入门条，真实终端预览卡网格（2–4 列随宽度）。选择中的卡片只增加单条强调边/填充与选中标志；不为每张卡堆叠状态药丸。右侧显示真实主题试览和明确应用/复制动作。选中非当前主题时全局 Save 立即可用、状态为「主题未保存」，可直接应用并保存；预设需确认复制。离开 Themes 放弃尚未应用的试览，其他页面 Save 仅保存草稿。明暗外壳切换不影响终端 Save。

**Colors**：上部 Primary 色值（4 项）和底部 ANSI 2×8 色块，标签放在色块外；光标和选区颜色分组，快捷选择固定色或 CellForeground/CellBackground。高级设置默认折叠但可通过键盘展开，包括第三组 Dim ANSI 8 色（可恢复自动计算）、透明背景范围、Vi 光标及普通/焦点搜索色。遵循实际 CellForeground/CellBackground 别名，不用默认色冒充自定义色；颜色弹层和样例统一处理。

**Window**：单列设置行，Window decoration 用 4 个图示小选项（均有文字、平台限制），下方 opacity、Padding X/Y（滑杆或输入）、动态 padding/blur/title、Option as Alt。高级窗口包含启动列数/行数（自动或手动）、启动模式、置顶、按字符格缩放、标题；启动字段旁短文本标明需要重启，版本/平台限制有实际说明。无空白列，不堆文字卡。

**Font**：上方尺寸和字体族快速选择，四个 font face 以紧凑表格或 4 行表现 family + style。高级字体包含字距/行距及格内字形偏移四个带单位的有符号整数（y 方向解释）；右侧 Unicode/块状字符/对齐样例可对比。字体不存在有可读小提示，不写入虚构字体。

**Terminal**：Cursor、Selection、Scrolling 三级分组，简洁行控件；可模拟的光标/选区有明确当前样例，其他行为不以虚假动画替代。Vi 使用 Follow/Independent 两种状态（None 与未配置都跟随），Independent 提供 shape/blinking 两项。高级区放闪烁间隔/超时、输入时隐藏鼠标与完整的 Keyboard/Mouse 可编辑绑定表。表内使用局部筛选、紧凑列与添加/编辑弹层，窄窗变为带完整标签的行内布局；0.17+ WheelUp/WheelDown 与 Vi 动作依版本可用；不执行外部命令、不用假鼠标或系统效果演示充当原生验证。

**Configuration**：三个当前文件以紧凑行展示绝对/相对路径和状态；完整 import 列表、变更摘要、live reload、历史备份操作。增加轻量的「Alacritty」版本/可执行路径/平台小节及只读运行中配置对比，失败时给重试/选择目标，不悄然开启 IPC；差异及 IPC 未报告字段用文字注明，非覆盖操作。缺失、只读、冲突以对应行说明与可行动作，不用堆叠整屏警告。默认页面还是 Themes。

## 6. 新手引导（低打扰，v1.2）

保持原界面层级：在 Themes 标题和筛选间显示单行小提示（可自然换行，正文约 13 px），例如「30 秒快速入门」+一行简短的入口说明；只有 Start 才进入五步介绍，可用 Skip/Later/关闭无负担地继续编辑。无配置/加载失败场景不放引导条，优先 Open/Create/Retry。完成、跳过、关闭均只保存本应用偏好，不写终端 TOML；全局工具栏 Help / Quick start 非主动作且可随时重开（没有可用配置则引导至已有打开/创建入口）。

| 步骤 | 高亮目标 | 简短中文示例 / English |
|---|---|---|
| 1/5 | 全局 Open 按钮 | 打开配置：自动发现已有 TOML，也可手动选择。 / Open your config. Choose a different TOML file if needed. |
| 2/5 | Themes 搜索及列表入口 | 选择主题：浏览真实配色，选中可预览并启用保存。 / Find a theme. Selecting previews it and enables Save. |
| 3/5 | Preview 或窄窗可见的 Preview/Apply 入口 | 先预览；应用可继续编辑，保存可一步应用并保存。 / Preview, then Apply to continue editing or Save in one step. |
| 4/5 | 左侧导航，窄窗图标导航 | 探索其他设置：配色、窗口、字体、终端；配置页管理导入和备份。 / Make it yours. Use the sidebar to edit settings and manage configuration. |
| 5/5 | 全局 Save 按钮 | 只有明确保存才会写入配置。 / Save writes your changes to the config. |

上一步 / 下一步 / 完成作为文案而非强制动作；同一层 Popover 足够，不另叠加系统 Dialog。关闭、Skip、Esc、遮罩点击随时立即退出。温和遮罩仅为定位，高亮不使真实外壳变形；弹层宽度随窗口适配，不挡住关键关闭按钮。用 `surface/raised`、`text/primary`、`text/secondary`、`divider`、`accent`、`focus/ring`、按钮/圆角规格；箭头和阴影与原有弹层一致，禁止白色默认 Driver.js 样式出现在暗黑或反向。保留键盘操作顺序、焦点自动恢复、屏幕阅读器可读标题/步骤计数；减少动画偏好禁用过渡。锚点不可用时优先切换实际可见对应控件/安全退出，不显示浮空空白提示；退出/卸载彻底清理遮罩、事件和临时样式。

采用 [Driver.js 1.14.0](https://driverjs.com/docs/installation) 本地打包版本，用其 [Configuration](https://driverjs.com/docs/configuration) 的步骤、进度、关闭和生命周期接口；通过 [Theming](https://driverjs.com/docs/theming) 的 popover class/样式覆盖接入本项目 Token。引导不应执行 Apply 或 Save，不依赖 CDN、自制导览引擎或分析 SDK。

## 7. 视觉验收交付

设计阶段交付 12 张完整主页面快照（6 页 × 2 主题），另加主题选择详情、颜色编辑、字体下拉、首次无配置、未保存确认、保存失败/冲突、独立预览窗口、800×600 窄窗状态、高级分组展开（Dim/搜索色、启动属性、间距/偏移、闪烁）、键鼠绑定编辑/冲突/版本禁用、运行中配置读取与不可用/缺失状态，以及首次可用配置的邀请条、五个真实高亮步骤（明暗双主题）、跳过/关闭后无残留、无配置与 800×600 窄窗的入口状态。每张使用代表性真实可行的数据（不要 Lorem ipsum）；明确只是设计图还是已运行应用截图。实现阶段将同一快照重新由运行应用采集对照验收，不能用静态原型截图代替已实现的证据。

## 8. v1.3 新增交互与技术合同（Approved）
继承上述既有设计系统的桌面工具风格：相同语义 Token、侧栏/工作区/预览三栏、4 px 网格、约 52–56 px 工具栏，纯色、必要分隔线、表格和紧凑设置行。保持 Save 唯一顶栏主按钮；危险操作用局部确认对话框。明暗两套、EN/ZH，路径等宽截断且可查看/复制；正文、焦点对比度满足现行规则。宽窗三栏，窄窗预览收起/抽屉，最小 800×600；Tab/Enter/Esc、焦点返回、屏幕阅读器文字与图标不只靠颜色。

### 8.1 页面交互
| 面板 | 视觉与行为 | 空/异常 |
|---|---|---|
| Configuration / Doctor | 首屏一行检查状态 + Check；异常列表有严重程度、字段、路径与行；点击展开证据、有效来源及建议；修复 diff 在单层对话框，批准加入全局草稿 | 无配置/坏 TOML 可检查选中文件；取消、过期、部分扫描明确；仅在可确定修复路径时给动作 |
| Themes / Auto | 配色模式单行，系统跟随展开 Light/Dark 两槽，实际状态与预览区；操作栏 Pause/Resume/Disable、设置后台选项折叠默认关闭 | 无系统信号/冲突/只读时显示原因与手动或 Doctor；不把自动色当普通主题 |
| Topbar / Profiles | 当前名、状态和下拉搜索；Default 固定置顶、显示锁定及实际发现来源（或内置默认值），无移除、改名、换绑动作；Manage 在 Configuration；Launch 为次要独立按钮，执行前确认实际配置与命令；列表＋详情（非后台仪表盘） | 未登记的当前配置仍工作；加载/失败/无 shell/未安装均有入口；移除非物理删除 |

### 8.2 共用数据与事务边界
S13 确立共用合同（具体序列化 DTO 以源码为准），前后端同一份合同：
- `ProfileId UUID`, `RootIdentity(canonical path, filesystem identity when available)`; 清单 schemaVersion、name、description、rootPath、kind(current/external/independent/shared)、launchSettings、lastOpenedAt、autoPolicyRef。保存在应用 data 路径，原 TOML 无 UI 元数据。禁止用字符串路径直接假设同一文件；处理 macOS /var↔/private/var、Windows 大小写及 reparse point、硬链接（不能可靠判定即拒绝管理）。
- `GraphRevision(rootId, epoch, draftRevision, snapshot hashes)`；每次读、写、诊断、事件带目标。切换后丢弃旧异步结果；每根/规范化真实文件身份存在单一写协调者。重叠的 Profile 文件不能并行写；队列、取消、启动前检查 Save 状态。
- 所有文件操作先确定归属、权限、语义及路径安全；计划列可读的精确 before/after、完整目标和快照 hash；显式确认、原子暂存、复验、同文件系统 rename、失败清理/恢复；写入后重新读取成功才标 Saved。原有备份恢复保持按 root 隔离。禁止绕符号链接到只读/Nix/store、系统/preset、绝对/相对路径越界、已有输出覆盖、TOCTOU 静默覆盖。
- 处理外部修改：暂停待处理自动事件与旧修复计划，提供重新读取/取消/由用户确认的安全副本；保留草稿与最后有效文件。并发程序锁按管理目标，不可靠的锁保护直接拒绝危险写操作。
- 本地无网络遥测。日志不落用户原始 TOML、env、参数、私密路径、任意 stdout/stderr；仅受控错误码/脱敏摘要。测试只用临时目录。外部 CLI/Launch 结构化 argv、可信已选执行文件、超时/限额；不得执行配置中的 shell、bindings/hints/bell 作为验证步骤。

### 8.3 Doctor 合同
`Diagnostic { code, severity, scope, file, span?, fieldPath?, relatedSources[], sourceKind(disk|draft|runtime), reportStatus, explanationKey, suggestionKey, fixability }`。原始 AST 行列、Unicode、多行/inline/AOT/dotted/重复键；未知行列明确显示未定位，不猜数。静态规则以固定官方版本/源文件、平台、置信度维护；未知字段与合法 UI 未支持字段只提示并保留，env 任意合法键及复杂绑定/hints 不误报。严重级：Error（损坏/明确不支持）、Warning（风险/待确认）、Info（合法覆盖/未编辑）。

树图按真实递归路径及每次引用建图；官方 0.15.1/0.16.1/0.17.0 源码 `IMPORT_RECURSION_LIMIT=5`（root 深度 0，深度 5 加载但不跟随其 import），现有 app 32 是已查明差异；不能把过深分支合并值宣称生效，需修正原生语义与保护诊断。缺失原生跳过、坏分支部分生效；有效值来源父/同级后优先、表递归、数组拼接，兼容旧顶层 import/live_config_reload 的实际优先级。合法覆盖仅 Info。IPC 0.16+ Unix 只读，0.17 未返回键鼠则未知，Windows 无 Unix IPC。TOML 1.1 仅 0.17 目标；用真实旧版验证 1.0/1.1 差异。

扫描时可取消，建议上限 2 MiB/单文件、16 MiB/总读取、512 引用记录；超限部分报告与明确状态。退出/切换/外部 hash 变更令报告失效。规则不覆盖全上游 schema 的地方标明范围。版本/平台测试包含 WheelUp/Down、Wayland resize_increments 0.17、macOS OptionAsAlt/SimpleFullscreen、blur 的实际平台，未知 compositor 不判定生效。

修复仅规则白名单：例如旧 live_config_reload 移至 general 下且同文件无歧义，并经图优先级验证；冲突则只给建议。差异接受后只标 dirty，统一 Save；取消零写入，保护外部源。迁移使用选定真实 CLI `migrate --dry-run -c <isolated_snapshot>`，按版本实际 help/行为校验；它是迁移工具，不是完整 schema lint。上游仅识别 .yml 转换分支，.yaml 在暂存时映射 .yml；先只读 manifest 展开源路径、独立复制、处理混合 TOML 和 YAML、逐文件转换再重接安全相对导入；不能依赖 --skip-imports 在 TOML 生效。原件 hash 不变，输出必须结构化解析/源语义核对；YAML 注释/anchor/null 等损失显式提示；失败/不确定拒绝生成新 root。另存新目录确认、重新读成功才完成；不自动切换当前。

### 8.4 自动主题合同
`AutoPolicy {rootIdentity, lightSnapshot, darkSnapshot, activePath, enabled, pausedReason?, lastSystemMode?, lastAppliedHash?, allowTray, allowLoginStart, reloadCompatibilityOptIn?}`；稳定路径位于明确可写管理目录，绑定唯一 root。首次显式授权事务仅新增完整 color-only 快照/active 及精确 import，原主题非色内容不迁走。每次完整替换 active，不增量叠加。有效颜色覆盖检查包括 root 自身、其他层、legacy imports、名字重复/跨根共享；若原生结果不可安全表达，拒绝启用并定位 Doctor。原预设永远只读。

系统检测：macOS AppKit effectiveAppearance；Windows 系统应用颜色偏好；Linux XDG Desktop Portal Settings color-scheme 及 change 信号（X11/Wayland 实测后各自确认），不可用/无偏好不猜测。应用 UI 的 data-theme 不可作为信号。状态 Off / Ready / Active / Paused / Error，分别显示系统偏好、期望 slot、磁盘实际、终端确认（仅证据存在）。10 轮切换、去重/防抖；默认严格模式仅替换 active；live reload off 解释完整重启终端进程，不强设开关；Alacritty IPC 保持只读。现有槽的普通颜色编辑指定 Light/Dark；未活动槽不写 active；Pause 停写，Resume 复验并赶上系统，Disable 需明确恢复原配色或保留当前并解除管理（冲突不覆盖）。

**经批准的热重载兼容设置（09:43 UTC）。** 在自动主题高级设置提供“严格（仅 active）”默认行为及独立明确的“兼容通知（Root mtime）”开关；首次启用向用户解释，完整退出并重新启动受影响 Alacritty 进程一次，让原生 watcher 采用新 import 图（常驻 daemon 情况下只关窗口不算）。兼容开关只属于已存在且验证安全的唯一可写 Profile，不跟随外壳主题、托盘或登录授权，不随复制/导入迁移，不默认从旧策略开启。打开时列出确切 Root 路径，明确仅 mtime 变化；关闭立即停止此类通知，保留正常磁盘主题更新。

后端：所有权限、root/文件身份、快照哈希、路径所有权、写者协调与用户 opt-in 重新验证；仅当 active 文件内容真实变化、事务成功且 live reload 为 true 才发送通知。通过持有核验对象的安全文件句柄调用 mtime-only API，禁止重新打开未经核验的路径、跟随危险链接、写零字节/追加注释/重新写 TOML、替换文件或调用 shell touch 代替检查。验证 Root 内容 SHA256、文件身份（Unix inode/device 或 Windows volume/file index）、权限不变；不主动设 atime 或其他字段；OS 可能自行记录 ctime。重复或同色、非活动槽、仅预览/取消、暂停/dirty、无系统信号、失败/过期/只读或身份冲突均不得触发。若 active 已保存而通知失败，状态分别显示磁盘已应用、兼容通知失败/终端未知，提示重新验证或用户手动完整重启；不得自动重试危险写入、伪造终端确认、用写 IPC 或进程终止作为兜底。通过真实系统偏好、磁盘 active、Root metadata/hash 与同一已运行目标窗口的实际只读配置分别验收；0.15 无可用 IPC 时须真实原生观察而非假值。严格模式一次完整重启后至少 10 次真实转换；兼容模式须在启用 import 前就存在的原 Alacritty 进程/窗口实际验证 10 次、无额外重启，含所有无操作/失败分支；AUTO01/03–09/11–12 仍为通过门槛。

后台默认关：开启托盘后关闭窗口可保持监听，仅支持平台/可见托盘；登录启动是独立授权且可撤回。真正 Quit 停止当前进程；仅显式登录授权仍可在下一次登录启动。禁用/取消登记执行应用自有策略清理，不删用户 TOML。卸载/移除程序后的启动项清理仍是 AUTO10 门槛，不得用普通退出代替。无法支持时禁用理由；不承诺关闭后自动切换。多个启用 Profile 仅各自独占路径可并行；选择另一个不是自动授权或停其他策略。

当前代码：固定 Tauri autostart 插件 2.5.1 仅由 macOS LaunchAgent 路径使用，先检查路径可安全表达；Windows 使用带引号且显式所有者的 HKCU Run 项并核对系统 StartupApproved，Linux 使用独占命名、精确内容校验、转义后的 XDG autostart 桌面项（AppImage 指向真实镜像）。这是为避开固定插件底层 auto-launch 0.5 在 Windows/Linux 未转义执行路径的已查明风险；不提权，不修改其他应用启动项。手动删除 AppImage/便携包/DMG、NSIS/MSI/deb 卸载清理均需目标系统实测；当前未获通过证据，建议卸载前先在应用撤销登录启动。官方 NSIS 插件注册项的默认清理不自动涵盖本项目自有键名。

### 8.5 Profiles 合同
本地 manifest 原子保存；稳定 UUID 标签与路径分离。保留内置 reserved ID（如 system-default），始终重建逻辑 Default，清单中不能伪造、移除、改名或改写其绑定规则。按目标版本官方优先级与实际环境变量发现默认 TOML/YAML：实际原生自动发现仅 `.toml` 后 `.yml`（`.yaml` 可主动交给 Doctor 迁移，不是 Default 自动发现）；UNIX XDG 前缀目录含 XDG_CONFIG_DIRS（默认 /etc/xdg）再非前缀、HOME 与 0.16+ /etc fallback，Windows APPDATA；区分实际文件、无配置（显示已建模内置值子集）、损坏/不可读（明确诊断）。不创建默认文件；显示 Open / 显式创建配置，写入仅经过用户确认、目标可写且能被原生发现；缺文件时不启用自动主题写入，不能冒充实际持久化。Default 可复制为独立 Profile（无文件时显式新建空白配置由 Alacritty 采用实际内置值；编辑器仅表示已建模子集，三版本原生内置值尚未独立核对）；原文件与预设不变。初次发现/打开 external 不自动登记；新建、复制及登记均显式动作。名称唯一、路径身份验证，失败不改变当前；manifest 损坏保留原备份、提示恢复；原 Open 仍可用。Rename 不 mv，Remove 不 rm，不杀进程。重定位需要验证 root 及关联策略，失效策略默认暂停；Default 只允许重新探测，不允许任意重定位。检测实际默认路径变化时使旧报告/auto 策略失效；若有未保存草稿保留旧目标并提示冲突，用户确认后重新加载，不能把草稿自动写入新目标。最后编辑对象失效/移除时回到保留的 Default 状态。

独立复制完整已保存图，重用应用已有 copy_to_user 逻辑但独立完成实际 staged write/register；深拷贝映射每个源一次、保留重复引用顺序和相对路径、未知字段与注释、原件与 preset hash。不允许残留未声明的外部 import、循环/不完整复制。共享模式独立 root 导入只读共享 Base、自有 overlay，只有等价可表达标量/表能改；数组拼接和继承项移除不可伪装为 override，建议独立复制。共享源修改时显示影响并要求重读/冲突处理。

Default Launch 使用原生默认发现（不带 `--config-file`），启动前复查并展示将读取的实际文件或内置默认；有损坏/路径变化则阻止或要求明确处理，不能静默把 fallback 当成功。其他 Launch 用官方支持的 `alacritty --config-file <root> [--working-directory <dir>]`；三版本 CLI 均支持。native shell/cwd/env 选择使用实际探测结果和原生配置（高级 shell program/argv、cwd、env；存在 legacy 顶层/不可表达覆盖时按 Doctor 拒绝/处理），不自动安装 shell、不拼接字符串执行，不执行导入文件的自定义命令以作诊断。第一次及执行设置变化后的 Launch 显示实际 binary/root/cwd/shell/argv（敏感值遮罩）与可见危险执行配置，要求明确用户确认；只有用户点击发起；已保存配置启动保留 dirty，保存后启动必须写入/复读成功。外部启动结果发起≠GUI 已验证，可验证才标运行；无 IPC/不支持不假聚焦、不承诺修改现有窗口。
导入导出：新目录包、相对 manifest、新 ID、源/已有文件不动；只复制显式许可的依赖，声明机器本地字体/shell/路径依赖。导入前检查 traversal、绝对路径、链接/reparse、碰撞、schema/图；不注册有不完整依赖的独立包。env 敏感字段默认排除并明确预览；无法无歧义排除则拒绝，用户可以单独明确包含。限定本机无网络，不带运行/自启动授权；移除只停止本策略，任何新导入默认手动。

### 8.6 官方依据
- [v0.17.0 config man](https://alacritty.org/releases/0.17.0/config-alacritty.html)、[v0.17 CLI](https://github.com/alacritty/alacritty/blob/v0.17.0/extra/man/alacritty.1.scd)、[0.16.1 CLI](https://github.com/alacritty/alacritty/blob/v0.16.1/extra/man/alacritty.1.scd)、[0.15.1 CLI](https://github.com/alacritty/alacritty/blob/v0.15.1/extra/man/alacritty.1.scd)。
- 配置加载及限额：[0.17.0](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/mod.rs)、[0.16.1](https://github.com/alacritty/alacritty/blob/v0.16.1/alacritty/src/config/mod.rs)、[0.15.1](https://github.com/alacritty/alacritty/blob/v0.15.1/alacritty/src/config/mod.rs)；[migrate](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/migrate/mod.rs)、[YAML 迁移](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/migrate/yaml.rs)、[监视器](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/monitor.rs)、[IPC](https://github.com/alacritty/alacritty/blob/v0.17.0/extra/man/alacritty-msg.1.scd)。
- OS 检测：[Apple](https://developer.apple.com/documentation/appkit/nsapplication/effectiveappearance)、[Microsoft](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/apply-windows-themes)、[Portal Settings](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html)、[Tauri autostart](https://github.com/tauri-apps/plugins-workspace/tree/v2/plugins/autostart)。属于设计依据，须在实际实现验收时核实原生行为，不能单凭文档宣称可用。


## 9. v1.4 增量交互和状态合同（Approved）

详细行为以 [PRD §11](PRD.md#11-v14-已批准产品增量) 为准，[v1.4 评审原型](prototype/v1.4.html) 为设计态。保留 3 区域桌面布局、现有语义 tokens、应用独立 Light/Dark、默认 English 和简体中文。800×600 的窄窗不出现水平溢出，工具抽屉可折叠、可键盘操作并有焦点回归；工具建议不会替代五步可选引导或 Save 主动作。所有动作有真实来源、明确作用域和可取消状态；未实现功能不在生产露出。

| 入口 / 模块 | 组件与真实状态 | 核心安全交互 |
|---|---|---|
| Preview · Native Lab | 轻量 Try 入口；review drawer 列精确 source/revision、实际 binary/版本/平台、视觉字段与覆盖说明；Saved/Draft/Theme trial/Auto slot/Builtin；A/B 两份冻结快照 | 用户明确确认才开独立 owned window，最多两个；状态 plan/starting/process/helper/window verified/stale/closed/fail 分层；取消无写、旧快照提示显式刷新，失败保留模型并只清理 owned process。绝不执行用户 shell/init/命令或默认外部 opener；非 OS 沙箱。 |
| Font · Font Doctor | 四 face 紧凑诊断表；继承 family / 自动 style、实际匹配/不可用、等宽宽度、cmap/fallback/builtin/native observed 证据分层；本地固定字符及安全单码点输入 | 匹配候选只建议，经显式采用写 draft；不安装字体，不推断实际 fallback 链或用 built-in Powerline 证明字体自身支持。复用 Native Preview 固定 helper。 |
| Themes / Colors · Theme Studio | 收藏、来源过滤、A/B 比较及 Swap，Saved/Draft/Candidate/Auto slot 及 winning source；高级 indexed 16–255 表、extras/hints/line_indicator/footer_bar；Contrast report 明确色对/比值/适用条件 | 收藏仅 app-local preference；比较/建议/导入预览不写 config；采用建议才 dirty，由全局 Save 负责；低对比仅提醒，不阻断保存。导入独立 color-only 条目，明确色域/alpha/loss/碰撞及目标；再显式采用；导出独立确认不覆盖。Auto 非活动槽不写 active 或 Root。 |
| Terminal · Shortcut Studio | version/platform catalog：default/user/effective/suppressed、mode required/excluded、顺序多动作；聚焦捕获显示 logical/physical/OS raw 不确定；冲突解释及恢复默认 | 单独说明默认整行移除可能影响其他模式；取消/恢复仅改明确 owning writable row，无全局按键记录，复杂/外部命令/未知保留只读，不执行。 |
| Terminal · Smart Hints | 可折叠模板列表（URL/路径/SHA/UUID）、regex/hyperlinks/post-processing/persist、safe builtin action、binding/mouse、match-preview 结果及版本提示 | 首次显式规则清楚选择保留精确平台默认 URL 行（只读）或 custom-only，不偷偷引入命令；本地限额与可取消 native-compatible matcher，区分 regex candidate、OSC8/wrap/post-processing、复制真实 payload。普通编辑不执行外部命令和用户终端内容。 |

明确状态词统一为 Model / 已建模; Process started / 进程已启动; Loaded config / 已加载配置（准确只读 IPC）; Window confirmed / 窗口已核实; Observed rendering / 实际显示观察。只展示有证据的最高层级，未知/不可用/失败可解释且保留草稿。不能把 modeled / 进程存活 / handshake / IPC 当逐像素色板或真实字体证明。Compatibility 的测试合同与不同版本限制适用；本节不是新验收 ID。
