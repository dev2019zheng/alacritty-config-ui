# v1.3 实施拆解与接力 · Draft / Not started

**审批门禁：仅文档和评审原型；未获产品负责人明确批准不得修改生产源码、发布、合并。** 文档 PR 与功能 PR 独立。批准后先把此提案晋升至 docs/PRD.md、DESIGN_SYSTEM.md、ACCEPTANCE.md、IMPLEMENTATION_PLAN.md、COMPATIBILITY.md 和 VERIFICATION.md 的活跃版本，保留 85 个原验收 ID，加 38 个新 ID；更新 HANDOFF.md，删除已被吸收的临时提案副本（Git 历史保留）。所有 PR 更新真实状态、精确 SHA、风险与复现。

| Task | 依赖 | 交付 | 关联验收 | 状态 |
|---|---|---|---|---|
| D13 | 用户批准 | 范围/UX/验收/版本协议冻结、审批记录与 docs PR | all | Not started |
| S13 | D13 | 共用 GraphRevision、路径身份、只读 provenance、单写者/事务与隔离 fixture、native recursion=5 修复、备份/错误 DTO | DC02–08, AUTO03/06–08, PRF02–07/12–13 | Not started |
| DC-B | S13 | 版本化 schema、源码跨度、静态诊断/覆盖、迁移安全暂存/真实 CLI 与 diff、限额/隐私 | DC01–10/12 | Not started |
| PF-B | S13 | manifest、固定 Default/原生发现及无配置显式创建、注册/深拷贝/共享、原子目录导入导出、结构化原生启动 | PRF01–13 | Not started |
| AT-B | S13 + PF-B identity contract | 颜色槽/active 文件、OS signal adapter、后台权限、pause/resume、冲突及 close cleanup | AUTO01–11 | Not started |
| UI-D | S13 DTO + DC-B | Doctor summary/detail/filters/fix preview/migration | DC01/07/09–11 | Not started |
| UI-P | S13 DTO + PF-B | Profile selector/manage/dirty/launch/portability, 六页共用状态 | PRF01–14 | Not started |
| UI-A | S13 DTO + AT-B | Themes 设置、双槽预览、状态、暂停恢复、关闭确认 | AUTO01–12 | Not started |
| X13 | 上述六项 | 集成、队列/保护/权限回归、三模块交叉测试 | DC08, AUTO07–08/12, PRF06/12–14 | Not started |
| V13 | X13 | 三版本/三平台原生与真实 UI、OS 自动切换、签名/卸载、旧 85 项逐条回归 | 123 | Not started |

### 并行规则
- D13 批准前只允许原型、文档和只读调研。S13 首先定义合同/fixtures，保护公共 store、config_graph、App/toolbar，避免并行重写。
- DC-B、PF-B 可并行；AT-B 在 root ownership/文件协调合同冻结后开展；UI 基于冻结 DTO 与共享 Token 并行开发。模拟仅开发态，所有生产行为需接真实命令。共享文件统一由集成角色合并。
- 每个任务独立 worktree/branch、小 PR、测试证据及关联 ID；复杂原生 bug 优先修复，不以暂存代码、mock/假值掩盖。每个阶段记录 Not run/Pass/Fail 和实际环境。
- 集成验收前避免直接 master 更新；master push 会发布 rolling prerelease。验证完整后由维护者确认是否批准稳定发布。

### 下次第一步
确认用户批准的 PRD 与原型变化/排除范围；复查 upstream head 与现有 85 项实际状态、平台架构，随后更新文档并进行 S13 合同及真实 fixture 评审。未批准则停在本提案，不新增生产依赖。
