# 项目文档索引与规范

本目录是开发文档的唯一活跃入口。当前已批准基线为 v1.2；[v1.3 提案](proposals/v1.3/PRD.md) 是独立 Draft（待批准），不覆盖已批准基线。获批后将提案晋升到对应活跃文档并删除临时提案副本。旧版本通过 Git 历史查看；不要另存 README-old、PRD-final-final 或与当前文档冲突的设计稿。设计文件或验收截图可按任务 ID 放入 docs/assets/ 或在 PR 中引用，保留可溯源 commit 与平台说明。

| 文档 | 内容 | 状态更新时机 |
|---|---|---|
| [v1.3 Draft（PRD / 规范 / 验收 / 拆解 / 原型）](proposals/v1.3/PRD.md) | Doctor、自动明暗、Profiles；待产品负责人确认 | 评审批复后晋升活跃文档 |
| [COMPATIBILITY.md](COMPATIBILITY.md) | 上游版本兼容性审查与批准范围 | 上游正式版更新、扩展范围获批 |
| [PRD.md](PRD.md) | 目标、范围、每页功能和流程、批准决策 | 需求或产品决策变更；由维护者批准 |
| [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md) | 明暗两套应用主题、布局、组件、文案规范 | 视觉/交互方案变化时 |
| [ACCEPTANCE.md](ACCEPTANCE.md) | 全功能验收 ID、失败分支、正式发布门槛 | 新功能、行为变化、测试矩阵变化时 |
| [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) | 阶段、任务 ID、依赖、并行/集成策略 | 任务拆解或责任/依赖变更时 |
| [交互原型](prototype/README.md) | 六页明暗模式可点击 v1.2 设计稿（新增可选引导），非正式实现 | 视觉和交互评审变更时 |
| [VERIFICATION.md](VERIFICATION.md) | 85 项完整验收状态与本轮实际证据 | 每轮集成、测试或异常复测 |
| [HANDOFF.md](HANDOFF.md) | 实际进度、验证证据、限制、下一步 | 每阶段/PR、暂停或更换执行者时 |

## 文档规则

- 根 README.md 描述**当前实际代码**、真实开发命令、安装/发布/支持边界，并链接文档索引。PRD/设计系统中的目标方案不冒充已发布功能。
- 需求、设计、验收、计划、交接分工，不重复维护相互冲突的内容。每文档使用简洁 Markdown、相对链接、明确版本/状态；只记录真实验收结果。
- 任何行为、界面、配置模型、IPC 或包格式修改，与受影响的文档及测试在同一 PR 更新。不留过时流程，覆盖已失效的活跃文档，保留 Git 历史供追溯。
- 功能 ID 不随标题改动，拆分或删除范围先更新 PRD 与对应验收记录并由产品负责人确认。
- 文档中保持项目源代码和运行路径准确；不公开账户、密码、签名秘钥、个人配置内容。
- 新开发者或代理从根 AGENTS.md 和 HANDOFF 开始，再阅读 PRD、任务与验收矩阵。先确认审批状态、检查当前分支/工作树，再执行下一步骤。
- 所有状态只能是 Draft/Approved、Not started/In progress/Blocked/Done、Not run/Pass/Fail；不要把未测试或仅 mock 通过的功能标成已完成。
