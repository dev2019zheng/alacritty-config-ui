# 开发交接与当前状态

最后更新：2026-12-30 · 基线 v0.2.2（b76cd40）
当前状态：**PRD v1.2：Approved；六页方向、0.17.0 扩展范围及可选的简短新手引导与第三方库需求已由产品负责人确认，最终修订交互原型获产品负责人确认并授权正式开工；开始 F0/B0，原生验收仍 Not run。**

## 快速接力

1. 阅读 [PRD.md](PRD.md)、[DESIGN_SYSTEM.md](DESIGN_SYSTEM.md)、[ACCEPTANCE.md](ACCEPTANCE.md)、[IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) 和根目录 [AGENTS.md](../AGENTS.md)。
2. 需求/设计已于 2026-12-30 批准，按唯一基线 v1.2 实施。检查 git status 与当前分支、已提交版本，必要时同步远端（保留他人改动）。
3. 完成 D1 修订原型评审后按阶段 F0/B0 → F1/F2/F3 → I1 → Q1/R0；避免跨任务重复开发。
4. 每个实际完成的任务更新本页和相应功能验收记录；若任务切换或中断，记录下一次能直接执行的动作。

## 已查明的项目与环境

- 当前实现：React、TypeScript、Vite、Tailwind、Zustand、Tauri 2 + Rust。核心前端 src/App.tsx、src/store/config.ts、src/lib/commands.ts，数据类型与 Rust DTO 对齐。
- Rust config_graph 负责 Root/Base/Theme 读/合/保存；theme_catalog 发现 bundled/local/custom；commands/fonts.rs 当前返回真实 family，未查询完整样式。旧 egui 目录仅供回归功能对照。
- 版本化发布 v0.2.2 同时有 macOS、Windows、Linux 包；README 过去描述旧 egui 路径和仅 macOS 发布，应以当前构建实际为准。
- 基线源码已成功克隆（含 alacritty-theme 子模块，当时目录内 174 个 TOML），未修改源码。Alacritty 0.15.1 官方 Debian 包已校验 SHA256 并在云端用户工作区解包，版本检查通过。v0.2.2 Linux portable 包下载后 SHA256 校验通过。
- 基线前端运行 npm ci（使用可写 cache）、npm run typecheck、npm run build 均通过；Rust 工具链在当时云环境未安装，因此未跑 Rust 测试。原生编辑器启动失败（GTK backend 初始化，暂无可用图形显示环境）；浏览器无法连接本地开发预览。所以基线实际 GUI 和原生 E2E 仍 **未验证**，不声称功能都正常。
- v1.0 交互原型经 Chromium 浏览器预览验证：六页导航、明暗与中英文切换、主题搜索/复制应用、HEX 即时更新、透明度更新与内存保存状态正常。JavaScript 语法及模拟状态逻辑检查通过。在线私密演示已部署，浏览器需登录访问；原型不等于原生验收。未运行生产 Tauri 测试。
- v1.1 Chromium 浏览器预览验证：高级窗口尺寸/模式、字距/行距、键鼠滚轮及字符绑定、旧版 Wayland/IPC 门控、运行配置对比、系统只读副本流程、亮色高级配色/搜索高亮。Node 设计态回归 `node docs/prototype/smoke-test.cjs` 通过；导出的示例 TOML 经 Python tomllib 解析并核对新增字段与绑定。以上为原型证据，不计入 79 项原生功能验收。
- v1.2 将采用 Driver.js 1.14.0（MIT）本地 npm 构建/固定依赖，不自写导览引擎或加载 CDN；首次可用配置内联邀请、显式启动、五步无写入引导、随时退出、应用偏好持久化及帮助重开，新增 O01–O06。本阶段 85 项原生验收仍 Not run；修订原型已通过主要浏览器交互检查。Driver.js 实际本地嵌入，npm SHA512 完整性及原始 JS/CSS、MIT 许可逐字节核对通过；首次邀请、原三步版本前进/返回/完成、跳过、关闭、Escape、点击遮罩退出、重开、草稿与页面保留、重新加载不重复邀请、折叠预览备用锚点、明暗和中英文在 Chromium 实测通过。窄窗原生、真实配置无写入和辅助技术完整验收仍为 Not run。用户反馈入口不明显后改为工具栏文字「新手引导 / Guide」，首次提示未被用户处理前刷新/预览重挂载不再隐藏；首次成功保存自动停显。Node 双挂载测试验证邀请不提前消失；用户确认入口后进一步要求丰富引导，更新为五步，补充 Open 与左侧其他设置和配置入口，保留任意步骤退出且无副作用。Chromium 实测新版 1/5–5/5 的中文各步、返回、完成、英文暗黑重开与 Skip，完成前后仍为已保存。Chromium 实测文字按钮与 `?guide=1` 直接评审入口，启动后清除参数。
- 主题保存交互修订：用户指出选择终端主题时全局 Save 不可用。修复为当前试览不同主题时 Save 即启用，与 Apply & Save 等价；预设保存先确认复制，取消保持草稿；回到当前主题或离开 Themes 丢弃未应用试览，纯明暗切换不激活保存。Chromium 实测新主题启用 Save、状态 Theme not saved、复制确认取消、直接复制保存后 Saved/按钮禁用、仅切换明暗仍禁用；Node 回归及导出 TOML 解析通过，更新 G04/T04–T06 的关联规则与引导文案。生产代码及真实原生写入仍未验证。
- 当前 GitHub 连接身份 mini-d-95：读取可用，仓库元数据返回 push=false（已复查）；未尝试绕开权限写入。文档已本地提交 docs/ui-redesign-prd，产品负责人明确选择 Fork + PR（不直接写上游 master）；远端同步等待 Fork 账号完成登录。
- 最新版兼容审查：[COMPATIBILITY.md](COMPATIBILITY.md)，最新正式版 0.17.0，V01–V07 与 P0 常用扩展（含搜索高亮和键鼠绑定）已批准并纳入 v1.1；v1.1 浏览器已验证；0.17.0 及旧版原生测试尚未执行。

