# v1.3 设计与技术规范 · Draft

继承 [v1.2 设计系统](../../DESIGN_SYSTEM.md) 的桌面工具风格：相同语义 Token、侧栏/工作区/预览三栏、4 px 网格、约 52–56 px 工具栏，纯色、必要分隔线、表格和紧凑设置行。保持 Save 唯一顶栏主按钮；危险操作用局部确认对话框。明暗两套、EN/ZH，路径等宽截断且可查看/复制；正文、焦点对比度满足现行规则。宽窗三栏，窄窗预览收起/抽屉，最小 800×600；Tab/Enter/Esc、焦点返回、屏幕阅读器文字与图标不只靠颜色。

## A. 页面交互
| 面板 | 视觉与行为 | 空/异常 |
|---|---|---|
| Configuration / Doctor | 首屏一行检查状态 + Check；异常列表有严重程度、字段、路径与行；点击展开证据、有效来源及建议；修复 diff 在单层对话框，批准加入全局草稿 | 无配置/坏 TOML 可检查选中文件；取消、过期、部分扫描明确；仅在可确定修复路径时给动作 |
| Themes / Auto | 配色模式单行，系统跟随展开 Light/Dark 两槽，实际状态与预览区；操作栏 Pause/Resume/Disable、设置后台选项折叠默认关闭 | 无系统信号/冲突/只读时显示原因与手动或 Doctor；不把自动色当普通主题 |
| Topbar / Profiles | 当前名、状态和下拉搜索；Default 固定置顶、显示锁定及实际发现来源（或内置默认值），无移除、改名、换绑动作；Manage 在 Configuration；Launch 为次要独立按钮，执行前确认实际配置与命令；列表＋详情（非后台仪表盘） | 未登记的当前配置仍工作；加载/失败/无 shell/未安装均有入口；移除非物理删除 |

## B. 共用数据与事务边界
建议 DTO 需在批准后冻结，前后端同一份合同：
- `ProfileId UUID`, `RootIdentity(canonical path, filesystem identity when available)`; 清单 schemaVersion、name、description、rootPath、kind(current/external/independent/shared)、launchSettings、lastOpenedAt、autoPolicyRef。保存在应用 data 路径，原 TOML 无 UI 元数据。禁止用字符串路径直接假设同一文件；处理 macOS /var↔/private/var、Windows 大小写及 reparse point、硬链接（不能可靠判定即拒绝管理）。
- `GraphRevision(rootId, epoch, draftRevision, snapshot hashes)`；每次读、写、诊断、事件带目标。切换后丢弃旧异步结果；每根/规范化真实文件身份存在单一写协调者。重叠的 Profile 文件不能并行写；队列、取消、启动前检查 Save 状态。
- 所有文件操作先确定归属、权限、语义及路径安全；计划列可读的精确 before/after、完整目标和快照 hash；显式确认、原子暂存、复验、同文件系统 rename、失败清理/恢复；写入后重新读取成功才标 Saved。原有备份恢复保持按 root 隔离。禁止绕符号链接到只读/Nix/store、系统/preset、绝对/相对路径越界、已有输出覆盖、TOCTOU 静默覆盖。
- 处理外部修改：暂停待处理自动事件与旧修复计划，提供重新读取/取消/由用户确认的安全副本；保留草稿与最后有效文件。并发程序锁按管理目标，不可靠的锁保护直接拒绝危险写操作。
- 本地无网络遥测。日志不落用户原始 TOML、env、参数、私密路径、任意 stdout/stderr；仅受控错误码/脱敏摘要。测试只用临时目录。外部 CLI/Launch 结构化 argv、可信已选执行文件、超时/限额；不得执行配置中的 shell、bindings/hints/bell 作为验证步骤。

## C. Doctor 合同
`Diagnostic { code, severity, scope, file, span?, fieldPath?, relatedSources[], sourceKind(disk|draft|runtime), reportStatus, explanationKey, suggestionKey, fixability }`。原始 AST 行列、Unicode、多行/inline/AOT/dotted/重复键；未知行列明确显示未定位，不猜数。静态规则以固定官方版本/源文件、平台、置信度维护；未知字段与合法 UI 未支持字段只提示并保留，env 任意合法键及复杂绑定/hints 不误报。严重级：Error（损坏/明确不支持）、Warning（风险/待确认）、Info（合法覆盖/未编辑）。

