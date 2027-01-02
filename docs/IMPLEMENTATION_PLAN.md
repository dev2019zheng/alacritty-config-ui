# 实施计划与任务拆解

状态：已批准 v1.4（2027-01-02 12:10 UTC）；上游 v1.3 已合并 `ad01ee0a50ebb9826989ad434a897306fa3d14e0`，rolling prerelease 已成功。精确 R6 head `b9d9d1cebb8f61d11f40de0fbb3b9cfeddf7853c` 常规 CI 4 jobs 及真实 Linux X11 0.17 主14/独立 strict7 范围通过；master CI 4 jobs 已成功。证据见 [R6](evidence/v1.3-r6.md)，全部 38 项 v1.3 新增完整状态仍 Not run。v1.4 68 项全部 Not run，191 项总计。设计批准不等于实现或发布批准。

## 当前 v1.4 阶段与任务

| Task | 前置/所有权 | 交付与关联验收 | 状态 |
|---|---|---|---|
| D14-Review | 产品负责人 | 交互评审四组及 191 ID 范围，2027-01-02 确认 | Done |
| D14-Freeze | D14-Review；docs-only | PRD/设计/验收/兼容/交接/R6/原型、独立文档 PR；无生产代码 | Done（独立 docs PR #5 已提交；不代表功能合并） |
| F14-Core / S14-P0 | D14-Freeze；集成角色统一 config_graph/store/commands/types/locale | 复用 GraphRevision/writer gate 与来源冻结、版本能力、视觉 allowlist、错误/资源 ownership；独立隔离 fixture；NPL02–04/07/10、FD09、全模块共同安全 | In progress（已实现并集成；本地核心部分证据，完整验收未运行） |
| NPL-B | F14-Core；owned native backend | 固定 bundled helper+安全 CLI、真实 config load 判定/绝对路径/进程与清理；NPL01–14 | In progress（已实现并集成；真实窗口、进程清理与平台证据待验） |
| FD-B | F14-Core；独立 font backend，与 NPL-B 可并行 | 四 face/候选/cmap/advance、版本与缓存/取消、Powerline paired test；FD01–12 | In progress（已实现并集成；真实各平台字体与栅格化证据待验） |
| NPL-UI / FD-UI | 冻结 DTO，协调 App/Font/preview 和共享 store | 真实安全 review/状态/诊断入口，双语明暗窄窗；26 ID | In progress（已集成；最终 head 与真实 GUI 验证待验） |
| X14-P0 / V14-P0 | 上述模块；真实 native | Save/Guide/Profile/Auto 回归，实际 owned preview/helper 及字体观察、失败和跨平台；P0 26 ID | In progress（前端/核心局部验证通过；真实 P0 smoke 与完整验收未运行） |
| TS-B / TS-UI | 共用合同冻结；可独立准备后端，生产交付在 P0 后 | Palette DTO/library/import/export/contrast、source/slot、真实 indexed/X11 样例；TS01–20 | Not started |
| SS-B / SS-UI | 共享 DTO/owned native process，P1 与 TS 独立 ownership | pinned default catalogs、模式和有序动作、focused capture、真实默认恢复/保存；SS01–12 | Not started |
| SH-B / SH-UI | Shortcut 捕获/表格安全合同；parser 可独立验证 | Rust-native-compatible 有界候选 matcher、模板与显式 safe builtin，Copy/Select/OSC8；SH01–10 | Not started |
| Q13 / V13 | 独立验证，无破坏性交叉变更 | AUTO10 真卸载留存、原 123 跨平台/旧版/辅助技术/真实失败；各平台分别留证 | In progress |
| Q14 / I14-Review | 各阶段真实测试、共享集成 | 每阶段独立功能 PR；新 68 与旧 123 全回归，三平台包、真实 native/Wayland 与失败矩阵；维护者决定 Review/合并/发布 | In progress（P0 实施；待真实测试与维护者 Review/合并决定） |

