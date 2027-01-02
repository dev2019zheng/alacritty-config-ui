# 开发交接与当前状态

最后更新：2027-01-02 UTC · 已批准 v1.4（2027-01-02 12:10 UTC）；上游 v1.3 已合并 `ad01ee0a50ebb9826989ad434a897306fa3d14e0`，rolling prerelease 已成功。精确 R6 head `b9d9d1cebb8f61d11f40de0fbb3b9cfeddf7853c` 常规 CI 4 jobs 及真实 Linux X11 0.17 主14/独立 strict7 范围通过；master CI 4 jobs 已成功。证据见 [R6](evidence/v1.3-r6.md)，全部 38 项 v1.3 新增完整状态仍 Not run。v1.4 68 项全部 Not run，191 项总计。设计批准不等于实现或发布批准。

## 当前可执行交接

1. [独立文档 PR #5](https://github.com/dev2019zheng/alacritty-config-ui/pull/5) 已提交，精确 head `38c176c2fb59e1a2b317822d0f98095f67e199b0` 常规 CI 四项成功。当前冻结设计为 [v1.4 PRD](PRD.md)、[设计系统](DESIGN_SYSTEM.md)、[验收](ACCEPTANCE.md)、[实施计划](IMPLEMENTATION_PLAN.md)、[版本兼容](COMPATIBILITY.md)、[原型](prototype/v1.4.html)。用户已确认；P0 实现作为后续独立 Draft 功能 PR，依赖文档 PR #5 合并。
2. 当前上游 v1.3 merge ad01ee0，不使用落后 18 commits 的 fork master 作为开发 base；从实际 fetched upstream current master 创建 topic branch。核实 merge base/父提交、工作区及真正已提交内容，保留维护者其他改动；先提交 docs PR，后续实现分阶段独立提交。
3. P0 已集成，R5 精确测试 head `8876ad82ea6ade26068550e9ace2b809d6df720d` 常规 CI 四 jobs、原有真实 R6、独立实际 Linux X11 P0/Font Doctor 定向 smoke 全绿；[R5 详细证据和净化 JSON](evidence/v1.4-p0-r5.md)，[阶段验收](VERIFICATION.md)。真 A/B 像素、隔离、过期拒绝、同根恢复、正常清理、真实字体四面诊断与单面显式保存已实测。文档归档提交与 R5 精确测试 head 区分。P0 26 项完整行仍 Not run；先合并 #5，等待维护者决定 PR #6 Ready 或继续完整验收。P1 TS/SS 随后，最后 P2 SH；未经允许不代为合并或发布。
4. 最新 v1.3 精确 R6 已经成功，[专项证据与净化 JSON](evidence/v1.3-r6.md) 原样保存；主14+strict7 实测仅 Linux X11 0.17。两个策略均 10/10 真实系统信号和准确窗口配置加载成功（get-config 不等于像素），strict Root 全部状态不变、兼容仅允许 mtime 通知与系统 ctime 联动。已完成的 R6 不应误作当前待重跑失败。继续 Q13：AUTO10 启用登录启动后实际卸载、另平台/旧版、剩余完整原生与无障碍验收；全部 38 项完整状态保留 Not run，旧 85 状态不升级。
5. [COMPATIBILITY §7](COMPATIBILITY.md#7-v14-已批准的版本化行为与具体回归-fixture) 记录各 native fixture 源码证据与预期；未运行不是 Pass。保留 X11 smoke，独立 Wayland-only proof；实际 helper、有效配置、真实窗口与 rendered swatches/fallback 证据分层。禁止用户配置读写或终端命令、IPC 写入、全局按键记录；完整验收通过前不得称完工。
6. PR #4 已合并，master push CI 与发布均成功。[master-latest](https://github.com/dev2019zheng/alacritty-config-ui/releases/tag/master-latest) 是可变滚动预发布，首次目标 ad01ee0；稳定版 v0.2.2。当前 workflow 每次 master push（包括 docs-only merge）都会触发重建并替换 rolling release/tag；不自动合并、发布，不将 docs-only tag 称 v1.4 功能发布。维护者明确决定合并/发布。

## v1.3 早期历史记录（R1–R5；不可据此认定当前状态）

以下是此前阶段的历史观察和当时下一步，保留失败/修复证据，不是当前 PR 状态或待办；最新 R6 与 master 状态以上方和证据记录为准。

- **R5 当时最新实测远端 head 989bc0fcc4843d574cd0f42078999d88e00526bf**：[常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52948250334) macOS verify、macOS/Windows package 三个 jobs 成功（78/71 Pass、各2 ignored；native-core 46+3），Linux package 状态待确认。[真实 Linux GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52948250511/job/163931179456) 前十条 PASS：重复此前八项及 Doctor 只读/取消/外部 stale/草稿/显式 Save、真实缺失 import 准确路径和错误、Partial check、零写入及原始 graph 精确恢复。随后实际深复制相对依赖与未知 env 保留、真实副本 font21 Save、Work 源 hashes 不变、返回干净 Work 均通过；解除登记确认后 line652 只读 WebDriver /elements HTTP404 stale。 [诊断 artifact](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52948250511/artifacts/18322734304) 明确 Operation complete、仅 Default 与 Work、Clone 消失、Saved；后续副本文件哈希未执行，不能认定完整移除文件保护。主 smoke 整体仍失败，后续共享 overlay、portable、Default 生命周期未执行。
- R5 独立严格 active-only 真原生再次成功（[artifact](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52948250511/artifacts/18322709423)）：兼容未勾选，一次合成终端完整重启 PID16491→16512、准确窗口8388611，之后 10 实际系统切换同新 PID/窗口，global/exact-window IPC 全匹配，Root hash/inode/mode/mtime/ctime 完整 file_state 唯一记录数1，无清理异常。兼容分支十轮也重复实测；不等于各平台完整 Auto 验收。

- **R4 历史远端 head 07314901857041c3dd915dcb80564f368cb99a44：** [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318700) 四个 jobs 全部成功：[macOS verify](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318700/job/163924673787) 9 组前端回归、typecheck/build、fmt/严格 Clippy、77 Pass / 0 Fail / 2 ignored、native-core 46 + 3 Pass（174/174 主题）；[macOS package](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318700/job/163925916736) 成功；[Windows](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318700/job/163925916780) 70 Pass / 0 Fail / 2 ignored、打包成功；[Linux](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318700/job/163925916803) 78 Pass / 0 Fail / 2 ignored、打包成功。
- [R4 真实 Linux GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318693/job/163924673710) 主 smoke 再次通过 R3 前八条 PASS（真实兼容 mtime Auto 10次同一终端、Profile 实际 Cancel/Discard/Save、Default 与自定义 Work Launch）；Doctor 实际 disclosure/物理预览/取消、外部改动过期拒绝、重新扫描后仅进草稿至显式 Save、legacy reload 移至 general 且原字段/注释/非目标哈希不变均到达和通过。随后真实缺失导入诊断等待超时（line542，[artifact](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318693/artifacts/18321109504)），artifact 为 finally 恢复已保存 Work 后的状态，故其后具体路径+哈希检查及独立复制/共享/portable/Default 生命周期未执行，主 smoke 整体仍失败。R5 查明 closed details 行本身被 harness 的子元素可见性判断错误过滤；Doctor 独立实际图 fixture 同路径迁移/保存→缺失导入→Reload→snapshot 扫描返回正确 missing+规范路径/有效修订，不必改生产诊断。
- **独立严格 active-only 实际步骤成功**（[同一 job](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318693/job/163924673710)，[严格 artifact](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318693/artifacts/18322089120)）：默认未勾选兼容，受管 import 首次显式 Save 后测试器完整重启合成 Alacritty 进程一次；合成 PID 15799→15820 / exact window ID 8388611 随后真 Portal 10 轮通过（实际 0.17 IPC ffffff/1a1b26），Root bytes/inode/权限/mtime/ctime 不变，active/slot 精确验证、同值/非活动槽/Pause/Resume/restore-disable 和隔离清理均成功。不算其他平台或全部 AUTO 完整验收。

- **R3 历史远端 head 59697aa508d58b8d8d7a54b730d363c8b9573571：** [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995705) 截至 10:13 UTC 后四个 job 已完成且全部成功的实际状态：[macOS verify](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995705/job/163920239381) 全部成功，9 组前端回归（新增真实 Numeric React/Store 竞态）/typecheck/build、Rustfmt 与严格 Clippy、77 Pass / 0 Fail / 2 ignored，native-core 46 单测 + 3 集成 Pass（含 174/174 主题）；[macOS package](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995705/job/163921570923) 成功，[Windows](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995705/job/163921570946) 70 Pass / 0 Fail / 2 ignored，NSIS/MSI/portable 包构建并上传成功；[Linux](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995705/job/163921570835) 78 Pass / 0 Fail / 2 ignored，AppImage/deb/tar.gz 构建与上传成功。R3 常规 CI 全绿。
- [R3 真实 Linux GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995659/job/163920239255) 前八条 PASS：v1.2 Guide/Theme/IPC、Manual、真实 Portal 同既存进程/准确窗口连续10转换且 Root bytes/身份/权限不变（授权 mtime），真实 Profile 登记、dirty Cancel/Discard/Save 与 root 哈希隔离；Default 无强制 --config-file 原生启动、真实 title/font/cwd/env；dirty Work Launch saved 用磁盘20、保留编辑器23直至 Discard。此前 R2 原生输入竞态已经实际复验通过。随后 Doctor 扫描完成，第一处预览按钮点击 HTTP400 element not interactable（line441，折叠 details/隐藏按钮，[诊断](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995659/artifacts/18320793997)）；后续 Doctor 修复、复制/共享/portable、Default 生命周期均未走到。PR #4 整体 native smoke 仍失败。

- R3 集成源码 `3adb1a1`：真实 Numeric 连续按键竞态、异步编辑 gate 与 Profile 工具栏名称修复，保留真实 WebDriver 输入及准确 raw/model/Save/哈希验证。新增实际 React+Store 延迟 gate 回归，9 组前端、实际 native 77 Pass/0 Fail（2 ignored、1 local AF_UNIX filtered）、49 核心（174/174 主题）、严格 Clippy 与格式均通过。该本地轮次随后已获得远端部分实测，见下方 [Draft PR #4](https://github.com/dev2019zheng/alacritty-config-ui/pull/4) 的新 CI；不以 R2 已通过的十轮局部证据代替 R3 完整 GUI 验收。

- R2 源码测试点 `38a7432`：Doctor 修复、可选 mtime-only 通知、增强真实 GUI/IPC/Portal 验收均已集成。实际本地原生 77 Pass/0 Fail、native-core 49 Pass（174/174 主题往返）、8 组前端、严格 Clippy/格式通过；仍须查看 [Draft PR #4](https://github.com/dev2019zheng/alacritty-config-ui/pull/4) 当前 head 的两项 CI，不混淆第一轮失败或本地部分证据。

- [PR #2](https://github.com/dev2019zheng/alacritty-config-ui/pull/2) 最终 head 392e97b，两项 CI 全绿；[常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52892257790)，[原生 Linux GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52892257727/job/163746863761)；真实五步引导、主题选择直接 Save、复制/保存/重载、混合导入和预设哈希、Alacritty 0.17 全局 IPC / 字号差异、文件未变证据已获。
- 上游合并 b7fd7d3 与测试 head tree 无差异；[master CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52895406496) 与[发布](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52895406500)成功。滚动包 [master-latest](https://github.com/dev2019zheng/alacritty-config-ui/releases/tag/master-latest)；版本字符串仍 0.2.2，macOS DMG 未签名、仅 arm64（[打包日志](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52895406500/job/163757964470)）。不能视为所有真机项完成。
- 后续验证保留 macOS/Windows GUI、Wayland、单窗口 IPC、真实终端行为、重启/偏好、独立窗口、无障碍、窄窗、离线、签名等未验收行，见 [VERIFICATION.md](VERIFICATION.md)。
- v1.3 活跃 [PRD](PRD.md)、[技术合同](DESIGN_SYSTEM.md)、[验收矩阵](ACCEPTANCE.md)、[任务拆解](IMPLEMENTATION_PLAN.md)、[交互原型](prototype/v1.3.html)。[独立文档 PR #3](https://github.com/dev2019zheng/alacritty-config-ui/pull/3) 远端 head `dc19b47de86938575030ddaf5ba2a34058e268bb`，产品负责人已确认全部规范且此文档 PR 已合并；此代码分支以该提交为依赖，未直接推 upstream master。
- 首轮历史本地集成源码测试点 `f18492a`；当前 R4 远端 head `0731490`（远端功能分支 `feat/v13-workspace` 的 Draft 代码 PR 以实际 HEAD 与树校验为准）；S13、Doctor、Profiles、Auto 与 UI 已接入，阶段/提交及分项证据见 [VERIFICATION](VERIFICATION.md)。固定 Default 不可移除/改名/任意换绑，最近打开的自定义 Profile 最多保存五项；原生自动发现 .toml/.yml；无文件时仅显示已建模内置子集、明确创建后才写。其他平台实际默认值/真实启动仍待验证。
- R1 历史远端功能 head `90f69e4de3681702ffd95aa705303bb1cb822851`：[macOS 常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52928602064/job/163865626842) 前端/Clippy 通过、72 Rust Pass/1 Fail/2 ignored，需修 Doctor provenance 的实际文件路径别名；[Linux 原生 GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52928602085/job/163865626863) 原 v1.2 烟测和手动流程通过，Portal/active 文件已实际切换 Light，原先运行的 Alacritty 首次 live switch 超时（[诊断](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52928602085/artifacts/18314204612)）。不要放松真实窗口断言。
- **新增已批准合同（09:43 UTC）**：严格默认（启用后完整重启受影响 Alacritty 进程一次，后续仅更新 active），可选兼容通知按唯一安全 Root、显式 opt-in 且真正 active 变更及 live reload true 后原句柄 mtime-only；Root bytes/实际身份/权限不变，不写 IPC、不自动关闭/启动进程；区分磁盘、通知与终端是否实际确认。原验收 123 ID 保持，新增 38 个完整验收均 Not run。
- **R2 真实远端 head `9defc97158d16277d1775a6b665e9e315112d792`：** [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52942628972) 全绿；macOS 77/2 ignored，Linux 78/2 ignored，Windows 70/2 ignored，native-core 46+3（174/174），三平台包构建成功。 [Linux GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52942628986/job/163912366527) 真 Portal 10 轮同一 Alacritty 0.17 PID/准确窗口（global + exact-window 只读 IPC），授权兼容分支 Root 仅 mtime、内容/身份/权限不变；非活动槽保存、Pause/Resume、dirty Discard、Restore disable 都实际通过。此后进入 Profiles，在第二次字体输入目标20时未激活 Save（实际截图 raw 018、slider 18、Saved）而整体失败；前置真正登记、同 inode 别名拒绝、第一次编辑/Cancel/Discard 原哈希通过。详见 [R2 诊断](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52942628986/artifacts/18321625114) 与 VERIFICATION。
- **R5 当时下一步（R6 / X13/V13；现已完成专项）：** 真实解除登记操作保持不变，仅修只读 DOM 观察竞态（原子查询验证已解除登记的行不存在及确认窗口关闭），保留真实物理点按、文件哈希检查、所有原生断言，不重试写操作。并行 Default 创建数据安全修复已实现：先校验损坏 manifest、禁止任何目标文件/父目录创建、UI 禁用创建入口并说明恢复；真实临时文件 native 回归通过，整仓本地 79 native Pass（2 ignored、1 本地 AF_UNIX filtered）及 9 前端、严格 Clippy/Rustfmt/typecheck/build 通过，GUI/跨平台待 R6。重跑完整主 smoke 与严格独立 smoke，验证副本解除登记后文件不动、共享 overlay、portable 包、Default 生命周期及前十条已成功场景；重跑完整常规 CI。严格/兼容 Linux X11 0.17 各十轮已获重复证据，其余旧版/其他 OS、Wayland、外部冲突、后台权限/登录/卸载/签名等继续 V13。完整 38 个新增仍 Not run，PR #4 保持 Draft 不发布。
- 下面的旧轮次状态属于历史证据，不是当前 PR 合并或 CI 状态。

## v1.2 历史交接

1. 阅读 [PRD.md](PRD.md)、[DESIGN_SYSTEM.md](DESIGN_SYSTEM.md)、[ACCEPTANCE.md](ACCEPTANCE.md)、[IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) 和根目录 [AGENTS.md](../AGENTS.md)。
2. 需求/设计已于 2026-12-30 批准，按唯一基线 v1.2 实施。检查 git status 与当前分支、已提交版本，必要时同步远端（保留他人改动）。
3. 完成 D1 修订原型评审后按阶段 F0/B0 → F1/F2/F3 → I1 → Q1/R0；避免跨任务重复开发。
4. 每个实际完成的任务更新本页和相应功能验收记录；若任务切换或中断，记录下一次能直接执行的动作。

## v1.2 历史环境及工作记录

- 当前实现：React、TypeScript、Vite、Tailwind、Zustand、Tauri 2 + Rust。核心前端 src/App.tsx、src/store/config.ts、src/lib/commands.ts，数据类型与 Rust DTO 对齐。
- Rust config_graph 负责 Root/Base/Theme 读/合/保存；theme_catalog 发现 bundled/local/custom；commands/fonts.rs 当前返回真实 family，未查询完整样式。旧 egui 目录仅供回归功能对照。
- 版本化发布 v0.2.2 同时有 macOS、Windows、Linux 包；README 过去描述旧 egui 路径和仅 macOS 发布，应以当前构建实际为准。
- 基线源码已成功克隆（含 alacritty-theme 子模块，当时目录内 174 个 TOML），未修改源码。Alacritty 0.15.1 官方 Debian 包已校验 SHA256 并在云端用户工作区解包，版本检查通过。v0.2.2 Linux portable 包下载后 SHA256 校验通过。
- 基线前端运行 npm ci（使用可写 cache）、npm run typecheck、npm run build 均通过；Rust 工具链在当时云环境未安装，因此未跑 Rust 测试。原生编辑器启动失败（GTK backend 初始化，暂无可用图形显示环境）；浏览器无法连接本地开发预览。所以基线实际 GUI 和原生 E2E 仍 **未验证**，不声称功能都正常。
- v1.0 交互原型经 Chromium 浏览器预览验证：六页导航、明暗与中英文切换、主题搜索/复制应用、HEX 即时更新、透明度更新与内存保存状态正常。JavaScript 语法及模拟状态逻辑检查通过。在线私密演示已部署，浏览器需登录访问；原型不等于原生验收。未运行生产 Tauri 测试。
- v1.1 Chromium 浏览器预览验证：高级窗口尺寸/模式、字距/行距、键鼠滚轮及字符绑定、旧版 Wayland/IPC 门控、运行配置对比、系统只读副本流程、亮色高级配色/搜索高亮。Node 设计态回归 `node docs/prototype/smoke-test.cjs` 通过；导出的示例 TOML 经 Python tomllib 解析并核对新增字段与绑定。以上为原型证据，不计入 79 项原生功能验收。
- v1.2 将采用 Driver.js 1.14.0（MIT）本地 npm 构建/固定依赖，不自写导览引擎或加载 CDN；首次可用配置内联邀请、显式启动、五步无写入引导、随时退出、应用偏好持久化及帮助重开，新增 O01–O06。本阶段 85 项原生验收仍 Not run；修订原型已通过主要浏览器交互检查。Driver.js 实际本地嵌入，npm SHA512 完整性及原始 JS/CSS、MIT 许可逐字节核对通过；首次邀请、原三步版本前进/返回/完成、跳过、关闭、Escape、点击遮罩退出、重开、草稿与页面保留、重新加载不重复邀请、折叠预览备用锚点、明暗和中英文在 Chromium 实测通过。窄窗原生、真实配置无写入和辅助技术完整验收仍为 Not run。用户反馈入口不明显后改为工具栏文字「新手引导 / Guide」，首次提示未被用户处理前刷新/预览重挂载不再隐藏；首次成功保存自动停显。Node 双挂载测试验证邀请不提前消失；用户确认入口后进一步要求丰富引导，更新为五步，补充 Open 与左侧其他设置和配置入口，保留任意步骤退出且无副作用。Chromium 实测新版 1/5–5/5 的中文各步、返回、完成、英文暗黑重开与 Skip，完成前后仍为已保存。Chromium 实测文字按钮与 `?guide=1` 直接评审入口，启动后清除参数。
- 主题保存交互修订：用户指出选择终端主题时全局 Save 不可用。修复为当前试览不同主题时 Save 即启用，与 Apply & Save 等价；预设保存先确认复制，取消保持草稿；回到当前主题或离开 Themes 丢弃未应用试览，纯明暗切换不激活保存。Chromium 实测新主题启用 Save、状态 Theme not saved、复制确认取消、直接复制保存后 Saved/按钮禁用、仅切换明暗仍禁用；Node 回归及导出 TOML 解析通过，更新 G04/T04–T06 的关联规则与引导文案。生产代码及真实原生写入仍未验证。
- 当前 GitHub 连接身份 mini-d-95：读取可用，仓库元数据返回 push=false（已复查）；未尝试绕开权限写入。文档已本地提交 docs/ui-redesign-prd，产品负责人明确选择 Fork + PR（不直接写上游 master）；已通过 `mini-d-95` Fork 提交，文档 [PR #1](https://github.com/dev2019zheng/alacritty-config-ui/pull/1) 已合并到 master（merge `d99200786acb3a3909c03047e90c7b9b1711e41c`）；功能 [Draft PR #2](https://github.com/dev2019zheng/alacritty-config-ui/pull/2) 初始 head `355b7fae908077a17491e14873bb03b6d6e36b5a`，只在 Fork 分支更新。
- 最新版兼容审查：[COMPATIBILITY.md](COMPATIBILITY.md)，最新正式版 0.17.0，V01–V07 与 P0 常用扩展（含搜索高亮和键鼠绑定）已批准并纳入 v1.1；v1.1 浏览器已验证；0.17.0 及旧版原生测试尚未执行。

## v1.2 历史任务与交付证据

| ID | 状态 | 结果与下一步 |
|---|---|---|
| D0/D1 | Done | 产品负责人批准 PRD v1.2 与最终交互原型，包括五步引导与主题直接保存；本地文档分支 docs/ui-redesign-prd（e3e14bc）。 |
| F0 | In progress | 统一 Shell、明暗 Token、双语偏好、Driver.js 1.14.0（原始提交 3f8b1f7、38e3156）；真实 React 浏览器五步导览通过；原生窄窗/无障碍仍未验收。 |
| B0 | In progress | 配置图/类型/命令、递归 import、TOML 1.1、显式保存、备份与冲突检查、37 项 core Rust fixture 测试通过（原始提交 a168280、1713246、e5afb78、0d8be17、96fb314、162e11f）；Tauri 命令宿主未验证。 |
| B1 | In progress | 原生版本/平台探测、真实字体样式、IPC 读取（bd2b5d8），实际 Tauri 链接版本探测测试三版本通过、真实字体族/样式及 IPC 参数/缺失单测通过；真实 Unix socket 与运行 IPC 未验收。 |
| F1 | In progress | 主题及配色页（c36b1ea），专项回归通过，浏览器选中直接保存/确认/取消/HEX 校验与预览通过；真实读写未验证。 |
| F2 | In progress | 窗口、字体、终端及快捷键（f3cf120），数值/字体/绑定规则单测通过；浏览器六页与透明度联动通过，原生未验证。 |
| F3 | In progress | 配置/预览、统一草稿与真实 Tauri 独立窗口入口、只读 IPC 对比，集成在 feat/ui-redesign；浏览器配置页、版本不可用和预览通过；独立 Tauri 窗口、库/本地 I/O 未验证。 |
| I1 | In progress | 已合入独立分支，npm typecheck/build/test 通过；持续审查数据安全和端到端缺陷。 |
| Q1 | Blocked | 初次编译缺 GTK/GObject/WebKit 开发包，已用真实 Debian dev 包在工作区私有 sysroot 解决；原生 check、Clippy、链接与实际构建通过。真实窗口启动仍因无显示 Failed to initialize GTK，Unix socket 创建 EPERM。三平台真实 Tauri/运行 IPC/安装包仍须 CI/实际桌面验证。增设 PR 专用 Linux GUI/IPC WebDriver smoke（166bac9），首轮 PR CI 已运行：macOS lint 失败、Linux 原生生产窗口已运行但主题状态断言失败，修复后重跑。 |
| R0 | Blocked | 上游仅读；用户授权使用 Fork + PR。Fork 已创建；PR #1 已合并，该历史阶段 PR #2 为 Draft（现已合并）。master push 会触发 rolling prerelease，不擅自合并或发布。 |

### 本轮验证记录（2026-12-30）

- Node：`npm ci`、`npm run typecheck`、`npm run build`、`npm test` 通过。npm test 包含 24 项 Token 对比度、F1/F2 规则与双语渲染、草稿/失败恢复、IPC 差异比较和原型状态回归。开发预览经 Chromium 实测六页导航、主题 Save 启用/取消/确认保存、HEX 无效禁用/合法即时预览、跨页透明度、保存后禁用、明暗切换不激活 Save。字体和 IPC 在浏览器演示中明确不可用。浏览器不写文件，不计作 native Pass。
- Rust stable 1.101.0 在工作区安装。仓库 `tests/native-core` 独立核心 crate 直接引用本分支的 config_graph/config_types/theme_catalog/dto，使用锁定依赖，`cargo test --locked --manifest-path tests/native-core/Cargo.toml` 37/37，`cargo clippy --locked --manifest-path tests/native-core/Cargo.toml --all-targets -- -D warnings` 通过；包括真实临时文件、嵌套/顺序 import、单文件/inline TOML 1.1 注释与未知字段、预设阶段化、外部冲突/备份恢复、全扩展字段与复杂绑定 round-trip、安全用户复制、放弃未保存预设副本、复杂绑定禁改、显式 dim 调色板与真实文件状态。四来源目录分类、同名路径和坏/空文件恢复通过；真实子模块 174 个可用预设逐个在隔离临时配置执行 stage → Save → 重读路径，174/174 成功、0 诊断、0 改写原预设；未调用实际运行中的 Alacritty。另在原命令体剥离 Tauri attribute 和 State shim 的独立测试验证 1 项，非 Tauri 原生测试。**不包含 Tauri 宿主。** 原生 crate 单测已加入源码，安装标准 Tauri prerequisites 后执行 README 的 cargo 命令。
- B1 独立 Rust 测试实际运行 font-kit（发现 290 个字体族、560 个样式）、Alacritty 0.15.1 二进制检测；7 项通过。另以仓库 check_alacritty_parser 示例生成真实临时 TOML，调用 0.15.1 CLI migrate --dry-run，退出 0 且文件字节不变；只验证 CLI 解析，不是终端渲染/有效配置。0.16.1/0.17.0 从官方锁定版本源码构建，与 0.15.1 一起运行真实版本探测及 native-generated TOML 的 CLI dry-run，三版本均通过；0.17 多行 TOML 1.1 及实际导入文件 dry-run 无修改。IPC JSON/参数/超时基于 fixture，真实 Unix socket 创建 EPERM，真正运行 IPC 未验收。
- 原生 `cargo check --locked`、`cargo clippy --locked --all-targets --all-features -- -D warnings`、`cargo fmt --all -- --check` 与 `cargo build --locked --features tauri/custom-protocol` 均通过（Linux ELF 已链接，无缺失动态库）。完整 `cargo test` 41 Pass/1 Fail（socket EPERM）/1 ignored；过滤明确不可用 socket 测试后 41 Pass、3 个真实版本 ignored probe 另行分别通过。实际 GUI 启动失败 Failed to initialize GTK（无图形显示），不能宣称桌面验收。详见 [VERIFICATION.md](VERIFICATION.md)。CI 更新为 `npm test` 与目标平台原生 cargo tests；Driver.js 许可证加入三平台包检查。新增 PR 专用 Linux smoke：真实 production binary 与 Xvfb/WebKitWebDriver、固定 tauri-driver 2.2.0、Alacritty 0.17.0，五步导览、主题直接保存，校验文件哈希/重载，以及启动真实隔离终端后只读 IPC（运行字号与文件不同、未报告字段）；脚本语法/工作流 YAML/CLI entry 静态检查通过。首次 CI 已实际触发，结果详见下方；真实 GUI/IPC 与安装包未全验收，85 项逐项状态已登记，见 ACCEPTANCE。

### CI 修复轮（2026-12-30）

- 已核对首轮 PR #2 精确 SHA `355b7fae908077a17491e14873bb03b6d6e36b5a`：[macOS CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52784009964/job/163398076206) 前端、Rust fmt 通过，严格 lint 因 macOS 条件编译 unused_mut 失败；[Linux 原生 smoke](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52784010073/job/163398100395) 真实生产构建、174 主题、五步引导无配置修改、主题选择立即启用 Save 成功，旧状态断言失败，未到实际磁盘保存/IPC。所有剩余验收见 [VERIFICATION.md](VERIFICATION.md)。
- 本轮修复 socket 目录构造及原生状态断言，扩充首次引导可发现性和状态诊断；不放宽真实保存、文件哈希或实际 IPC 检查。同步补齐 PRD 页面记忆、独立预览双语标题/等待文本、亮色卡片悬停小字对比度；页面偏好与配置内容相互独立，预览标题权限仅限该窗口。`npm ci`、typecheck、7 组 test（26 项对比度、页面偏好新增回归）、build、Python smoke 语法/CLI/状态轮询、Rustfmt 和 socket 目录严格 lint 专项均通过；本轮没有真实 macOS/Linux GUI 复验，不能声称全部通过。修复提交 `dd635066f43a1d377e58f7564f7d5643f01a4ade` 的 [macOS CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52889879784/job/163739032816) 通过严格 Clippy，Rust 单测 38 Pass/4 Fail/1 ignored（四个断言均为 `/var` 对 `/private/var` 物理路径同一性问题，实际 socket 单测通过）。[Linux Native smoke](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52889879820/job/163739033119) 在实际生产窗口通过首次邀请/Guide 标签可见、五步引导无修改、选中主题后 Save 启用、精确状态、确认复制并写入真实文件，随后发现混合 Base `[font]` + `[cursor]` 被误判为 active theme 且保存时其直接 import 丢失；这是数据保留缺陷，禁止因测试失败而放宽导入或哈希验收。R3 已修复配置图：独立外观文件才可替换为主题，混合 Base、未知顶层设置及嵌套 import 保留，混合候选给出配置管理诊断；macOS 断言校验实际规范化路径。真实 core 41/41（含全部 174 个主题、两次混合 Base/extra fixture 保存重载、别名和嵌套未知设置），严格 core Clippy、Rustfmt 与 Python smoke 静态/状态门控回归通过。新 head `6a2670726073eaa4c7cb01b3ef775ec4053451ea` 的 [常规 CI 全绿](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52890937374)，macOS 严格 lint、45 native tests（1 ignored）、41 core tests、三平台 package smoke 成功；[Linux 实际 GUI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52890937372/job/163742496114) 真实主题试览、复制、保存、重载及真实 import/preset 文件 SHA 均通过，混合导入缺陷已在该原生 fixture 复验关闭。后续独立 Alacritty 进程因 `libxkbcommon-x11.so` 无法加载而退出（[原始诊断](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52890937372/artifacts/18300056025)），没有得到 IPC 数据；R4 仅补齐 Ubuntu 测试依赖与启动诊断，不改变生产编辑器，CI 通过前保持 Draft。
- 交接：先在当前 Draft PR 检查两个工作流实际结果（不再以旧文档 PR 或 master v0.2.2 发布结果作重构证据）。失败查 job/step，成功也须核实 macOS/Windows/其他原生场景及剩余行；merge master 会发布滚动包，未达成发布门槛不得合并。

## 风险和首批测试关注点

- 基线 Tauri 的 `apply_theme_entry` 曾直接 save；本分支已改为阶段化，需通过真实 Tauri 入口验收，不只测试配置图。
- 基线导入重建缺陷已用配置图重构和 fixture 覆盖；仍需真实 Alacritty 对导入优先级、缺失场景进行验证。
- 0.17.0 主验收、0.16.1/0.15.1 版本回归；TOML 1.1 无损编辑（现有 ensure_table/ensure_subtable 可能覆盖 inline table）、真实 executable/version 门控、IPC 只读比较及缺失键鼠字段、系统 fallback 只读副本安全、绑定顺序/合法多动作须优先写 fixture 和原生验证。
- Driver.js 引导要固定 1.14.0 及许可证、本地打包；首次提示不得自动开始或写 TOML，对无配置/重复进入/锚点缺失安全处理；清理叠层、焦点与监听器，验证明暗/窄窗/键盘/离线行为。
- 基线硬编码样式已替换为集中 Token；原生窗口视觉快照与 800×600 验收未完成。
- 原生 GUI 需要有 GTK/WebKit 或真实 macOS/Windows 环境；如果使用 CI 十足说明实际运行范围，保留截图/日志证据，不把 build 成功当 UI 验收。

## 通用交接模板（每阶段追加或更新当前节点）

- 日期、任务 ID、分支、commit SHA、负责人或执行角色
- 真实完成的功能及修改文件，关联验收 ID
- 运行环境、命令、实际测试结果 / 未跑理由、证据路径
- 已知阻塞与可复现步骤；影响主分支和数据安全的风险
- 下次第一条动作或需要维护者决定的问题

重要文档的过时版本不在 docs 中保留副本，依赖 Git 历史；以本页最新状态和 PRD 为准。按实际用户批准与测试结果更新状态；产品范围批准不等于原生验收通过。
