# 界面与设计系统

版本：与 PRD v1.2 对齐 · 视觉方向与最终交互原型已获批准。不代表已经实现。
本设计系统描述统一的应用外壳；Alacritty 终端的用户配色不归外壳 Token 管理。

## 1. 视觉方向：克制的桌面设置工具

以内容为中心，以正常比例的设置行代替仪表盘。界面有原生桌面应用的紧凑、秩序和安静感；不是重装饰的 landing page，不模仿某个品牌的标识或素材。两套主题采用相同的组件尺寸、布局与信息层级。

- **结构**：侧栏、连续工作区、预览区三块。区域靠背景层次和一条分隔线区分，禁止每块内容再套数层线框。
- **文字**：系统无衬线（macOS SF 思路、Windows Segoe UI、Linux system-ui）；路径、数字、代码用系统等宽。无大号衬线标题、强制全大写、超宽字距、空泛 eyebrow。
- **颜色**：以中性色为主，仅蓝色作为选择/主动作强调，错误/成功/警告用语义色。预览保留用户任意终端颜色，不用应用色替换。
- **细节**：平面、低对比区域分隔、轻盈的弹层阴影。内容卡片仅在主题缩略图等确实具有独立视觉单元时出现。禁用光晕、玻璃、胶囊标签堆叠、大面积渐变、连续阴影、无意义图标和 filler。
- **文案**：简短名词或确定动作，描述仅说明必要约束。界面语言统一：English/简体中文 两套完整词条（默认 English）；可在应用偏好中切换并持久化，不写终端 TOML。不出现「链路」「拉起工作台」「当前链路有异常」等内部术语。不要用“预览始终同步”等营销句填充终端画面。

## 2. 明暗主题 Token（提案，实施中统一集中定义）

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