树图按真实递归路径及每次引用建图；官方 0.15.1/0.16.1/0.17.0 源码 `IMPORT_RECURSION_LIMIT=5`（root 深度 0，深度 5 加载但不跟随其 import），现有 app 32 是已查明差异；不能把过深分支合并值宣称生效，需修正原生语义与保护诊断。缺失原生跳过、坏分支部分生效；有效值来源父/同级后优先、表递归、数组拼接，兼容旧顶层 import/live_config_reload 的实际优先级。合法覆盖仅 Info。IPC 0.16+ Unix 只读，0.17 未返回键鼠则未知，Windows 无 Unix IPC。TOML 1.1 仅 0.17 目标；用真实旧版验证 1.0/1.1 差异。

扫描时可取消，建议上限 2 MiB/单文件、16 MiB/总读取、512 引用记录；超限部分报告与明确状态。退出/切换/外部 hash 变更令报告失效。规则不覆盖全上游 schema 的地方标明范围。版本/平台测试包含 WheelUp/Down、Wayland resize_increments 0.17、macOS OptionAsAlt/SimpleFullscreen、blur 的实际平台，未知 compositor 不判定生效。

修复仅规则白名单：例如旧 live_config_reload 移至 general 下且同文件无歧义，并经图优先级验证；冲突则只给建议。差异接受后只标 dirty，统一 Save；取消零写入，保护外部源。迁移使用选定真实 CLI `migrate --dry-run -c <isolated_snapshot>`，按版本实际 help/行为校验；它是迁移工具，不是完整 schema lint。上游仅识别 .yml 转换分支，.yaml 在暂存时映射 .yml；先只读 manifest 展开源路径、独立复制、处理混合 TOML 和 YAML、逐文件转换再重接安全相对导入；不能依赖 --skip-imports 在 TOML 生效。原件 hash 不变，输出必须结构化解析/源语义核对；YAML 注释/anchor/null 等损失显式提示；失败/不确定拒绝生成新 root。另存新目录确认、重新读成功才完成；不自动切换当前。

## D. 自动主题合同
`AutoPolicy {rootIdentity, lightSnapshot, darkSnapshot, activePath, enabled, pausedReason?, lastSystemMode?, lastAppliedHash?, allowTray, allowLoginStart}`；稳定路径位于明确可写管理目录，绑定唯一 root。首次显式授权事务仅新增完整 color-only 快照/active 及精确 import，原主题非色内容不迁走。每次完整替换 active，不增量叠加。有效颜色覆盖检查包括 root 自身、其他层、legacy imports、名字重复/跨根共享；若原生结果不可安全表达，拒绝启用并定位 Doctor。原预设永远只读。

系统检测：macOS AppKit effectiveAppearance；Windows 系统应用颜色偏好；Linux XDG Desktop Portal Settings color-scheme 及 change 信号（X11/Wayland 实测后各自确认），不可用/无偏好不猜测。应用 UI 的 data-theme 不可作为信号。状态 Off / Ready / Active / Paused / Error，分别显示系统偏好、期望 slot、磁盘实际、终端确认（仅证据存在）。10 轮切换、去重/防抖、只替换 active；live reload off 解释重启/新窗口，不强设开关；Alacritty IPC 保持只读。现有槽的普通颜色编辑指定 Light/Dark；未活动槽不写 active；Pause 停写，Resume 复验并赶上系统，Disable 需明确恢复原配色或保留当前并解除管理（冲突不覆盖）。
后台默认关：开启托盘后关闭窗口可保持监听，仅支持平台/可见托盘；登录启动是独立授权且可撤回，使用 Tauri 官方适当能力；真正 Quit、禁用、移除 Profile 和卸载清理应用管理的监听/自启动（不删用户 TOML）。无法支持时禁用理由；不承诺关闭后自动切换。多个启用 Profile 仅各自独占路径可并行；选择另一个不是自动授权或停其他策略。

