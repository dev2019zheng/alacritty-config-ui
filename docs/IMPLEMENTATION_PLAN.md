# 实施计划与任务拆解

状态：PRD v1.3 Approved；D13 冻结规范已提交独立文档 PR #3（远端批准 head dc19b47，已合并）；S13、三后端及三 UI 已进入集成，模块级部分测试已完成，X13/V13 首轮失败后 R2 常规 CI 三平台全绿、真实 Linux 兼容热重载十轮通过；R3 实际 Profile Save/Launch 通过，R4 严格/兼容 Auto 各10轮与 Doctor 预览/取消/过期/显式 Save 通过其前段；R5 真实缺失导入与独立深复制 font21 Save 通过，解除登记后只读 WebDriver stale，进入 R6。09:43 UTC 已批准可选 root mtime 兼容通知（默认严格），38 项新增完整验收仍 Not run。v1.2 重构已合并上游、常规 CI 和 Linux GUI/IPC 成功，完整原生多平台验收保留缺口。PRD 是范围依据，设计与验收不另设矛盾规则。

## 当前 v1.3 阶段与任务

| Task | 依赖 | 交付 | 关联验收 | 状态 |
|---|---|---|---|---|
| D13 | 用户批准 | 范围/UX/验收/版本协议冻结、审批记录与独立 docs PR #3（远端批准 head dc19b47，已合并） | all | Done |
| S13 | D13 | 共用 GraphRevision、路径身份、只读 provenance、单写者/事务与隔离 fixture、native recursion=5 修复、备份/错误 DTO | DC02–08, AUTO03/06–08, PRF02–07/12–13 | Done（共用合同、fixture 和写入保护；全量验收另计） |
| DC-B | S13 | 版本化 schema、源码跨度、静态诊断/覆盖、迁移安全暂存/真实 CLI 与 diff、限额/隐私 | DC01–10/12 | In progress |
| PF-B | S13 | manifest、固定 Default/原生发现及无配置显式创建、注册/深拷贝/共享、原子目录导入导出、结构化原生启动 | PRF01–13 | In progress |
| AT-B | S13 + PF-B identity contract | 颜色槽/active 文件、OS signal adapter、后台权限、pause/resume、冲突及 close cleanup；严格默认一次完整进程重启、可选安全 Root mtime-only 通知 | AUTO01–11 | In progress |
| UI-D | S13 DTO + DC-B | Doctor summary/detail/filters/fix preview/migration | DC01/07/09–11 | In progress |
| UI-P | S13 DTO + PF-B | Profile selector/manage/dirty/launch/portability, 六页共用状态 | PRF01–14 | In progress |
| UI-A | S13 DTO + AT-B | Themes 设置、双槽预览、状态、暂停恢复、关闭确认 | AUTO01–12 | In progress |
| X13 | 上述六项 | 集成、队列/保护/权限回归、三模块交叉测试 | DC08, AUTO07–08/12, PRF06/12–14 | In progress |
| V13 | X13 | 三版本/三平台原生与真实 UI、OS 自动切换、签名/卸载、旧 85 项逐条回归 | 123 | In progress |

### 并行规则
- D13 批准前只允许原型、文档和只读调研。S13 首先定义合同/fixtures，保护公共 store、config_graph、App/toolbar，避免并行重写。
- DC-B、PF-B 可并行；AT-B 在 root ownership/文件协调合同冻结后开展；UI 基于冻结 DTO 与共享 Token 并行开发。模拟仅开发态，所有生产行为需接真实命令。共享文件统一由集成角色合并。
- 每个任务独立 worktree/branch、小 PR、测试证据及关联 ID；复杂原生 bug 优先修复，不以暂存代码、mock/假值掩盖。每个阶段记录 Not run/Pass/Fail 和实际环境。
- 集成验收前避免直接 master 更新；master push 会发布 rolling prerelease。验证完整后由维护者确认是否批准稳定发布。

### 下次第一步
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