并行以独立 worktree/模块所有权为界；集中合并 App、commands、config store、types、tokens、locale、shared graph 与集成测试改动。先提交 docs-only PR，再按 P0 → P1 → P2 实现。详细源级回归 fixture 已纳入 [兼容性 §7](COMPATIBILITY.md#7-v14-已批准的版本化行为与具体回归-fixture)，均为既有 ID 下的待测案例，不能计为原生 Pass。不要扩大范围/重试写操作或降低真实断言；分支从当前 upstream 起，fork topic refs，不直接写 master。现行 master push 自动重建 rolling prerelease，包括 docs-only merge；不把新 tag 误作 v1.4 实现。每阶段更新准确 commit、结果/未验项与 [HANDOFF](HANDOFF.md) 后再申请 Review。

### P0 当前关卡

独立 docs-only PR #5 已提交；P0 工作从其精确 docs 版本起独立集成。详见 [阶段性本地验证记录](VERIFICATION.md#v14-p0-本地集成记录2027-01-02-utc)。保留 26 项完整 Not run；后续以最终 head 全量回归、三平台构建及真实 X11 独立 P0 smoke 的准确结果更新证据，再由维护者确认 Review/合并，未完成项保持原状。P1/P2 生产交付仍未启动；不存在以局部测试绿灯代替实际 P0 完整验收的规则。

## v1.3 历史任务与待验续项

### v1.3 历史阶段与任务

| Task | 依赖 | 交付 | 关联验收 | 状态 |
|---|---|---|---|---|
| D13 | 用户批准 | 范围/UX/验收/版本协议冻结、审批记录与独立 docs PR #3（远端批准 head dc19b47，已合并） | all | Done |
| S13 | D13 | 共用 GraphRevision、路径身份、只读 provenance、单写者/事务与隔离 fixture、native recursion=5 修复、备份/错误 DTO | DC02–08, AUTO03/06–08, PRF02–07/12–13 | Done（共用合同、fixture 和写入保护；全量验收另计） |
| DC-B | S13 | 版本化 schema、源码跨度、静态诊断/覆盖、迁移安全暂存/真实 CLI 与 diff、限额/隐私 | DC01–10/12 | Done（合并实现；全量验收另计） |
| PF-B | S13 | manifest、固定 Default/原生发现及无配置显式创建、注册/深拷贝/共享、原子目录导入导出、结构化原生启动 | PRF01–13 | Done（合并实现；全量验收另计） |
| AT-B | S13 + PF-B identity contract | 颜色槽/active 文件、OS signal adapter、后台权限、pause/resume、冲突及 close cleanup；严格默认一次完整进程重启、可选安全 Root mtime-only 通知 | AUTO01–11 | Done（合并实现；全量验收另计） |
| UI-D | S13 DTO + DC-B | Doctor summary/detail/filters/fix preview/migration | DC01/07/09–11 | Done（合并实现；全量验收另计） |
| UI-P | S13 DTO + PF-B | Profile selector/manage/dirty/launch/portability, 六页共用状态 | PRF01–14 | Done（合并实现；全量验收另计） |
| UI-A | S13 DTO + AT-B | Themes 设置、双槽预览、状态、暂停恢复、关闭确认 | AUTO01–12 | Done（合并实现；全量验收另计） |
| X13 | 上述六项 | 集成、队列/保护/权限回归、三模块交叉测试 | DC08, AUTO07–08/12, PRF06/12–14 | Done（合并实现；全量验收另计） |
| V13 | X13 | 三版本/三平台原生与真实 UI、OS 自动切换、签名/卸载、旧 85 项逐条回归 | 123 | In progress（R6 专项成功，完整验收未完成） |

### 并行规则
- D13 批准前只允许原型、文档和只读调研。S13 首先定义合同/fixtures，保护公共 store、config_graph、App/toolbar，避免并行重写。
- DC-B、PF-B 可并行；AT-B 在 root ownership/文件协调合同冻结后开展；UI 基于冻结 DTO 与共享 Token 并行开发。模拟仅开发态，所有生产行为需接真实命令。共享文件统一由集成角色合并。
- 每个任务独立 worktree/branch、小 PR、测试证据及关联 ID；复杂原生 bug 优先修复，不以暂存代码、mock/假值掩盖。每个阶段记录 Not run/Pass/Fail 和实际环境。
- 集成验收前避免直接 master 更新；master push 会发布 rolling prerelease。验证完整后由维护者确认是否批准稳定发布。

### R1–R6 前历史下一步（已完成 R6 专项；不可作为当前待办）
本地 f18492a 轮次的 Tauri 编译/链接、严格 Clippy、73 项原生单测、49 项 core 与 8 组前端回归已通过；远端 head 90f69e4 首轮实际 macOS Doctor 路径别名失败和 Linux 首次实际已有窗口重载超时。R2 head 9defc97 常规 CI 三平台全绿、兼容模式实际同 PID/准确窗口 10 次真实切换通过（Root bytes/身份/权限不变；仅 mtime），随后实际 Profiles 第二次数值输入未使 Save 激活，整体 smoke 失败。R3 已实际重复相同真实输入且 Profiles 独立 Save/Default 与 Work Launch 通过；随后 Doctor 首次预览点击因折叠 details 元素不可交互失败。R4 已实际复验 disclosure 与严格模式独立重启后十轮、Doctor 实际修复前段；主 smoke 在缺失导入诊断超时。R5 已修 harness closed details 行误判，实际缺失 import 诊断/准确路径/零写与恢复、独立副本复制/保存验证通过；实际解除登记完成 UI 已见，但随后只读 WebDriver /elements stale（line652），副本文件不动断言尚未执行，主 smoke 仍失败；独立严格默认真实十轮再次通过。R6 修只读 DOM 观察原子性，不重试任何写操作；并行审查发现 Default 创建应先校验损坏 manifest、无效时禁止创建配置文件及父目录，补齐 UI 禁用入口与真实回归后，完成副本文件哈希、真实共享 overlay/portable/Default 生命周期，重跑全长主 smoke、独立 strict 与常规 CI，不允许放松断言。其他目标平台仍待执行。具体证据见 VERIFICATION。对 3 平台实际 GUI、Wayland、后台登录及卸载等缺口继续 V13。任何未执行条件仍 Not run，不发布或合并冒充完整验收。


## v1.2 历史阶段与任务（保留追溯）

| ID | 阶段与依赖 | 交付及验收关卡 |
|---|---|---|
| D0 | PRD（Done） | 六页布局、0.17.0 扩展范围获产品负责人确认，后续明确要求轻量可选新手引导和第三方引导库（2026-12-30）；该轮范围为 PRD v1.2 与 85 项验收矩阵。 |
| D1 | 设计方案（Done；依赖 D0） | 6 页×明暗 = 12 张整页设计图/交互原型 + 核心弹层/无配置/保存失败/窄窗/独立预览/高级分组/键鼠绑定/版本与 IPC 状态/内联新手邀请及五步导览，按 [设计系统](DESIGN_SYSTEM.md) §6–7；原型只供设计评审。定稿 Token、布局、组件、交互状态；维护者先验收设计。 |
| F0 | 前端基础（依赖 D1） | 全局 Shell、side nav、toolbar、token、theme persistence、可访问组件库，清除旧 CSS 冲突。G09/G10/E02/E03/P03 基础验证；统一 AdvancedSection、BindingTable、CompatibilityHint 和 RuntimeCompare 共享组件；定义应用本地偏好与真实 DOM 锚点契约，接入固定 version driver.js@1.14.0/npm lockfile、Token 覆盖与许可证，按 O01–O06 测试。正式功能未实现前不提前标记通过。 |
| B0 | 后端契约与数据安全（依赖 D1） | 整理类型、Tauri 原生接口、读/写事务、import 支持、冲突/备份恢复、缺失图层、预设复制和字体 face 查询。先用 fixture 测试；定义公共 DTO 与迁移，包括新版字段、绑定的原始表示、兼容能力 DTO、真实 binary/version 探测与只读 IPC 查询；TOML 1.1 无损 patch、旧版输出保护、系统路径 fallback。G01–G08、K01–K07、T05、F01/F03、V01/V04/V05。 |
| F1 | Themes + Colors（依赖 F0/B0 接口稳定） | 真实主题目录、搜索筛选、缩略图、当前状态、颜色全部可编辑、预设复制，草稿流程。T01–T06、C01–C11；Dim/透明背景范围、Vi 光标及搜索色纳入同一预览模型；配合 F0 实现首次可用配置邀请、真实主题/预览/Save 三个导览锚点及无副作用流程（O01–O04）。 |
| F2 | Window + Font + Terminal（依赖 F0/B0 接口稳定） | 全字段 read/write、平台适用性、真实 font style、自定义 Vi、数字边界。支持高级窗口启动/置顶/缩放、字体四偏移、光标闪烁、鼠标及键盘/鼠标绑定表，含 0.17 滚轮和实际 Vi 动作。W01–W08、F01–F07、R01–R12、V02/V03/V06/V07、K08。 |
| F3 | Configuration + Preview（依赖 F0/B0 接口稳定） | 完整配置页、实际文件与 import 交互、保存冲突恢复、同源预览、真实 Tauri 独立窗口。显示版本与路径，真实 IPC 只读对比/缺失状态（不得发送写入 IPC 命令）；系统路径不可写的用户副本；共享高级控件与差异；窄窗 Preview 对应导览锚点、配置变动时生命周期与安全退出（O04/O05）。G01–G08、K01–K08、V04/V05、P01–P03。 |
| I1 | 集成（依赖 F1/F2/F3/B0） | 消除分支重复实现；统一数据、Token、组件与错误处理；全功能 ID 运行，所有原生命令与 UI 验证。 |
| Q1 | 发布前 QA（依赖 I1） | 执行完整验收矩阵、真实 Alacritty run、三系统与打包检查，输出截图/视频、配置 diff、测试报告。0.17.0 主验收，0.16.1/0.15.1 回归，macOS/Windows/Linux X11/Wayland 适用能力矩阵。P04、E01–E06、V01–V07、O01–O06 及全功能 ID，所有缺陷修复验证。 |
| R0 | 文档、交接、PR（贯穿各阶段；提交依赖 Q1） | README 和 docs 与最终行为一致；记录验证环境、修改、未验证/限制、下一步，单独分支建 PR；用户批准后由维护者合并发布。 |

## 并行实施约定

历史 v1.2：D1 评审通过后可分配独立代理负责并行的 F1、F2、F3，后端 B0 由另一工作流负责；F0 统一完成后再分工。每个代理用独立分支/工作树，限定文件范围，提交原生代码和测试；共享 DTO、Token、状态 store、路由由集成负责人统筹。不得在多个分支各写一套样式系统和保存逻辑；遇公共契约变动先更新接口说明并通知依赖任务。

每次交接包含：任务 ID、分支/commit、修改文件、影响功能、测试命令与实际结果、不能验证的内容、风险和下一步。不要只提交“页面已完成”的截图。集成负责人逐项复核 AC 矩阵，使用真实应用而非 mock，解决风格或数据冲突。临时改动不进入 master。任何代码/数据库/文件真实写入的副作用须遵照 PRD；按授权推送指定分支，不擅自合并或发布。

## 流程与质量

1. 先确认基线 commit、查看 AGENTS.md、README.md 和 docs/HANDOFF.md，保证工作树干净。
2. 开发前编写该功能小型测试计划；改动后执行相关测试。前端及后端改动完整执行 README 的 CI 命令。
3. 每次 PR 说明关联任务 ID 和验收 ID，附运行证据、数据一致性/无损保存验证、截图（两种主题）。
4. 已知限制、未跑的平台要写明确 Blocked/Not run，而不是 Pass；不在缺失依赖时使用假的 Tauri 成功结果。
5. 同一个 PR 更新所有受影响的活跃文档和 HANDOFF。设计改变需先更新 PRD 与验收标准并获同意，不让旧版与新版同时被描述为当前实现。

v1.2 已合并上游，历史首轮及 CI 修复证据见 [HANDOFF](HANDOFF.md) 和 [VERIFICATION](VERIFICATION.md)。v1.3 独立文档 PR #3 先行，功能 PR 在已冻结文档之后推进；维护者负责合并与发布。开发阶段不使用预估完成时间承诺，按上述实测关卡推进。

R2 本地源码 `38a7432` 已完成 77 项原生单测、49 项核心、8 组前端与严格检查；下一步执行 PR #4 当前 head 真实 Linux 既有终端 opt-in 10 轮及常规三平台 CI；严格默认模式重启后实机十轮及其余平台仍待验。

R3 本地集成源码 `3adb1a1` 修复 Numeric 异步输入焦点/旧 prop 覆盖，另补 Profile 可见名称；9 组前端（新增真实组件+Store 跨 gate 回归）、77 项 native、49 项 core 及严格检查实际通过。R3 远端 mac verify 与三平台 package 全部通过；真实 Linux Profile 核心路径实际通过但 Doctor 预览点击失败。R4 常规 CI 已全绿，独立 strict 专项已通过，主 smoke 在 Doctor 缺失导入诊断超时。R5 重跑最新 head 真实主/严格 smoke 并验证 Doctor 后续诊断和 Profile 生命周期。