## E. Profiles 合同
本地 manifest 原子保存；稳定 UUID 标签与路径分离。保留内置 reserved ID（如 system-default），始终重建逻辑 Default，清单中不能伪造、移除、改名或改写其绑定规则。按目标版本官方优先级与实际环境变量发现默认 TOML/YAML：UNIX XDG/HOME 与 0.16+ /etc fallback，Windows APPDATA；区分实际文件、无配置（原生内置值）、损坏/不可读（明确诊断）。不创建默认文件；显示 Open / 显式创建配置，写入仅经过用户确认、目标可写且能被原生发现；缺文件时不启用自动主题写入，不能冒充实际持久化。Default 可复制为独立 Profile（无文件时从已验证内置基线创建示例/新文件）；原文件与预设不变。初次发现/打开 external 不自动登记；新建、复制及登记均显式动作。名称唯一、路径身份验证，失败不改变当前；manifest 损坏保留原备份、提示恢复；原 Open 仍可用。Rename 不 mv，Remove 不 rm，不杀进程。重定位需要验证 root 及关联策略，失效策略默认暂停；Default 只允许重新探测，不允许任意重定位。检测实际默认路径变化时使旧报告/auto 策略失效；若有未保存草稿保留旧目标并提示冲突，用户确认后重新加载，不能把草稿自动写入新目标。最后编辑对象失效/移除时回到保留的 Default 状态。

独立复制完整已保存图，重用应用已有 copy_to_user 逻辑但独立完成实际 staged write/register；深拷贝映射每个源一次、保留重复引用顺序和相对路径、未知字段与注释、原件与 preset hash。不允许残留未声明的外部 import、循环/不完整复制。共享模式独立 root 导入只读共享 Base、自有 overlay，只有等价可表达标量/表能改；数组拼接和继承项移除不可伪装为 override，建议独立复制。共享源修改时显示影响并要求重读/冲突处理。

Default Launch 使用原生默认发现（不带 `--config-file`），启动前复查并展示将读取的实际文件或内置默认；有损坏/路径变化则阻止或要求明确处理，不能静默把 fallback 当成功。其他 Launch 用官方支持的 `alacritty --config-file <root> [--working-directory <dir>]`；三版本 CLI 均支持。native shell/cwd/env 选择使用实际探测结果和原生配置（高级 shell program/argv、cwd、env；存在 legacy 顶层/不可表达覆盖时按 Doctor 拒绝/处理），不自动安装 shell、不拼接字符串执行，不执行导入文件的自定义命令以作诊断。第一次及执行设置变化后的 Launch 显示实际 binary/root/cwd/shell/argv（敏感值遮罩）与可见危险执行配置，要求明确用户确认；只有用户点击发起；已保存配置启动保留 dirty，保存后启动必须写入/复读成功。外部启动结果发起≠GUI 已验证，可验证才标运行；无 IPC/不支持不假聚焦、不承诺修改现有窗口。
导入导出：新目录包、相对 manifest、新 ID、源/已有文件不动；只复制显式许可的依赖，声明机器本地字体/shell/路径依赖。导入前检查 traversal、绝对路径、链接/reparse、碰撞、schema/图；不注册有不完整依赖的独立包。env 敏感字段默认排除并明确预览；无法无歧义排除则拒绝，用户可以单独明确包含。限定本机无网络，不带运行/自启动授权；移除只停止本策略，任何新导入默认手动。

## F. 官方依据
- [v0.17.0 config man](https://alacritty.org/releases/0.17.0/config-alacritty.html)、[v0.17 CLI](https://github.com/alacritty/alacritty/blob/v0.17.0/extra/man/alacritty.1.scd)、[0.16.1 CLI](https://github.com/alacritty/alacritty/blob/v0.16.1/extra/man/alacritty.1.scd)、[0.15.1 CLI](https://github.com/alacritty/alacritty/blob/v0.15.1/extra/man/alacritty.1.scd)。
- 配置加载及限额：[0.17.0](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/mod.rs)、[0.16.1](https://github.com/alacritty/alacritty/blob/v0.16.1/alacritty/src/config/mod.rs)、[0.15.1](https://github.com/alacritty/alacritty/blob/v0.15.1/alacritty/src/config/mod.rs)；[migrate](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/migrate/mod.rs)、[YAML 迁移](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/migrate/yaml.rs)、[监视器](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/monitor.rs)、[IPC](https://github.com/alacritty/alacritty/blob/v0.17.0/extra/man/alacritty-msg.1.scd)。
- OS 检测：[Apple](https://developer.apple.com/documentation/appkit/nsapplication/effectiveappearance)、[Microsoft](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/apply-windows-themes)、[Portal Settings](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html)、[Tauri autostart](https://github.com/tauri-apps/plugins-workspace/tree/v2/plugins/autostart)。属于设计依据，须在实际实现验收时核实原生行为，不能单凭文档宣称可用。
