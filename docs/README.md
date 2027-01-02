# 项目文档索引与规范

本目录是开发文档的唯一活跃入口。已批准 v1.4（2027-01-02 12:10 UTC）；上游 v1.3 已合并 `ad01ee0a50ebb9826989ad434a897306fa3d14e0`，rolling prerelease 已成功。精确 R6 head `b9d9d1cebb8f61d11f40de0fbb3b9cfeddf7853c` 常规 CI 4 jobs 及真实 Linux X11 0.17 主14/独立 strict7 范围通过；master CI 4 jobs 已成功。证据见 [R6](evidence/v1.3-r6.md)，全部 38 项 v1.3 新增完整状态仍 Not run。v1.4 68 项全部 Not run，191 项总计。设计批准不等于实现或发布批准。 旧版本通过 Git 历史查看，不另外保存冲突规范。设计产物和证据使用相对链接、可溯源 commit 与平台说明。

| 文档 | 内容 | 状态更新时机 |
|---|---|---|
| [COMPATIBILITY.md](COMPATIBILITY.md) | 上游版本兼容性审查与批准范围 | 上游正式版更新、扩展范围获批 |
| [PRD.md](PRD.md) | 目标、范围、每页功能和流程、批准决策 | 需求或产品决策变更；由维护者批准 |
| [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md) | 明暗两套应用主题、布局、组件、文案规范 | 视觉/交互方案变化时 |
| [ACCEPTANCE.md](ACCEPTANCE.md) | 全功能验收 ID、失败分支、正式发布门槛 | 新功能、行为变化、测试矩阵变化时 |
| [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) | 阶段、任务 ID、依赖、并行/集成策略 | 任务拆解或责任/依赖变更时 |
| [交互原型](prototype/README.md) | 六页明暗及可选引导基线、v1.3 与 v1.4 增量评审原型，非正式实现 | 视觉和交互评审变更时 |
| [VERIFICATION.md](VERIFICATION.md) | 191 项完整验收状态与本轮实际证据 | 每轮集成、测试或异常复测 |
| [R6 精确证据](evidence/v1.3-r6.md) | 真实测试范围与净化 JSON、完整验收边界 | 实际证据补充，不篡改旧记录 |
| [HANDOFF.md](HANDOFF.md) | 实际进度、验证证据、限制、下一步 | 每阶段/PR、暂停或更换执行者时 |

## 文档规则

- 根 README.md 描述**当前实际代码**、真实开发命令、安装/发布/支持边界，并链接文档索引。PRD/设计系统中的目标方案不冒充已发布功能。
- 需求、设计、验收、计划、交接分工，不重复维护相互冲突的内容。每文档使用简洁 Markdown、相对链接、明确版本/状态；只记录真实验收结果。
- 任何行为、界面、配置模型、IPC 或包格式修改，与受影响的文档及测试在同一 PR 更新。不留过时流程，覆盖已失效的活跃文档，保留 Git 历史供追溯。
- 功能 ID 不随标题改动，拆分或删除范围先更新 PRD 与对应验收记录并由产品负责人确认。
- 文档中保持项目源代码和运行路径准确；不公开账户、密码、签名秘钥、个人配置内容。
- 新开发者或代理从根 AGENTS.md 和 HANDOFF 开始，再阅读 PRD、任务与验收矩阵。先确认审批状态、检查当前分支/工作树，再执行下一步骤。
- 所有状态只能是 Draft/Approved、Not started/In progress/Blocked/Done、Not run/Pass/Fail/Blocked；不要把未测试或仅 mock 通过的功能标成已完成。