## 当前任务

| ID | 状态 | 下一步 |
|---|---|---|
| D0 | Done | 产品负责人已确认六页布局、v1.1 扩展及 v1.2 低打扰新手引导范围；无需重复确认同一方向。 |
| D1 | Done | v1.2 修订版：[prototype/README.md](prototype/README.md)。保留 v1.1 的高级控件、快捷键/版本/IPC 状态；新增可选新手引导，主要浏览器交互已验证；产品负责人已确认最终原型与主题直接保存流程，批准实施。 |
| F0/B0 | In progress | 统一 Shell、组件、数据契约和无损写入；独立工作树实现。 |
| F1/F2/F3 | Not started | 按公共契约拆分主题/配色、窗口/字体/终端、配置/预览，准备并行实现。 |
| I1/Q1/R0 | 未开始 | 集成与真实原生验收；实现全部功能才交付。 |

## 风险和首批测试关注点

- 当前 Tauri 实现的 `apply_theme_entry` 会直接 save，需统一显式保存语义和避免隐式写入。
- `current_imports()` 现只重建 Base/Theme 两项，单文件及额外 import 场景、缺失拥有文件需测试与补齐，避免保存破坏配置。
- 0.17.0 主验收、0.16.1/0.15.1 版本回归；TOML 1.1 无损编辑（现有 ensure_table/ensure_subtable 可能覆盖 inline table）、真实 executable/version 门控、IPC 只读比较及缺失键鼠字段、系统 fallback 只读副本安全、绑定顺序/合法多动作须优先写 fixture 和原生验证。
- Driver.js 引导要固定 1.14.0 及许可证、本地打包；首次提示不得自动开始或写 TOML，对无配置/重复进入/锚点缺失安全处理；清理叠层、焦点与监听器，验证明暗/窄窗/键盘/离线行为。
- 当前使用 CSS 硬编码 white / rose 等、采用大圆卡片和深色固定预览层；应集中 Token 并建立视觉快照。
- 原生 GUI 需要有 GTK/WebKit 或真实 macOS/Windows 环境；如果使用 CI 十足说明实际运行范围，保留截图/日志证据，不把 build 成功当 UI 验收。

## 通用交接模板（每阶段追加或更新当前节点）

- 日期、任务 ID、分支、commit SHA、负责人或执行角色
- 真实完成的功能及修改文件，关联验收 ID
- 运行环境、命令、实际测试结果 / 未跑理由、证据路径
- 已知阻塞与可复现步骤；影响主分支和数据安全的风险
- 下次第一条动作或需要维护者决定的问题

重要文档的过时版本不在 docs 中保留副本，依赖 Git 历史；以本页最新状态和 PRD 为准。按实际用户批准与测试结果更新状态；产品范围批准不等于原生验收通过。
