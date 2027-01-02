# v1.4 实施验收记录（保留 v1.2/v1.3 历史证据）

更新：2027-01-02 UTC。已批准 v1.4（2027-01-02 12:10 UTC）；上游 v1.3 已合并 `ad01ee0a50ebb9826989ad434a897306fa3d14e0`，rolling prerelease 已成功。精确 R6 head `b9d9d1cebb8f61d11f40de0fbb3b9cfeddf7853c` 常规 CI 4 jobs 及真实 Linux X11 0.17 主14/独立 strict7 范围通过；master CI 4 jobs 已成功。证据见 [R6](evidence/v1.3-r6.md)，全部 38 项 v1.3 新增完整状态仍 Not run。v1.4 68 项全部 Not run，191 项总计。设计批准不等于实现或发布批准。 85 项原完整状态不变；38 + 68 新增完整状态均 Not run。区分实际文件/准确窗口加载配置/屏幕像素；以下原型及源级 fixture 不算 native 功能通过。

## v1.4 P0 本地集成记录（2027-01-02 UTC）

- 已独立提交 [批准文档 PR #5](https://github.com/dev2019zheng/alacritty-config-ui/pull/5)，精确 docs 基线 `38c176c2fb59e1a2b317822d0f98095f67e199b0`；以下是 P0 Native Preview Lab + Font Doctor 的阶段性实现/验证记录，不是合并或发布记录。
- 最终 P0 本地功能源码 `768b26ec98f62cfaf1c329f3b774287d3fa99147`：真实 Tauri 全目标 `cargo check --locked --all-targets --all-features`（集成前一等价入口）、`cargo fmt --all -- --check`、helper `rustfmt --check`、严格 `cargo clippy --locked --all-targets --all-features -- -D warnings` 通过；实际链接后的 `cargo test --locked --all-targets --all-features -- --skip commands::runtime::tests::explicit_socket_read` **108 Pass / 0 Fail / 2 ignored / 1 filtered**。被过滤的 socket 测试确为本地 AF_UNIX 创建 EPERM；不得在远端 CI 跳过。实际本地 `cargo test --locked --manifest-path tests/native-core/Cargo.toml` **60 + 3 Pass** 含 174 个 bundled themes 文件 fixture 原文件不变。前端源码 `99d7ff34a8ec1d577ef4b9a6fab21de47d5f035e`（此后仅 Rust 安全/格式修复）前端 10 组含 P0 React/store 协调回归、typecheck 和 Vite build Pass；真实 Chromium 双语/暗色 800×600 与无 native 环境提示、焦点回退为 UI 证据，IPC 测试使用模拟桥接不计 native acceptance。Python smoke harness 三项单测、语法/CLI 帮助及私有 MIME/font preflight 通过。
- P0 本地真实证据：冻结 Saved/Draft 颜色与字号、字体原始显式/省略/继承、外部修订/alias/FIFO 拒绝、Auto slot 与 active 区分、真实图单项字体保存/撤销且其他来源不变。实际 Linux 系统 DejaVu Mono 与 proportional 对照的 cmap/advance、Noto TTC 不同 face index 与替换身份、字体 worker watchdog 测试。固定 helper 实际隔离 Linux PTY 输出和补充平面标量、nonce + PID/parent、0600 marker、无输入 echo/control suspension、撤销 heartbeat 后正常退出；编译嵌入的 helper SHA256 `c66886c8053d63841eaaef4618580ea29996aec3dd5a72072e1e1306f585069d`。Unicode16 控制类穷举、四平台视觉配置/安全 CLI 参数策略单测通过。真正 Alacritty 0.17.0 X11 官方锁定版 `--version`、`--help`、生成隔离 TOML 的 `migrate --dry-run` 成功；无显示时 winit 在配置加载前退出，不能认定实际配置加载/失败回退或像素验证。Windows x86_64 GNU 与 macOS aarch64 原生预览模块独立交叉编译检查通过；不是完整 Tauri 打包或该平台真实运行。所有测试仅合成文件/窗口样本，不执行用户配置命令。
- P0 引入固定 `ttf-parser = 0.25.1`（MIT OR Apache-2.0）供受限实际 OpenType/TTC 元数据、cmap 与 advance 查询；既有 font-kit 0.14.3 供系统 face 发现；`unicode-general-category = 1.1.0`（Apache-2.0）供单 scalar 类别校核。构建时使用目标架构 rustc 编译无额外运行时依赖的固定 helper 并嵌入应用；不是运行时下载或 PATH 查找。仍需真实各安装包/签名/资源权限验证。
- 已准备互不替代 v1.3 R6 的独立 [P0 Linux X11 生产应用 smoke](../tests/native-smoke/v14_p0_smoke.py) 与 [CI workflow](../.github/workflows/native-v14-p0-smoke.yml)。其真实生产 Tauri/Alacritty 0.17、显示窗口、进程/安全哨兵/清理、实际源文件状态、字体 inventory/cmap 场景在此记录尚 Not run（P0 独立远端 CI 待启动）；harness 本身的运行不等于实际 smoke。阶段性状态须随后用准确 dispatch head/run、失败断言、artifact 及清理记录更新。
- 即使上述 smoke 通过，也不代表全部 P0 通过：macOS/Windows/Wayland 真 GUI、0.16.1/0.15.1、无批准注入缝的生产暂存损坏路径、成对 builtin-vs-font 栅格化与真实 fallback 链、自动主题 slot-specific 试览、主题 trial/虚拟 Default/crash/TTL、无可安全观测目标的 stock opener 鼠标触发均需独立补证。配置快照/实际窗口加载/真正像素观察、字体 inventory/cmap/renderer 证据分别记录。
- **完整 NPL01–14、FD01–12 共 26 项仍 Not run；P1/P2 42 项仍 Not run；原 123 项及历史 R6 原证据不改。** 未执行的真实环境与故障分支不能以构建/源码/原型替代。

### P0 R1：macOS 路径保护与真实 UI 草稿比较修复（2027-01-02 UTC）

- 初始 Draft PR #6 head `0b26c8f1e0171000da40a8618defb7381f26b911` [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53298567061/job/165058969036) 前端、构建、格式、Clippy 均通过；macOS Rust 测试 104 Pass / 3 Fail / 2 ignored：两项 FD snapshot 以非规范 `/var` 路径匹配规范 graph 路径而失败；共享源保护测试暴露 `protect_files` 原样登记别名会绕过规范路径比较的风险，不能将实际保护失败当作仅测试问题。
- 本地修复 `03c5156` 使 preset/shared 保护集合在登记时规范化且整批失败不部分登记，实际调用传播错误；测试使用真实规范路径匹配和公开保护 API，并增加确定性 symlink-parent 别名及显式 Save 后受保护源 bytes/SHA/identity/mtime/permissions 不变的断言。未放宽原断言，不向用户配置写入。本地严格 Clippy、真实链接 108 Pass / 0 Fail / 2 ignored / 1 AF_UNIX EPERM filtered，真实 core 60+3 Pass。
- 初始同一 head [既有 R6 原生回归](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53298567062/job/165058967961) 实际成功：主 14 范围，独立 strict 10/10 真 Portal 切换，Guide/Theme/IPC/Profiles/Doctor/Auto/Default 保留；属于既有功能准确配置加载证据，尚非 P0 新原生像素。Artifacts [main](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53298567062/artifacts/18465499165)、[strict](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53298567062/artifacts/18466551719)。
- 初始 [P0 X11 真 GUI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53298567175/job/165058968000) 已构建真实 Tauri，实际加载配置、识别 0.17.0、修改草稿、合法 U+1F600 至 Prepare；超时在等待显式 review（line 744）。[诊断 artifact](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53298567175/artifacts/18466695833) 真实 UI 显示 Source changed while preparing，Unsaved draft 保留，未启动原生窗口。原因：前端 HEX 小写、Rust RGB 序列化大写，内存 flush 前后字面比较误判。本地修复 `e763a75` 针对已知颜色叶子及 native f32 表示进行语义比较，保持 Profile/Root/revision、数组顺序、任意文字、真正并发编辑和确认严格；新增真实 store + 模拟原生规范化和真实不同 RGB/文字/跨 Profile 拒绝回归。未放松任何实际 GUI 断言。新 head 的远端 macOS、Windows、Linux 及独立原生 smoke 待实际复验。完整验收状态不改变。

### P0 R2：真实审阅按钮布局（2027-01-02 UTC）

- R1 精确 head `4c762379241aab183832644642d007ed43bdcb39` [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53299600363) 四项全绿；macOS 107、Linux 109、Windows 98 项 Rust 测试 Pass，各 2 ignored、0 Fail、0 Filtered，native-core 60+3 通过。三平台包构建通过。R1 [既有真实 Linux R6](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53299600353/job/165062219346) 主 14 范围通过，独立严格 10/10 真 Portal 切换且 Root 完整 file-state 不变；[main](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53299600353/artifacts/18466272435)、[strict](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53299600353/artifacts/18465904837)。仍是既有功能准确窗口配置加载回归，不是 P0 新窗口像素或完整跨平台验收。
- R1 [P0 真 X11 GUI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53299600278/job/165062218387) 成功到达合法 U+1F600 的真实审阅（此前 R0 来源误判已修），在原生 WebKit 实体点击 Cancel plan（line 746）HTTP400 element not interactable。实际 1480×940 [artifact](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53299600278/artifacts/18466448490) 显示长审阅详情使底部仅露出取消/启动按钮上沿；是真实布局问题，不是原生窗口已启动或测试可跳过。
- R2 保持所有详情、强制防护、显式确认及取消/启动状态不变；将原生试览弹窗的标题和授权/操作区固定在独立滚动详情区外，审阅内容可完整滚动并具备键盘焦点。新增 React 测试检查双操作位于独立 footer、审阅区焦点及原有状态与明确点击逻辑。实际 Chromium 以受控模拟 IPC 渲染真实 React 审阅组件与生产 CSS，在 1480×940、800×600（双试览/简中暗色）、420×560 两操作完整可见、中心命中、物理点击取消正确释放 1/2 计划，长详情可滚动、无横向溢出/页面错误；这是浏览器布局证据，不是实际 Alacritty 渲染。10 组前端、typecheck/build 均通过；改动只在前端与测试。真实 WebKit 原物理点击/后续 native/window/pixel 断言不修改，当前精确 head 新 CI 待重跑，完整 NPL/FD 验收仍 Not run。

### P0 R3：真实启动后的隔离 PATH 与失败清理验收修复（2027-01-02 UTC）

- R2 精确 head `9bc092508c324ff10c88262cda88ef5ed330a41c` [P0 X11 smoke](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53303168167/job/165073363315) 已通过长审阅的真实实体取消和启动；两个独立 Saved/Draft Alacritty 会话均实际到达 HelperReady，第一组精确 PID、父子进程、私有配置、固定 helper、nonce 与握手验证已通过。随后 line 471 仍断言探测专用的不存在 PATH，实际正常启动使用仅含固定资源的私有会话目录，导致测试未到达真实 X11 window/pixel 或 FD 后续流程。[失败 artifact](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53303168167/artifacts/18467064874) 还记录测试失败时残留两个私有目录；没有将失败或局部启动标为完整验收通过。
- R3 仅调整验收脚本：实际启动的 PATH 必须等于规范绝对私有目录，目录所有权/0700/身份、资源白名单、常规文件/单链接/唯一可执行 helper、父子环境、临时目录及原生 child window ID 均严格核验；注入无害 PATH/环境哨兵，保留现有实际物理交互、独立安全 CLI 参数、文件状态与像素断言。与固定审阅 footer 同步过期拒绝提示选择器。原始测试失败时优先通过真实应用 Close 处理经 PID/父子/路径/nonce 核验的会话；必要时仅对精确 owned PIDFD 后备终止，不删除残留目录来掩盖失败。失败仍非 Pass，正常清理原断言不放宽。
- 本地 Python 4 个 harness 单测（新增私有 PATH 正例、额外可执行文件、符号/硬链接及异常执行位拒绝）、语法/CLI 及 diff 校验通过；真实 P0 远端重新运行待验。P0 26 项、v1.4 新增 68 项完整状态仍 Not run，191 项总数不变。PR #6 保持 Draft。

### P0 R4：真实 A/B 像素与过期拒绝后的 WebDriver 观察修复（2027-01-02 UTC）

- R3 精确 head `bdaab12ba7a73c291391310c2d72c7cd6f0e63fc` [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53304340823) 与 [既有真实 Linux R6](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53304340820) 均 success。独立 [P0 X11](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53304340814/job/165077044185) 首次实际通过 owned A/B Alacritty 窗口与不同 Saved/Draft 背景像素区分、两会话容量、源文件不变；独立的真实 malformed-config loader 仍启动固定 helper（独立对照，非生产注入）、外部 draft 编辑后冻结的旧窗口像素和配置保持、精确 owned 清理；实际外部 Root 改动后过期确认拒绝、无启动或源文件写入。R3 隔离 PATH/父子环境/辅助程序和真实点击严格断言均已到达并通过。随后 line 903 恢复 fixture 并实际点击 Reload/Discard 后，读取真实 UI 的暂时 `error` 字段被共用 WebDriver 客户端误当协议错误，提前结束；FD 尚未开始，整套仍 failure。
- 已核验 [原始失败 artifact](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53304340814/artifacts/18467399310) SHA256 `2902c72d9642cfd42cd631e2a39721366733b33aaef7bc8a7275a12228981a43`；6 个文件，含明确的失败清理完成记录，无 cleanup-error/result.json。没有把失败 archive 当作完整通过。
- R4 仅调整 WebDriver 协议解析：HTTP 4xx/5xx 仍抛出真实协议错误，成功响应必须有 value（包括合法 null），成功的 DOM 观察值可如实包含页面 error 字段。原有 wait_clean 仍要求无错误、无弹窗、Save 禁用、Reload 可用、Saved 与精确原路径；不模拟或绕过真实输入。新增两项测试核验 2xx UI error 数据、合法 null、真实 HTTP400 及非规范 envelope。6 个 Python harness 单测、语法/CLI 与 diff 检查通过；当前 head 仍需真实重新运行，P0 26 项和 v1.4 新增 68 项完整状态均 Not run，191 总数不变。PR #6 保持 Draft。

### P0 R5：关闭审阅后仅识别当前编辑器错误（2027-01-02 UTC）

- R4 精确 head `ba6e44d06d96e5e23354061d34086722e9bc7c40` [P0 X11](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53309430729/job/165093013979) 再次真实通过 R3 四段：不同 A/B 真实窗口像素、无源文件写入、容量/隔离、独立 malformed 输入对照、冻结像素与 owned 清理、外部 Root 过期拒绝；随后原 wait_clean 在 line 903 超时，未到达 FD。[原始失败 artifact](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53309430729/artifacts/18470561714) 已下载核验 SHA256 `af23ccc534b3db4f807dbb0d1fa539d6f264efb026c3e59cbe4c85c236f78b34`，真实截图和页面显示 Default / Saved、原背景 #284059、Reload 可见、无打开弹窗/可见错误，失败清理记录完成；不存在 result.json。既有 [真实 R6](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53309430726) success。
- 来源核对确认 NativePreviewLab 在关闭后仍挂载，旧拒绝的局部 `notice error` 保留在 **关闭** dialog 中，reopen 时明确清除；共用 editor_state 之前用全 DOM 首个匹配项无差别判为当前编辑器错误。R5 保留 closedDialogErrors 诊断，只将非关闭 dialog 的全部实际错误作为 activeErrors，任何打开弹窗/当前错误仍阻止 clean；同一 DOM 快照读取精确根路径，超时输出原始末次状态。恢复后的 Root/Base/extra/174 个 preset 文件状态与无命令哨兵额外核验；实际物理点击、Save/Reload/路径/错误门槛与像素无放宽。真实 Chromium DOM 正反例验证闭合局部 notice、打开 modal、全局 error 与精确根；7 个 harness 单测（包含错误/脏状态/错误根路径等拒绝）、语法/CLI/diff 通过。仅测试修复，当前 head 的实际 GUI / Font Doctor 仍须复验，完整 191 项状态维持不变；PR #6 Draft。

### P0 R5 最终定向实测通过（精确 head；2027-01-02 UTC）

- 精确 head `8876ad82ea6ade26068550e9ace2b809d6df720d`，tree `cc78dbe4f308e2f4ad90f51437c8057a8dbcd421` 的 [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53310393834) 四 jobs、[既有真实 R6](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53310393826)、[P0 实际新 GUI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/53310393855/job/165096012558) 均 success。真实 A/B 各 1200 采样点，Saved 匹配 1073、Draft 1074，彼此 0；隔离/冻结/外部 stale 拒绝/同根 Reload/Discard 与精确 normal cleanup 均通过；实际四面 Font Doctor、Bold 采用取消/Undo 后源不变、无法用原 style 时非 Exact、显式 Save/re-read 且仅目标字段变化通过。 [完整证据说明与净化 JSON](evidence/v1.4-p0-r5.md) 已归档准确原始 ZIP SHA、结果及未验收项。不是完整 26 项或跨平台验收；191 总数与各完整状态不变。代码 PR 保持 Draft，先合并文档 PR #5，再按用户选择处理 Ready 或续验。

## v1.3 R6 最新真实结果（精确 head）

- [R6 证据说明](evidence/v1.3-r6.md)、[净化 JSON](evidence/v1.3-r6-native-evidence.json) 保存四个常规 CI jobs 通过、真实 Linux X11 主14与严格独立7范围 success/cleanup。
- 两组实际 Alacritty 0.17 精确窗口已加载配置的只读 IPC 证据各 10/10，非逐像素观察；兼容同既有 PID，仅允许 Root mtime/系统 ctime；strict 合成进程完整重启一次后同新 PID、Root 完整状态不变。
- 主 smoke 真实独立副本保存与解除登记哈希、共享 overlay、portable env 排除/round trip、Default 生命周期均通过；完整跨平台、异常与遗留项未完成。PR #4 合并/发布、master CI 后续成功不自动提升任何完整验收。
- 以下 R5/R1–R4 均历史证据，不再是下一步或当前状态。

## v1.3 R5 历史实际 Doctor 缺失导入与独立复制（R6 前）（2026-12-31 UTC）

[Draft 功能 PR #4](https://github.com/dev2019zheng/alacritty-config-ui/pull/4) R5 head 989bc0fcc4843d574cd0f42078999d88e00526bf；下列结果仅归属此精确提交。文档 PR #3 已合并，功能仍 Draft。

- [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52948250334)：[macOS verify](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52948250334/job/163931178705) 全部通过，78 Pass / 0 Fail / 2 ignored、native-core 46 + 3 Pass（174/174 主题）；[macOS package](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52948250334/job/163932297715) 与 [Windows package](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52948250334/job/163932297720) 成功，Windows 71 Pass / 0 Fail / 2 ignored；[Linux package](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52948250334/job/163932298031) 状态待确认。原生包构建与实际安装、卸载、GUI、签名验收分开，不将各平台重叠测试数累加为验收 ID。
- [R5 真实 Linux GUI/IPC 主 smoke](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52948250511/job/163931179456) 前八条 PASS 再次确认 R4 的真实五步 Guide、theme copy/save/reload 和哈希、真实 IPC、Manual 策略、兼容模式精确目标进程/窗口的 10 次实际系统主题切换且 Root bytes/inode/权限不变、独立 Profiles dirty Save/Launch 等实际场景。其后第九条 PASS 证明 Doctor 真实只读扫描、预览 Cancel、外部编辑导致旧计划拒绝、接受仅草稿直至显式真实 Save；**第十条 PASS 证明实际缺失 import、准确未解析路径和错误严重度、Partial check、零写入且原始 Work graph 精确恢复**：合成缺失文件未创建、检查期间 Work 与 inherited 哈希不变、Default/preset 哈希保留；真实原先 imports Reload 并已清洁。R4 的 closed details 行 visibility 缺陷经真实 GUI 证实已解决。此为 DC01/04/05/07/08/11、PRF12 的部分实测，不等于所有 Doctor 异常与迁移都验收。
- 真实独立深复制流程进一步通过：从 Work 创建 Clone smoke，真实 root 保留字号 20、相对 import 且目标文件实际位于副本目录、合成未知 env 字段保留，Work 两个源 hashes 不变；实际选择 Clone、数字输入 21，点击 Save 后真实副本 TOML 字号 21 且 Work hashes 不变；返回原 Work 已清洁，后续点击解除登记确认。此为 PRF03/05/07 部分证据。
- **主 smoke 整体仍 Fail**：tests/native-smoke/v13_smoke.py:652 等待解除登记时只读 WebDriver POST /elements HTTP404 stale element reference（React 更新列表时节点句柄失效）。[R5 失败诊断 artifact](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52948250511/artifacts/18322734304) 的真实 page/截图显示 Operation complete、仅 Default 和 Work（Clone 已消失）、Work 编辑器 Saved。这证明实际解除登记界面结果已出现，而随后副本源文件哈希不变断言尚未执行，不能宣称解除登记文件安全验收通过。共享 Base overlay、portable 导入导出、Default 生命周期等后续真实场景未执行。R6 计划将只读异步状态查询改为原子 DOM 观察（包含明确行不存在、确认窗口关闭），仍保留真实物理点击及源文件哈希断言，不重试任何可能写入的操作、不绕过 UI、不弱化失败门槛。
- 同一实际 job 的独立严格 active-only 专项再次成功：[R5 严格 artifact](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52948250511/artifacts/18322709423)。artifact result.json PASS：兼容 opt-in 未勾选，真实 fixture-only 完整重启一次 PID16491→16512、准确 child window8388611，随后 10 次真实 Portal 切换保持同一新 PID/窗口，所有 global/exact-window IPC 值匹配，Root SHA/inode/mode/mtime/ctime 完整 file_state 唯一记录数1，无清理错误。严格默认与兼容 mtime-only 模式在 Linux X11 0.17 的核心原生场景已重复实测，不证明其他平台、版本、权限与后台行为。
- R6 并行独立审查发现 Default 创建失败边界：现有逻辑在验证损坏 manifest 之前创建新配置文件，再尝试回滚。R6 已将 manifest 校验移至新建目录/文件之前，UI 双语提示恢复清单且禁用创建入口。实际 Tauri 原生回归使用真实临时目录，验证损坏 bytes 不变、新父目录/目标均未创建，删除测试清单后首次使用正常创建；8 项 Profiles 原生测试及整仓本地 79 Pass / 0 Fail（2 ignored、1 本地 AF_UNIX filtered），9 组前端、typecheck/build、严格 Clippy/Rustfmt、Python 检查通过；真实 GUI 与跨平台仍待验。
- R6 须重跑完整主 smoke（含解除登记后文件哈希、共享 overlay、portable package、Default 生命周期）和严格独立 smoke 及三平台常规 CI。真实 macOS/Windows GUI、Wayland、旧终端版本、登录/后台/卸载、无障碍/安装/签名等仍待验。**全部新增 38 项完整验收仍 Not run**，原 85 项完整状态不变；未合并/发布。

## v1.3 R4 历史实际严格/兼容原生热重载双分支、Doctor 修复与 R5 待验证（2026-12-31 UTC）

远端 [Draft 功能 PR #4](https://github.com/dev2019zheng/alacritty-config-ui/pull/4) R4 head 07314901857041c3dd915dcb80564f368cb99a44（以下证据仅归属该提交）。文档 PR #3 已合并，不代表功能完成/发布。

### 常规 CI 与真实 metadata-notification 主 smoke

- [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318700) 四个 jobs 全部成功：[macOS verify](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318700/job/163924673787) 9 组前端回归、typecheck/build、fmt/严格 Clippy、77 Pass / 0 Fail / 2 ignored、native-core 46 + 3 Pass（174/174 主题）；[macOS package](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318700/job/163925916736) 成功；[Windows](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318700/job/163925916780) 70 Pass / 0 Fail / 2 ignored、打包成功；[Linux](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318700/job/163925916803) 78 Pass / 0 Fail / 2 ignored、打包成功。 原生包构建不是三平台 GUI 或安装后/卸载/签名、公证验收；各测试数不能相加为 123 个验收项。
- [R4 实际 Linux GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318693/job/163924673710) 完整日志前八条 PASS 再次确认：v1.2 真实 Guide、主题 Copy/Save/Reload 与文件哈希、真实 Alacritty 0.17 只读 IPC；默认 Manual 与应用明暗独立，授权兼容通知模式下私有真实 GTK XDG Portal 连续 10 轮真实系统切换，原有 PID 与准确窗口未重启，Root bytes/inode/权限不变（仅 mtime）。后续同值/非活动槽、Pause/Resume、dirty Discard、恢复原 import 禁用前置断言均通过，真实 Profile 注册、dirty Cancel/Discard/Save、独立 root SHA 隔离再次通过；实际 Default 无强制 --config-file 原生发现与真实 IPC title/font，Work dirty Launch Cancel/Launch saved 使用已保存20且编辑器保留23至 Discard，实际独立进程、参数/cwd/env 和哈希检查再次通过。
- **Doctor R3 折叠点击缺陷已实际复验解决**：R4 真 GUI scope Work，真实扫描、可见 disclosure/summary 展开及准确源路径，真实物理点击 diff 预览与取消；取消无 dirty、两 Profile 和继承文件哈希不变。随后真实生成第二个修复计划，外部添加合成注释后的过期计划被拒，未启用 Save、外部修改及 Default 哈希不动；重载、重新扫描已批准修复仅进入草稿，直到显式真实 Save 前文件不变。真实写回后读取实际 TOML，旧顶层 live_config_reload 已迁为 general.live_config_reload=false，原字号20和外部注释保留，继承 env、Default/preset 源 hashes 未变（v13_smoke.py:455–526 均已到达/通过相应断言）；此为 DC01/07/08/PRF12 的实际部分证据，不是全部 Doctor 场景通过。
- **主 smoke 整体仍 Fail**：真实外部向 Work root 注入 intentionally-missing.toml、Reload 后点击 Doctor 扫描，tests/native-smoke/v13_smoke.py:542 等待 data-code=missing 诊断超时。 [R4 诊断归档](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318693/artifacts/18321109504)。该缺失导入诊断/具体路径展示及其后哈希检查未完成；artifact 截图与 page.txt 在 finally 恢复并 Reload 前一有效 Work root 之后采集，只能确认恢复后的状态，无法判断超时瞬间报告。后续独立副本/共享 Base/portable package/Default 生命周期等真实流程尚未走到。R5 已定位为 harness 可见性误判：原 generic visible 为修折叠子元素而把闭合的 details 行本身也判不可见，实际缺失导入 diagnostic 是未展开的 details。独立 Doctor 核心实际 fixture 重演迁移及 Save → 外部加入缺失 import → Reload → graph snapshot → Doctor scan，正确得到 missing 类型、规范路径、当前有效修订；不需要变更生产诊断规则。R5 测试改为识别 details 行、仍要求真实展开与路径/哈希断言，并在 finally 恢复前采集真实失败状态，恢复验证成功后继续独立 Profiles 流程但保留任一失败，不隐藏红灯。新增专项核心回归及最终实际 GUI 复测待取得。

### 独立严格默认 active-only 原生专项（本 step 已通过）

- 同一 [真实 Linux job](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318693/job/163924673710) 中 **Run strict active-only reload regression 步骤 Success**，在 metadata-notification 主流水线失败后仍以独立 Xvfb、独立 D-Bus/真实 Portal 私有 HOME、同一生产 Tauri binary 运行，[严格专项诊断与结果](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52946318693/artifacts/18322089120) 已上传。
- 初始 Manual 和兼容选项默认未勾选；严格的受管主题启用授权准确写明一次完整终端重启/no Root 自动修改；取消 review 无文件/元数据变化。显式确认后真实导入 active 与原先窗口一致；仅测试启动器针对已验证的合成 Alacritty 进程完整退出并重新启动 **一次**（新 PID/socket/实际窗口，应用本身不执行终止/启动）。严格模式仍未开启兼容 mtime。
- artifact result.json 明确 PASS：原合成 PID 15799 → 新 PID 15820，准确 child window ID 8388611（X11 数字 ID 可能复用，但进程与 socket 已换）；10 次真实 OS Portal 切换逐次保证同一新 PID/准确窗口，global 与 exact-window 只读 IPC 背景色交替 ffffff/1a1b26、active 精确等于目标 slot，Root 字节 SHA256/真实设备和 inode/文件权限模式/mtime/ctime 全程不变，整个 10 轮 Root file_state 只存在一组唯一记录，slot snapshots 与未触动的原 preset/import hashes 不变；同值无自动写、非活动槽 Save、Pause/Resume（恢复 fdf6e3）、Disable/Restore original（恢复 1a1b26）（显式授权恢复原 import）后实际终端原配色及禁用后无写等剩余断言、隔离环境清理后写出了 PASS result，无清理报错。这个独立专项是 AUTO01/02/03/04/07/09/11 的严格默认真实部分证据；兼容分支和严格分支在 Linux X11 0.17 的两种工作方式均有真实实测，而非模拟颜色变化。
- 保留主 smoke 失败状态。AUTO 全量复验仍需真实 0.15/0.16、macOS/Windows GUI、Wayland、外部只读或身份冲突、跨实例、后台托盘/登录/退出/卸载等边界；Doctor 缺失导入报告、后续完整 Profiles/备份/导入导出、全部 85 旧完整验收、辅助技术、安装后离线及签名等仍缺。**新增 38 个完整验收均 Not run**；PR #4 保持 Draft，不自动合并或发布。

## v1.3 R3 远端实际 CI 与 R4 待验证项（2026-12-31 UTC）

远端 [Draft 功能 PR #4](https://github.com/dev2019zheng/alacritty-config-ui/pull/4) R3 head 59697aa508d58b8d8d7a54b730d363c8b9573571。独立规范 [PR #3](https://github.com/dev2019zheng/alacritty-config-ui/pull/3)（已批准 head dc19b47）已确认 merged；仅文档合并，不能视为功能 PR 合并或此新版本发布。

### R3 常规 CI 与真实 Native 部分通过

- [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995705) 截至 10:13 UTC 后四个 job 已完成且全部成功的实际状态：[macOS verify](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995705/job/163920239381) 全部成功，9 组前端回归（新增真实 Numeric React/Store 竞态）/typecheck/build、Rustfmt 与严格 Clippy、77 Pass / 0 Fail / 2 ignored，native-core 46 单测 + 3 集成 Pass（含 174/174 主题）；[macOS package](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995705/job/163921570923) 成功，[Windows](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995705/job/163921570946) 70 Pass / 0 Fail / 2 ignored，NSIS/MSI/portable 包构建并上传成功；[Linux](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995705/job/163921570835) 78 Pass / 0 Fail / 2 ignored，AppImage/deb/tar.gz 构建与上传成功。R3 常规 CI 全绿。 三平台 package/原生单测与 GUI 真机、签名/卸载必须分开记录。测试互有重叠，不能相加当 123 项验收。
- [真实 Linux GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995659/job/163920239255) 日志确认生产 Tauri 可见首次邀请/Help、五步引导无文件变动、真实 theme preview/copy/save/reload 与 import/preset 文件 hashes、真实 Alacritty 0.17 global socket 只读 IPC/缺失绑定/运行差异、默认 Manual 与应用外壳明暗独立均再次通过。实际私有 XDG Settings Portal 10 次真实系统转换逐次验证同一既存 Alacritty PID 与准确窗口、global 和 exact-window 只读 IPC、active/slot 精确 bytes、Root SHA256/身份/权限不变、显式授权仅 mtime 通知；R2 已通过的后续非活动槽/暂停恢复/dirty+Discard/恢复原 import 后禁用均再次执行并通过前置断言，才进入 Profiles。
- R3 确认此前第二次真字体输入失败已修复：真实 profile_workflow 前置 Work 独立 Profile 登记、同 inode 硬链接别名拒绝、实际字体输入、dirty switch Cancel/Discard/Save、两个实际根的源文件哈希隔离全部通过。此前第二次输入目标20现在正确激活 Save，保存后 Work TOML 实际字号20，继承 env 源和 Default 未变。此为 PRF02/06/07 的场景实测证据，仍非所有平台/完整边界通过。
- 真实 profile_launch_workflow 完成两条：Default 原生发现，无强制 --config-file 参数，实际独立 Alacritty 进程通过准确窗口/全局只读 IPC 确认标题与字号13；Work 自定义 root 使用精确审核的实际 argv、显式 cwd/合成 sleep 子进程与 env marker（值不显示在审核 UI、未放入 argv），实际真实窗口标题/字号20。先 Cancel dirty Launch 保持草稿与磁盘不变，再 Launch saved 使用已保存20而编辑器保留未保存23，直到明确 Discard 回20；Work/Default 源和继承 env 文件哈希保持。此为 PRF08/09/10 的隔离 Linux 0.17 部分证据，未证实 Save-and-launch、其他平台/旧版本、所有异常或无文件 Default 的真实启动。

### R3 实际失败及 R4 行动（待验证）

- R3 真实 Linux smoke **整体仍 Fail**：上述 8 条 PASS 均出现在同一日志；随后 doctor_workflow 完成真实扫描显示诊断/来源，但 tests/native-smoke/v13_smoke.py:441 点击首个 doctor-fix-preview 时 WebDriver POST 返回 HTTP400 element not interactable。 [诊断归档](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52944995659/artifacts/18320793997) 显示已完成的 scan、未出现过期提示、相关诊断的 details disclosure 折叠且预览按钮未展开。此时尚未执行修复预览/取消、草稿/显式 Save、外部编辑过期保护、后续 Doctor 缺失导入、配置副本/共享覆盖/portable 包/Default 生命周期等真实步骤。不得将“到达 Doctor 扫描”写成 Doctor 修复或全部 Profiles 验收通过。
- 已通过实际诊断定位：WebKit 对折叠的 details 子元素仍返回可见尺寸，原 harness 仅靠 rect/style 判断而跳过实际 summary 点击；真实用户也缺乏明显折叠箭头（默认 marker 被 CSS flex 隐藏）。下一轮由生产 Doctor 折叠提示/焦点补齐（模块提交 1186937，前端 tsc/样式测试通过）及验证 harness 明确检查 details.open，保留真实 summary 与按钮点击、真实 DOM/草稿/文件哈希断言，不用 JS click 或改成直接 invoke 绕过用户交互。R3 私有 Portal 在 bus 停止后 runtime/doc FUSE 断开产生次级清理异常（Errno103），R4 计划先复核私有 runtime 的 fuse.portal 挂载归属再按目标卸载、确认不存在后才停止私有 bus，禁止 sudo 或宿主文件操作；及独立严格默认原生 smoke：真实完整 Alacritty 进程一次重启后 ≥10 次真实系统切换、Root bytes/身份/权限/mtime 不变；均不是本轮通过证据。
- R4 待集成并复测真实全部 Doctor/Profiles/save/导入导出/异常、默认严格模式及兼容分支的完整 smoke。macOS/Windows GUI、Wayland、0.15/0.16 实际 OS/终端、辅助技术、登录/托盘/卸载、稳定发布签名等完整验收仍有缺口。原有 85 项完整状态不变，新增 **38 个完整验收全部 Not run**，保持 Draft，不擅自合并发布。

## v1.3 R2 远端实际 CI 结果与 R3 修复（2026-12-31 UTC）

远端 [Draft PR #4](https://github.com/dev2019zheng/alacritty-config-ui/pull/4) R2 head `9defc97158d16277d1775a6b665e9e315112d792`；下述为该精确提交真实证据，不是尚未发布的 R3 修复结果。

### 已通过的部分实际证据

- [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52942628972) **成功**。 [macOS](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52942628972/job/163912366134) 77 Pass / 0 Fail / 2 ignored（原 Doctor 规范路径/实际身份的 macOS 断言已通过），前端 typecheck/build/8 组测试与严格 Clippy 通过；native-core 46 单测 + 3 集成均 Pass，174/174 真实 bundled theme 文件往返与源保持；[Linux](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52942628972/job/163913732558) 78 Pass / 0 Fail / 2 ignored；[Windows](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52942628972/job/163913732589) 70 Pass / 0 Fail / 2 ignored。macOS、Linux、Windows 三个平台 package jobs 均实际构建成功。各平台测试数不同是适用/门控测试集合不同，不能相加为验收 ID 数；包构建不是签名、公证、安装后/卸载行为或 GUI 实机验收。
- [Linux 原生 GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52942628986/job/163912366527) 真正生产 Tauri、v1.2 主要真实 GUI/保存/IPC 回归以及 Manual 默认流程通过。明确用户 opt-in 的 Root mtime-only 兼容分支，实际隔离 GTK XDG Settings Portal 连续 Light↔Dark 10 轮：同一个 Alacritty 0.17.0 进程 PID、实际选定窗口 ID 均未替换/重启；每轮真实 global 和 exact-window 只读 IPC 均报告对应颜色/受管 import，active 精确等于目标 slot 文件；Root SHA256/实际文件 inode/权限不变，实际仅 mtime 通知，槽、原始 preset/import 均不变。同值事件无重复写入/通知。**这是首轮旧窗口热重载缺陷的实际兼容分支复验证据**，不是仅显示了系统状态或磁盘配色；严格默认首次完整进程重启分支及其他平台/版本仍待验。
- 同一实际运行随后通过非活动槽保存时 active/Root 不变、Pause 时系统变化不写、Resume 应用最新系统色、dirty 字体草稿导致自动事件暂停且草稿不丢、Discard 后真实原窗口恢复最新色，以及 Disable/Restore original：原 import 顺序、其他数据/comment 和原件哈希保留，真实终端回原配色，关闭后系统事件不再写入。AUTO02/03/04/07/09 获具体部分原生证据，完整各行仍 Not run。

### R2 实际失败及 R3 行动

- 同一个 Linux 原生 smoke **整体失败**，位置在上述 Auto 流程全部完成后才进入的 `profile_workflow`：Work 独立 Profile 的登记、同 inode 硬链接别名拒绝、第一次字体编辑、dirty switch 的 Cancel/Discard、Default 与 Work 原文件哈希不变，重新选择 Work 正确显示原字号 18 均已到达/通过前置断言。第二次字体输入目标 20 未激活 Save，等待 “second font draft” 超时。 [诊断归档](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52942628986/artifacts/18321625114) 的真实窗口截图/DOM 记录显示原始输入为 `018`、滑块仍为 18、状态 Saved。
- 已定位待修的交互竞态：异步 editor activity gate 在首次输入/清理与 native acknowledgement 之间临时禁用 Numeric，旧 props 反写输入，随后键入的字符或整份草稿被拒绝/覆盖。须修真正输入/写者协调，不允许放宽 smoke、改为直接调用 store/invoke 或跳过第二次实际输入。保留原输入缓冲/事件顺序，确保目标 Profile/代际有效、失败/过期事件不串写，回退草稿保护仍生效；测试连续与慢速真实键入、快速切换/过期确认、其余数字控件、防止外部颜色事件覆盖。
- R3 尚待集成实际测试、最新 head 独立常规 CI 与完整真实 Linux smoke 复验，继续验证其后的 Profiles Save/Launch（实际 Default 与 Work 进程）、Doctor、独立/共享副本及 portable 导入导出等此前未到达的分支。因 R2 后半段失败，不能将先前成功段推断为整套通过；尤其严格模式、macOS/Windows GUI、Wayland、0.15/0.16 实际终端、后台启动/卸载、无障碍等完整门槛仍缺。保留原 85 项完整状态与新增 38 项 **Not run**，PR #4 继续 Draft，不合并/发布。

### R3 本地修复与复测（源码集成 3adb1a1）

- 修复真实键入竞态：在等待 native editor gate 时不禁用设置输入，保留焦点和原始文本；显示仅用于呈现的待处理意图，得到 native acknowledgement 后按顺序应用到最新已核验配置，再允许保存。Save、跨档案切换、重载等实际事务在 gate 等待期间保持阻止；代际变化不串写。Numeric 不再使用过期 props 覆盖正在输入的值；相同根重新打开/丢弃时按会话代际重新挂载。Profile 工具栏保持可见的名称、准确路径 title 与可访问标签。
- 新增 pinned dev-only React renderer 的实际 Numeric 组件及 Zustand Store 回归：延迟 gate 期间连续真实组件输入事件 2→20、不禁用输入/不提前写 native、切换阻止、blur 不还原旧值；获 ack 后保留先到的 watcher 配色，正确保存 Work 而 Default 不变，快速改回原值不 dirty。真实 GUI 烟测仍通过 WebDriver 输入、断言原始值/滑块/有效/可用/Save/实际独立文件；不直接注入 store、更不跳过失败场景。附加可见 Profile 标签断言，增补 raw/model/caret/focus 失败诊断。
- 本地 `npm run typecheck`、`npm test` **9 组**、`npm run build`、Rustfmt/严格 Clippy 均通过；实际 Tauri-linked native 77 Pass/0 Fail/2 Ignored/1 Filtered（沙箱 AF_UNIX，远端仍完整执行）；native-core 46+3 Pass（174/174 实际主题）；Python 烟测语法通过。该本地轮次当时尚待远端；实际 R3 CI 已登记于本页首节。新增 38 项完整验收仍 Not run，不将 R2 部分证据与 R3 本地检查混成完整通过。

## v1.3 首轮实际 PR CI 失败及修复范围变更（2026-12-31 UTC）

- 远端功能 head `90f69e4de3681702ffd95aa705303bb1cb822851`。 [macOS 常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52928602064/job/163865626842) 前端、fmt/严格 Clippy 均成功；Rust 结果 72 Pass、1 Fail、2 ignored。失败为 Doctor provenance 的路径别名断言（macOS `/var` 与 `/private/var` 对应同一实际位置）；不得跳过测试或把该次原生测试标成全绿。三平台打包因 verify 失败尚未取得该 head 的通过证据。
- [真实 Linux GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52928602085/job/163865626863) 已运行真实生产 Tauri、原 v1.2 主要 GUI/保存与实际 Alacritty IPC 回归以及手动模式；真实 XDG Settings Portal、应用显示的系统状态与 managed active 文件实际变为 Light。然而首个自动切换后，在启用前已运行的 Alacritty 窗口没有读到新颜色，等待超时；后续 10 轮真实切换/其他场景未完成。 [诊断归档](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52928602085/artifacts/18314204612)。这不是模拟测试失败或环境猜测，必须修复实际用户行为，不得仅放宽断言/改成新启动窗口。
- 上游代码核实：[0.15.1 monitor](https://github.com/alacritty/alacritty/blob/v0.15.1/alacritty/src/config/monitor.rs)、[0.16.1 monitor](https://github.com/alacritty/alacritty/blob/v0.16.1/alacritty/src/config/monitor.rs)、[0.17.0 monitor](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/config/monitor.rs#L156-L162) 及 [0.17.0 reload handler](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/event.rs#L315-L339) 的 watcher import 路径集合重建判断与预期相反。首次改变 import 图时旧进程可能继续盯旧文件，解释了 CI 的 disk/Portal 成功但终端未重载。默认严格模式保留只写 active，提示首次启用后完整重启受影响 Alacritty 进程一次；产品负责人于 **09:43 UTC** 另明确批准可选（默认关）Root mtime-only 兼容通知：每个唯一可写 root 单独确认，真实 active 改变、live reload true 及身份/哈希/权限/写者守卫通过后，安全句柄仅变更 mtime；不修改 Root bytes、文件身份、权限，不做写 IPC/自动进程操作，不等同终端确认。详见 [PRD §10.3.2](PRD.md) 与 [设计合同 §8.4](DESIGN_SYSTEM.md)。
- R2 修复及待复验：Doctor macOS 用实际文件路径身份验证；严格模式一次完整重启终端进程后 ≥10 真实 OS 转换；兼容 opt-in 在启用前已运行的实际进程/准确窗口无需额外重启，≥10 真实转换，逐次检查 active、Portal、Root SHA/文件身份/权限/mtime、无变化事件不触碰；无信号、dirty、权限/身份冲突、live reload off、通知失败和撤销均有明确降级。0.17 Unix 使用准确已选窗口的只读查询/实际观察，不用全局或其他窗口状态代替；0.15.1 无 get-config 用真实观察。其余平台与真正首次失败的情形必须实际重跑。**本段记录批准及待测要求，非修复通过证据；新增全 38 项仍 Not run。** 原有 85 项完整状态不变。

### R2 本地集成验证（2026-12-31 UTC · 源码 38a7432）

- 产品负责人 09:43 UTC 选择允许可选 Root mtime-only 通知，保持默认关闭/逐 Profile 明确授权。Doctor 规范路径修复加入两个真实目录别名回归；受管 active 原子替换后核验最终文件句柄，只有兼容授权、live reload 开启且实际 active 变化后通知 Root；前后核验哈希/设备 inode 或 Windows 文件身份/权限，既有内容不重写。
- 实际 Linux Tauri GTK/WebKit 链接的 `cargo test --locked --offline --all-targets --all-features -- --skip explicit_socket_read`：**77 Pass / 0 Fail / 2 Ignored / 1 Filtered**（本地 AF_UNIX 被沙箱拒绝，远端仍执行完整测试）。Doctor 11 项、Auto model 5 项实际 fixture 测试均通过，包括未授权或重复事件不修改 Root mtime、授权后身份/权限/原始字节不变。前端 typecheck/build、8 组 npm test、Rustfmt 与严格 Clippy 通过。独立 native-core 46 单测+3 集成重复通过（174/174 实际内置主题往返且源文件不变）。
- 原生 CI harness 已增强，明确启用兼容 opt-in，要求同一真实 Alacritty 进程和实际窗口的连续 ≥10 次 Portal→active→只读 IPC 切换，记录原件 SHA/文件身份/权限与 mtime，并验证无变化、非活动槽、暂停、dirty 不通知；修正后续 Profiles 实际 0.17 JSON title / 精确窗口 ID 及隐私验收。Python/CLI/DOM 断言语法、隔离 fixture 检查通过。实际 Linux GUI/IPC 重跑以及 macOS、Windows 包/GUI、Wayland、严格模式一次重启后真实十次切换仍待核验。不能以本地单测替代真实验收。
- 原 123 项完整状态保留；新增 38 项尚未完整验收，均 Not run；PR #4 保持 Draft，不自动合并或发布。

## v1.3 首轮本地实现与部分验证（本地集成源码 f18492a，2026-12-31 UTC）

D13 文档远端 head `dc19b47de86938575030ddaf5ba2a34058e268bb` 为产品已批准、文档独立 PR 已确认 merged 的基线；此代码工作树从该提交推进。下面分项证据对应各阶段的实际源码/命令，测试相互重叠，不得简单相加为 123 项验收通过。集成当前记录点为 `10697925ee1e45ec44fbaa984c9cb934b7e90c2d`（其后继续合入修复并复测，未在这份记录预填最终头的结果）。


**最终本地集成验证（源码 commit `f18492a`，同一生产树；仅随后文档更新）：**
- 实际 Debian GTK/WebKit/GLib、Tauri 2 和托盘运行库编译、链接成功。 `npm run typecheck`、`npm run build`、`npm test`（8 组，含共享写者锁/旧事件/复制救援；Profiles 最近记录有界且 Default 始终固定）、`cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets --all-features -- -D warnings` 均通过。
- `cargo test --locked --offline --all-targets --all-features -- --skip explicit_socket_read`：73 Pass、0 Fail、2 Ignored、1 Filtered（本地 AF_UNIX socket 创建被沙箱拒绝，绝不计为通过）；两个 ignored 均另行使用明确授权的真实测试二进制执行。三版本 0.15.1/0.16.1/0.17.0 actual CLI migration（1 项覆盖 3 个 binary）、三个实际版本/能力探测分别通过。合成原配置哈希保持不变，不启动配置内命令。
- `cargo test --locked --offline --manifest-path tests/native-core/Cargo.toml`：46 单测 + 3 集成 Pass，174/174 真实内置主题文件往返、原件保持。该集合与 73 项存在重叠，不加总为验收项目。
- Python 原生测试 harness 语法通过。实际 Xvfb 启动因 AF_UNIX 被拒绝，该本地轮次 GUI/IPC、真实 OS 配色信号、后台启动/退出/卸载、Mac/Windows GUI/Wayland 均未完成；随后独立代码 Draft PR 的第一轮真实 CI 结果已记录在本页首节。不得以本地链接/单测宣布 123 项全部通过。
- 新增 38 项完整验收仍 Not run（可见下方逐项登记），待真实证据逐项更新。未合并或发布。

| 阶段 | 源码提交与真实部分证据 | 仍待验证 |
|---|---|---|
| **S13** | 原模块 `3644769`、`437ecaa`、`3012835`；集成 `7804922`、`68e5934`、`cae82f2`。独立 `cargo test --locked --manifest-path tests/native-core/Cargo.toml` 阶段结果 46 单测 + 3 集成（174/174 bundled theme 真正规范文件写回/重读、原件保留，图递归=5、身份/修订/写者协同）。 | 最新集成 head 的重新测试、真实 Tauri 并发与平台文件权限。 |
| DC-B / UI-D | 原模块 `15149fb`、`58eccd8`、`5204a07`；集成 `3672704`、`4f3febc`、`a2b8ac6`。独立 Rust core harness 中 Doctor 9 项通过；默认 ignored 的 `actual_cli_migration` 显式以真实 0.15.1/0.16.1/0.17.0 CLI 执行三版本迁移（`ALACRITTY_MIGRATION_TEST_BINARIES` 指定可执行路径），包含 YAML/TOML nested/重复导入、Unicode、原件字节及合成命令 marker 未执行。规则覆盖有限、不等同完整 schema 验证；0.16 Debian 构建对 1.1 支持有依赖差异，保守警告不假定 CLI 必失败。 | 真实 UI 扫描/修复/迁移、最新整仓命令与异常、全平台。 |
| PF-B / UI-P | 原模块 `7331202`、`5a48249`、`1bc117f`、`16601cb`、`de6210f`；集成 `dd6e04e`、`2102d56`、`994fc8e`、`e152931`、`7dc57ff`。隔离 shim/core harness 6 测试：原生 XDG 前缀优先与 .yml、保留 Default 和损坏 manifest、图副本/重复引用/注释、碰撞/遍历防护、切换 root 绑定保护、启动参数验证；env 走进程环境不进明文 argv。 | shim 不是真实 Tauri 原生命令/文件选择器/进程；三版本默认内置值映射仅已建模子集，真正三平台 Default/自定义终端与 cwd/env 验证待执行。 |
| AT-B / UI-A | 集成 `a0c955c`、`ea820f1`、`49c7a2b`、`8a1f676`、`6371fb3`、`5b23029`；原登录修复 `296c7f3`、`10dd63a`、`fa84ea1`。Rust 隔离 core fixture 3 项：真实文件 10 轮颜色切换、去重、原样恢复 import/原件，拒绝不安全 root/mixed，非活动槽修改及外部冲突。平台实现使用 macOS AppKit effectiveAppearance、Windows AppsUseLightTheme、Linux 真实 portal Read 和 SettingsChanged；启动项采用 Windows/Linux 自有当前用户/转义路径（macOS 固定 autostart 2.5.1）；Tauri tray 仍独立许可。 | 真实 OS 十轮切换/活动终端 IPC、后台托盘、登录/撤回、恢复与卸载需实际目标系统。fixture 模拟系统 mode，不能算 AUTO04/11 原生通过。 |
| X13 前端 / 集成 | `a4871a8`、`f391c57`、`0ff469c`、`0df59e1`、`0313793` 等；实际 `npm run typecheck`、`npm test` 共 8 测试脚本（26 Token 对比度、原主题/颜色/设置/运行对比/五步引导及偏好；新增 busy gate、stale generation、失败切换与独立草稿）、`npm run build` 通过。真实 Linux GTK/WebKit/Alacritty 开发库已准备，登录 helper 引入前的集成 `cargo check --locked` 成功；此为 compile/check，不是 native GUI；最新代码的真实链接/Clippy/测试等待复测。 | 当前集成源码生产 UI、全部异常、最新 native 编译/链接测试及 OS 矩阵。 |
| V13 CI | 原 smoke 扩展 `8c504b7`、`26bc7c8`，集成 `c0384b4`、`1994265`、`1069792`；Python/WebDriver 流程增加真实 Profile 启动及保存草稿、Doctor 修复、私有真实 XDG portal 的直接读值与 Alacritty IPC。详见 [native smoke](../tests/native-smoke/README.md)；此处仅原开发阶段，实际首轮 CI 见本页首节。 | 必须在支持 X11 + Unix socket 的 CI runner 复验失败；macOS/Windows 真机、Wayland、卸载/登录、签名和剩余完整验收均未运行。 |

**环境与边界**：本地 Debian 13 Linux x86_64、Rust 1.101、真实 GTK 3.24.49、GLib 2.84.4、WebKit/JSC 2.54.3、D-Bus 1.16.6、ayatana-appindicator3；官方签名 Debian 软件包解包至私有 sysroot，实际 ABI 链接/加载成功。Alacritty 0.15.1 官方包 `--version` 和隔离 `migrate --dry-run` 正常、SHA256 原件不变。实际 Xvfb 21.1.16 启动失败 Cannot establish any listening sockets; Python AF_UNIX socket 创建即 EPERM。没有绕过限制，没有真实 GUI/IPC 本地通过证据。CI 必须使用隔离 HOME/XDG、真实 XDG desktop portal + GTK 后端，以 `gsettings` 切换 `prefer-dark/prefer-light` 并检查 `Settings.Read` 真实返回 1/2；无信号不能伪造，Wayland 另验。桌面启动项普通撤销、托盘可用性、安装后系统登录与卸载清理都未完成：尤其 NSIS/MSI/deb、AppImage、DMG 和便携包手动删除无法预先承诺清理；建议卸载前显式关闭登录启动。不得将历史 v1.2 上游发布或浏览器评审当作 v1.3 发布。

## v1.2 最终 R4 与发布结果（2026-12-31 UTC）

- R4 head `392e97b1d915bbb484b15eea4c90b7c6ed43b744`，tree `a31bf37abe87658d39c098983a4e2d4dbedf4045`；[常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52892257790) 成功（npm ci/typecheck/build、7 组前端测试、26 对比度检查、Rustfmt/严格 Clippy、macOS/Linux 各 45 native Pass/1 ignored，Windows 41 Pass/1 ignored、41 核心测试 Pass、174/174 主题回写及源哈希，以及 macOS/Windows/Linux package smoke）。[原生 Linux GUI/IPC](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52892257727/job/163746863761) 成功：首次邀请、可选五步引导无写入、实际主题选择 Save、复制/保存/重载、真实导入与 preset hash、Alacritty 0.17 Unix 全局 socket 实际只读 IPC（运行字号与草稿不同、未报告键鼠字段，原配置不变）。[诊断产物](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52892257727/artifacts/18299547705)。
- 上游 PR #2 于 03:39 UTC 合并 `b7fd7d3cb593bb32f0f8475f2145edd0cec0bb07`，与测试 head 无源码差异；[master CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52895406496)、[master publish](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52895406500) 成功，[rolling prerelease](https://github.com/dev2019zheng/alacritty-config-ui/releases/tag/master-latest)（不是稳定发布，macOS arm64 未签名，版本号仍 0.2.2）。发布不等于 85 项全部 Pass；旧表中的部分证据和 Blocked 含义保持不变。
- v1.3 [PRD](PRD.md) 已于 07:50 UTC 获全部批准；D13 文档独立 [PR #3](https://github.com/dev2019zheng/alacritty-config-ui/pull/3) head dc19b47，代码分支实现/集成中。38 项新增完整验收标 Not run，原型及部分本地证据均不计作 native Full Pass。

## 已实际取得的历史证据

- **L（实际构建及编译）**：`npm ci`、`npm run typecheck`、`npm test`、`npm run build`。用真实 Debian GTK/WebKit 开发包解包到私有工作区、真实运行库链接，`cargo check --locked`、`cargo clippy --locked --all-targets --all-features -- -D warnings`、`cargo fmt --all -- --check` 均通过；未修改系统安装。真实 Tauri 原生测试代码成功编译、链接、执行；`cargo build --locked --features tauri/custom-protocol` 成功构建 Linux ELF（动态库解析无缺失），启动失败 Failed to initialize GTK（云端无图形显示）。此为实际带嵌入前端的 debug binary，不是已打包 release。
- **N（实际 Tauri 链接 Rust 单测）**：`cargo test --locked --all-targets --all-features` 41 Pass、1 Fail（UnixListener::bind 沙箱 EPERM）、1 ignored（需显式指定真实二进制）；`-- --skip explicit_socket_read` 41 Pass、0 Fail、1 ignored、1 filtered。3 个实际安装版本另以 ignored 测试明确传路径/版本，各通过。沙箱限制没有绕开。
- **C（真实临时配置核心测试）**：`cargo test --locked --manifest-path tests/native-core/Cargo.toml` 37 Pass（35 核心单测 + 2 目录/全主题测试）；四源真实目录分类、同名精确路径与坏文件恢复，174/174 内置主题实际阶段化、Save、重读；0 诊断、0 失败、原始预设字节不变。核心 Clippy 无警告。该测试重复覆盖 N 的核心模块，不叠加成独立验收项。
- **A（真实 Alacritty CLI）**：0.15.1、0.16.1、0.17.0 实际二进制版本探测/能力检查均通过；`check_alacritty_parser` 示例对三个版本实际执行 `migrate --dry-run`，editor 生成的临时 TOML 被解析且文件字节不变。0.17 单独多行 inline TOML 1.1/导入 fixture parser 通过。不是实际终端启动、有效配置或运行 IPC 验收。
- **F（前端回归）**：`npm test`包含 Token (24 项)、主题/配色、F2 数值/字体/绑定规则、草稿/失败恢复/直接保存、IPC 对比、设计原型；通过。
- **B（实际 React 开发入口 Chromium）**：开发示例数据，明确不写真实文件。实测六页导航、主题 Save 启用/取消/确认、HEX 非法阻止保存/合法实时预览、跨页透明度、保存后禁用、明暗切换不激活保存；独立浏览器窗口同步主题/透明度、关闭保持草稿；实际 5 步引导走完仍为 Saved。
- **D（真实 Driver.js React fixture）**：首次邀请、1/5–5/5、Back、Done、Skip、关闭、Escape、遮罩退出、重开、焦点恢复、切页回原位置、偏好重载、折叠预览备用锚点通过；未触发 fixture 写入。

- **R1（第一次实际 GitHub PR CI，2026-12-30）**： [PR #2](https://github.com/dev2019zheng/alacritty-config-ui/pull/2) 初始 head `355b7fae908077a17491e14873bb03b6d6e36b5a`。[常规 CI / macOS verify](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52784009964/job/163398076206) 的 npm 安装、版本检查、typecheck、前端回归、build 和 Rust fmt 均通过；Clippy 因 `runtime.rs:378` macOS 条件编译后 `unused_mut`（`-D warnings`）失败，后续 cargo test 和三平台 package smoke 跳过。[Linux GUI smoke](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52784010073/job/163398100395) 成功构建实际 production Tauri release binary，真实窗口载入隔离配置与全部 174 预设；五步引导完成且文件哈希/草稿不变，选择主题即启用 Save。随后旧断言直接比较容器 `innerText` 失败，下载的诊断 `page.txt` 显示 `Theme not saved`（具体瞬时差异未记录）；真实复制/保存、重载、Alacritty IPC 未执行。以上是部分证据，不能视为整项 Pass。
- **R2（修复轮）**：修正 macOS socket 目录迭代，保持各平台扫描规则和 `-D warnings`；Linux 烟测从精确状态 label 的 `textContent.trim()` 与 Save 状态联合轮询，超时输出实际 DOM/窗口信息，保留全部哈希、直接保存、重载、真实 IPC 检查；补充首次邀请与 Guide 入口可见性、邀请消失的检查。实现 PRD 的上次页面偏好（过滤非法值，仅用户主动导航、非导览临时路由；不恢复草稿），独立预览的双语等待状态、文档语言和标题（原生标题权限仅限 `terminal-preview`），以及亮色主题卡悬停小字使用既有 secondary token。修复轮 `npm ci --cache /tmp/alacritty-npm-cache`、`npm run typecheck`、`npm test`（7 组，26 项对比度检查、页面偏好回归）、`npm run build` 均通过；Python smoke AST/CLI 和状态轮询正反例、Rustfmt、提取的真实 socket 目录构造在 Linux/模拟 macOS cfg 的严格 Clippy 与目录规则专项验证通过。当前工作环境缺失原生依赖/图形后端与完整 Chromium 可执行文件，未重跑真实 GUI 或 macOS Tauri crate；真实重启、预览窗口标题、悬停视觉仍待原生检查。修复提交 `dd635066f43a1d377e58f7564f7d5643f01a4ade` 在 [macOS CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52889879784/job/163739032816) 的 npm 全套、Rust fmt 和严格 Clippy 均通过；Rust 单测试 38 Pass、4 Fail、1 Ignored，四个失败均是 `/var/...` 与规范化后的 `/private/var/...` 路径比较（同一物理文件），其中实际 socket 测试通过，后续核心/打包 job 跳过。[Linux 原生 smoke](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52889879820/job/163739033119) 实际生产构建、首次内联邀请与 Guide 标签可见、五步导览无文件变动、选择主题立即启用 Save 与精确状态、确认复制及真实保存均已执行；但是保存后 root import 由 `base.toml, extra.toml` 错变成 `themes/custom/ci-native-theme.toml, extra.toml`，保留 Base 的断言失败。这是实际数据保留缺陷（混合 font + cursor 的 Base 被误判为主题），不是测试误报；后续哈希/Reload/IPC 未跑。修复必须阻止丢失导入，而不是放宽测试。

- **R3（数据保留修复轮）**：只有独立的外观配置文件 (window/font/colors，排除 Base 专属字段和其他顶层设置/嵌套导入) 才能成为可替换主题；明确命名的 Base、其他混合文件、未知配置与嵌套导入继续参与真实合并，新增主题保持非目标 import 顺序。再次选择时复核旧角色，目录发现时混合文件给出配置管理诊断而不是可点击的危险主题。4 个 macOS 路径断言使用实际存在的 canonical 文件/目录，新增真实 Unix symlink 路径身份回归。`cargo test --locked --manifest-path tests/native-core/Cargo.toml` 41/41（38 单测 + 3 集成），覆盖复现的混合 Base/extra 两次真实 Save → Reload、未知字段/嵌套 import、原文件字节、真实 alias，174/174 bundled 复制/保存/重读；`cargo clippy --locked --manifest-path tests/native-core/Cargo.toml --all-targets --all-features -- -D warnings` 及 Rustfmt 均通过。Linux smoke 保持全部 import/哈希和真实 IPC 断言，进一步等待 Reload 可用、Current 标记及无错误，IPC 字号比较精确值；Python AST/CLI、状态门控专项通过。R3 提交 `6a2670726073eaa4c7cb01b3ef775ec4053451ea` 的 [常规 CI](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52890937374) **通过**：macOS verify 前端、fmt、严格 Clippy、45 个 Rust tests（1 ignored）及 41 个 core tests；macOS、Windows、Linux 三平台 package smoke 全绿（Windows/Linux 目标平台 native 回归及三个包构建/检查/上传通过）。这些是 CI 包验证，而不是签名/公证或所有平台 GUI 全验收。[实际 Linux smoke](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52890937372/job/163742496114) 确认首次邀请和五步导览、主题试览/实际复制/Save/Reload、全部非目标 import/preset 文件哈希通过；旧 Base 丢失缺陷在原生 fixture 中未复现。随后独立 Alacritty 进程在创建 socket 前退出；[诊断归档](https://github.com/dev2019zheng/alacritty-config-ui/actions/runs/52890937372/artifacts/18300056025) 中 `alacritty.log` 明确报告 `Library libxkbcommon-x11.so could not be loaded.`，故真实 IPC 未执行；此为 runner 运行依赖问题而非已经测得的编辑器 IPC 功能失败。

- **R4（真实 IPC runner 依赖）**：补充 Ubuntu 24.04 上的 `libxkbcommon-x11-0` 与 `libxkbcommon-x11-dev`，编译前用 `ctypes.CDLL` 验证 versioned/unversioned 动态库可加载，保留此前所有真实 GUI/导入/哈希/IPC 断言。此修复仅调整 PR 专用 CI 与测试诊断；不重写已通过的编辑器逻辑，不把缺失库视作软件功能 Pass。新增早期 Alacritty 退出码与隔离日志最后 8192 bytes 的诊断，已用上轮真实失败日志和正反例验证；workflow YAML/只读权限、Python AST 和 CLI 入口通过。最终 R4 head 的两个工作流之后已成功，结果详见本页首节。

## 当前阻塞与下一步

上游 v1.3 已合并、R6 精确 head 的常规 CI 与实际 Linux X11 0.17 主/strict smoke 已通过，master CI/rolling 发布完成；见顶部与 R6 证据。macOS/Windows GUI、Wayland、旧版真实 OS 切换、800×600/DPI、辅助技术、性能、离线安装、托盘/真实登录/启用登录后卸载、权限/并发/失败矩阵及签名/公证仍需实际验收。D14 文档先行，P0→P1→P2，独立 Q13/Q14 延续真实验收；不自动合并或发布。

## 完整验收状态

下表逐项登记部分可复查证据；Pass 表示该项定义的实际 fixture 已通过（不延伸到其他平台或 GUI）；Blocked 表示完整验收需要目前不可用的实际桌面、IPC 或多平台 CI，Not run 表示完整测试本轮尚未执行。部分验证通过不替代 Full Pass。

| ID | 功能 | 本轮部分证据及未覆盖项 | 完整验收 |
|---|---|---|---|
| G01 | 默认 TOML 探测 | N 默认路径 Unix/Windows、TOML/YAML 优先级；R1 真实 Linux 隔离启动并读取根配置，其他实际用户环境未验收。 | Blocked |
| G02 | Open Config | N 单文件/复杂导入读取；原生文件选择器、取消和权限错误未验收。 | Blocked |
| G03 | Reload | N 真实临时文件重读；F 草稿失败恢复，实际窗口重载未验收。 | Blocked |
| G04 | Save | N/C 显式保存和实际文件回读、F 失败重试、B 模拟选择后直接保存；Tauri 前端调用与实际重启未验收。 | Blocked |
| G05 | 文件安全 | N/C 原隔离 fixture 通过；R2 原生混合 Base 在主题保存后丢失直接导入；R3 精确 fixture、第二次切换/重读、未知/嵌套导入 core 测试及原生 Linux 混合 Base/extra 保存重载、非目标文件哈希均通过；仍需其余完整原生场景，不把单一 smoke 当全覆盖；跨平台权限另见 G07。 | Blocked |
| G06 | 未保存保护 | F save/retry/revert、B 页面草稿；原生关闭窗口与取消保护未验收。 | Blocked |
| G07 | 外部变更/恢复 | N/C 外部冲突、备份恢复、文件写权限 fixture；真实磁盘满和事务故障未验收。 | Blocked |
| G08 | 草稿一致性 | F 即时草稿与串行 native draft、B 跨页联动、R2 页面偏好白名单/导览排除回归；真实页面恢复、输入竞态/性能仍待验证。 | Blocked |
| G09 | 应用主题 Light/Dark | F 24 项 Token 对比、B 明暗切换保持保存禁用；原生重启偏好与所有弹层未验收。 | Blocked |
| G10 | UI 语言 | F 双语组件、B 中英文/暗亮偏好；R2 独立预览等待文本/标题与文档语言同步实现，真实 native 标题及全页原生重启未验收。 | Blocked |
| T01 | 主题目录 | C 174 个实际子模块文件均加载，四来源同名 path 分类及坏/空恢复测试通过；R1 原生 Linux 目录加载 174 个主题，其他来源原生 UI 未验收。 | Blocked |
| T02 | 搜索和过滤 | F 主题搜索/筛选组件，设计原型回归；实际 174 项原生搜索性能未验收。 | Blocked |
| T03 | 真实缩略图和 Current | F 颜色样例、精确路径、部分字段继承；C 174 个实际主题读取；全部原生缩略图视觉未验收。 | Blocked |
| T04 | 选择与预览 | B 选中→Save 可用、取消无写入；N/C 阶段化；R1/R2 原生选择主题即启用 Save，R2 精确待保存状态与确认复制之前文件哈希不变；R3 修复后真实 Linux 主题切换、保存/重载与文件哈希通过，其他原生场景待验收。 | Blocked |
| T05 | 复制预设 | C 174/174 预设复制→Save→重读且原件字节不变，N 放弃副本/冲突；R3 Linux 原生副本保存、源 preset 和额外导入哈希、精确 import 与重载均通过；其他平台/重启未验收。 | Blocked |
| T06 | 激活本地/自定义 | N/C 实际 import 与主题文件回读、B 应用后状态；真实 Tauri 激活/重启未验收。 | Blocked |
| C01 | colors.primary.background、foreground | F HEX 校验、B 无效禁用/合法立即预览、N 数据回写；原生颜色未验收。 | Blocked |
| C02 | dim_foreground、bright_foreground（旧版可编辑；当前退化） | F 可选值校验/撤销，N 扩展字段 round-trip；实际终端原色未验收。 | Blocked |
| C03 | normal ANSI 8 色（当前仅展示） | F 色板控件渲染，N/C 实际预设数据；实际终端色位未验收。 | Blocked |
| C04 | bright ANSI 8 色（当前仅展示） | F 色板控件渲染，N/C 实际预设数据；实际终端亮色未验收。 | Blocked |
| C05 | colors.cursor.text、cursor（旧版） | F Cell/RGB 别名，N 实际颜色字段；实际终端光标未验收。 | Blocked |
| C06 | colors.selection.text、background（旧版） | F Cell/RGB 别名，N 实际颜色字段；实际终端选区未验收。 | Blocked |
| C07 | colors.draw_bold_text_with_bright_colors | F 开关、N 字段模型；实际粗体呈现未验收。 | Blocked |
| C08 | colors.dim 八色 | F 自动 Dim，N 显式 Dim 与自动值切换，C 174 主题；实际暗色未验收。 | Blocked |
| C09 | colors.transparent_background_colors | F 组件、N 扩展字段回读；Alacritty 实际透明背景未验收。 | Blocked |
| C10 | colors.vi_mode_cursor | F 别名控件、N 扩展字段回读；真实 Vi 光标未验收。 | Blocked |
| C11 | colors.search.matches / focused_match | F 别名/高亮控件、N 扩展字段回读；实际搜索未验收。 | Blocked |
| W01 | window.opacity | F 数字校验、B 即时透明度、A CLI parser；原生窗口透明未验收。 | Blocked |
| W02 | padding.x/y 与 dynamic_padding | F 数值/控制，A CLI parser，N 回读；真实 padding 行为未验收。 | Blocked |
| W03 | decorations | F 选项，B 浏览器页及预览；OS 装饰行为未验收。 | Blocked |
| W04 | blur、dynamic_title | F 开关、N 模型；OS blur/dynamic title 未验收。 | Blocked |
| W05 | option_as_alt | F 版本/平台限制；原生 macOS Option 键未验收。 | Blocked |
| W06 | window.dimensions | N 独立尺寸从 0 编辑，F 数值校验；真实窗口启动尺寸未验收。 | Blocked |
| W07 | window.startup_mode | F 平台选择、N round-trip；真实三类启动模式未验收。 | Blocked |
| W08 | window.title | F 字段、N round-trip；真实窗口标题未验收. | Blocked |
| F01 | 系统字体发现 | N font-kit 真实 Linux 字体族检测；其他 OS 与原生选择器未验收。 | Blocked |
| F02 | normal、bold、italic、bold_italic family | F 四字形选择规则，N 模型与实际 font-kit；真实四字形渲染未验收。 | Blocked |
| F03 | 四组 font style（当前只读/旧版支持） | N 真实 Linux 字体样式检测与名称测试，F 样式规则；真实四种字形匹配未验收。 | Blocked |
| F04 | font.size | F 数值校验，A editor-generated TOML parser；真实字号未验收。 | Blocked |
| F05 | builtin_box_drawing | F 开关/样例、N 模型；真实 box drawing 未验收。 | Blocked |
| F06 | font.offset.x/y | N 扩展字段 round-trip，F 数值规则，A CLI parser；真实字距/行距未验收。 | Blocked |
| F07 | font.glyph_offset.x/y | N 扩展字段 round-trip，F 数值规则，A CLI parser；真实位移未验收。 | Blocked |
| R01 | cursor.style.shape | F 组件、B 预览，A CLI parser；真实光标未验收。 | Blocked |
| R02 | cursor.style.blinking | F 选择、N 字段模型，A CLI parser；真实闪烁未验收。 | Blocked |
| R03 | cursor.thickness、unfocused_hollow | F 数值、B 预览控件，N 字段；真实厚度/焦点未验收。 | Blocked |
| R04 | cursor.vi_mode_style | F Follow/Independent、N 字段；真实 Vi 模式未验收。 | Blocked |
| R05 | selection.semantic_escape_chars | F 编辑字段，N 模型；实际选词未验收。 | Blocked |
| R06 | selection.save_to_clipboard | F 开关、N 模型；真实复制到剪贴板未验收。 | Blocked |
| R07 | scrolling.history | F 数值、A CLI parser，N 真实文件；真实滚动历史未验收。 | Blocked |
| R08 | scrolling.multiplier | F 数值范围、N 真实文件；实际滚动倍率未验收。 | Blocked |
| R09 | cursor.blink_interval / blink_timeout | N 上游 10ms/0–255s 边界和无损保存、F 校验；真实闪烁周期未验收。 | Blocked |
| R10 | mouse.hide_when_typing | F 开关、A CLI parser，N 真实文件；实际隐藏鼠标未验收。 | Blocked |
| R11 | keyboard.bindings 编辑 | F 绑定规则/冲突/只读，N 多导入数组拼接、行归属/复杂绑定；真实键盘触发未验收。 | Blocked |
| R12 | mouse.bindings 编辑 | F 鼠标事件/版本门控、N 跨文件归属，A 0.17 WheelUp parser；实际鼠标触发未验收。 | Blocked |
| K01 | general.live_config_reload | N legacy/general 优先级与安全 patch、A 三版本 parser；实际 live_reload 未验收。 | Blocked |
| K02 | Root/Base/Theme 路径及文件选择（旧版） | N 路径、真实存在与权限，B 配置页；Tauri 对话框取消及真实路径选择未验收。 | Blocked |
| K03 | general.import 完整链 | N 递归导入顺序、重复/缺失/循环、旧顶层别名及数组拼接；R2 真实 native 混合 Base 导入丢失（Fail）；R3 精确混合文件及嵌套 import 的 core 回归通过，原生 Linux Base/extra+custom 顺序及重载哈希通过；实际 Alacritty 有效配置仍待 IPC/其他场景。 | Blocked |
| K04 | 单文件/缺少图层/复杂图层 | N 单文件、缺少图层/复杂导入；真实窗口加载未验收。 | Blocked |
| K05 | 归属与变更预览 | N owner 安全 patch，B 配置页摘要；真实路径/字段 diff 端到端未验收。 | Blocked |
| K06 | 保存备份、恢复 | N 真实备份/恢复及冲突测试；真实 Tauri 恢复 UI 未验收。 | Blocked |
| K07 | 真实版本检测与能力门控 | N/A 三个真实版本探测及门控、B 未安装演示；各真实 OS 门控未验收。 | Blocked |
| K08 | 高级组配置 | F 组件与输入规则，B 高级窗口/终端，D 引导；全部窄屏及键盘流程未验收。 | Blocked |
| P01 | 内嵌预览 | B 主题、HEX、透明度即时预览；其余配置样例未逐项原生验证。 | Blocked |
| P02 | 独立预览（旧版有、当前退化） | B 真实浏览器独立窗口同步换主题与透明度、关闭保留草稿；R2 补齐标题双语，本地构建通过；原生 Tauri 独立窗口仍待验收。 | Blocked |
| P03 | 折叠/拖动/窄屏 | D 折叠预览替代锚点；800×600 等窗口尺寸/DPI/拖宽未实际测量。 | Not run |
| P04 | 实际 Alacritty | A 三版本真实 parser/探测；R3 缺库；R4 真 Alacritty 0.17 全局 IPC 烟测通过，全面终端交互仍未完成。 | Blocked |
| E01 | 加载/异常/空状态 | N 诊断、F 输入异常/失败恢复，B 浏览器原型；真实文件/GUI 恢复路径未验收。 | Blocked |
| E02 | 输入与键盘 | F 输入校验及 D Escape/Back/Next；所有平台快捷键/焦点未验收。 | Blocked |
| E03 | 双主题视觉 | F 24 项核心 Token 对比，R2 扩充为 26 项（含卡片悬停 secondary/hover），B 双主题与页面；实际悬停及 12 张原生图/弹层/窄窗仍待验证。 | Not run |
| E04 | 真正的生产态 | L 生产构建及真实 native link；R1 Linux production Tauri 实际启动且确认不是浏览器 demo，其他平台未验收。 | Blocked |
| E05 | 性能 | C 174 主题临时文件测试通过；未测原生 UI 性能，不能当指标达标。 | Not run |
| E06 | CI 与打包 | L 本地 npm、cargo check/clippy/fmt、原生编译链接；R1 macOS 前端和 fmt 通过、Clippy 失败、三平台打包跳过；Linux 原生构建通过但 smoke 失败。R2 macOS 全部前端与严格 Clippy 通过，38 原生测试通过、4 路径断言失败；Linux 生产构建通过、真实保存遇导入保留缺陷。R3 常规 CI 全绿，45 native+41 core 测试、三平台打包 smoke 通过；原生 Linux GUI 保存重载通过，独立 Alacritty 启动缺库，R4 真 Linux GUI/IPC 和常规 CI 通过，稳定发布签名与其余真机场景仍未完成。 | Blocked |
| V01 | TOML 1.1 无损往返 | N/C TOML 1.1 inline/comment/未知字段；A 三版本真实 parser 与 0.17 多行临时 fixture；真实启动未验收。 | Blocked |
| V02 | 0.17 WheelUp/WheelDown | N/F 版本门控和扩展绑定回写，A 0.17 WheelUp parser；两个滚轮事件原生触发未验收。 | Blocked |
| V03 | window.resize_increments | N/A 版本门控，F 选择开关；真实 macOS X11/Wayland resize 未验收。 | Blocked |
| V04 | 0.16+ IPC get-config | N 真正链接的版本/参数/JSON 缺失/超时逻辑，socket 单测沙箱 EPERM；R3 macOS 实际 socket 单测通过，R4 真实 Linux 全局 IPC 实际字号差异、缺失字段及原文件不变通过，单窗口和其余平台尚缺。 | Blocked |
| V05 | 系统配置 fallback | N 真实只读 fixture/副本原件不变、Unix/Windows 路径顺序；真实系统安装路径未验收。 | Blocked |
| V06 | Vi 动作与 Unicode 回归 | N/A 版本门控，F 绑定/Unicode 样例；原生 Vi/Unicode 17 渲染未验收。 | Blocked |
| V07 | window.level | N 扩展字段 round-trip、F 控件，A 0.17 parser；实际置顶未验收。 | Blocked |
| O01 | 首次内联邀请、无可用配置 | D React 初次邀请、关闭重挂载及偏好；R2 原生新鲜配置首次邀请及 Guide 标签可见、无自动导览、完成后消失；完整无配置/实际保存和重启尚未验收。 | Blocked |
| O02 | 五步可选教程、无副作用 | D/B 真实 Driver.js 五步；R1 Linux 原生五步 1/5–5/5、完成无草稿修改且隔离文件 SHA 不变；其他平台及完整原生命令记录未验收。 | Blocked |
| O03 | 无负担退出和本地持久化 | D Back/Skip/关闭/Escape/遮罩/重开持久化；原生重启及每步各退出方式未验收。 | Blocked |
| O04 | 生命周期及锚点 | D 页面还原/焦点/遮罩清理/折叠备用锚点；真 Tauri 窗口关闭及内存监听未验收。 | Blocked |
| O05 | 双主题、键盘、响应式与无障碍 | D/F 英中/明暗/键盘退出/对比度；800×600、辅助技术与真实原生焦点未验收。 | Not run |
| O06 | Driver.js 正式依赖及离线运行 | D/F 真实 npm 1.14.0（锁定、MIT 许可）、本地包及无 CDN；真实安装包断网路径未验收。 | Not run |


## v1.3 新增验收登记（已合并；完整验收仍未完成）

以下 38 项均缺完整原生验收，状态保持 Not run；上节已记录真实部分证据，不能视作整项 Pass。设计交互已获批准，浏览器样例不得计作原生验收。

| ID | 功能（详见验收矩阵） | 实际证据 | 完整验收 |
|---|---|---|---|
| DC01 | 正常/无 root/坏选中文件/旧有效会话独立诊断；不影响草稿与磁盘，行列精确或明确未知。 | R5 真 Linux Work 扫描/披露、缺失导入精确路径/错误/Partial check、零写入和恢复通过；其余完整异常未验收。 | Not run |
| DC02 | TOML 语法、类型、范围、枚举、Unicode、重复键、dotted/inline/AOT；三版本真实解析器对照 1.1 差异。 | DC core 语法/跨度/TOML 1.0 保守检查；全版本/平台未验收。 | Not run |
| DC03 | 合法但 UI 不支持、env、复杂数组、未知字段保留；未知版本/无 CLI 明确有限覆盖。 | DC core 保留未知与支持范围；完整原生未验收。 | Not run |
| DC04 | 来源链、同文件重复引用、legacy precedence、数组拼接、字段有效来源；真实 0.17 IPC 对照可报告字段。 | S13 import 合并及 DC core provenance；R4 真实 GUI 旧键来源精确 Work 文件，解析器三版本/实际其他来源和复杂覆盖待验。 | Not run |
| DC05 | 缺失/坏/非字符串/cycle/depth>5/symlink/只读；原生跳过或不完整图明确，禁止危险修复。 | R6 真缺失 import 路径/错误/只读 Partial 诊断、原图恢复通过；完整深度/cycle/坏路径权限与平台仍待验。 | Not run |
| DC06 | 三版本及各平台/restart 规则与真实探测，WheelUp/Down、Wayland、macOS-only/blur；既有值保留。 | DC 规则已实现；实际各版本平台行为未验收。 | Not run |
| DC07 | 白名单修复 diff、取消零变更、接受仅 dirty、Save/重读、非目标 hash 不变；冲突/预设/只读拒绝。 | R4 真 GUI 预览/取消零 dirty/写入、有效修复仅草稿、显式 Save 后实际 legacy reload 迁移、字号与外部注释及非目标 hashes 保留；完整其他异常/平台待验。 | Not run |
| DC08 | 外部编辑/并发扫描/保存/Profile 切换使旧计划失效；半失败回滚，草稿保留。 | R4 真 GUI 修复计划生成后合成外部注释改动→过期可见拒绝，未启用 Save、当前/其他文件 hashes 保留；刷新后安全计划成功保存，跨平台/并发全量待验。 | Not run |
| DC09 | 隔离真实三版本 .yml/.yaml CLI 迁移；嵌套、相对/~/绝对、混合 TOML、重复引用、null/注释差异；原件 hash 不变，新 root 实际加载。 | DC 显式真实三版本迁移 CLI fixture；完整 picker/native GUI 未验收。 | Not run |
| DC10 | 迁移取消、碰撞、路径逃逸、不可读、CLI 缺失/异常/超时/输出坏/中断，原件目标不变，重试另存成功，只有明确 Open 才激活。 | DC core 碰撞/过期/迁移取消；完整异常与真实 UI 未验收。 | Not run |
| DC11 | 原生 Light/Dark×EN/ZH、键盘/窄窗/空态/取消/过期/加载/错误及辅助技术。 | R4 真 GUI disclosure/源路径/物理预览点击通过，R3 click 缺陷已复验；完整异常、键盘/窄窗/双语与各平台待验。 | Not run |
| DC12 | 离线、配额、取消、安全日志；实际携带敏感 env/命令，证明检查不执行配置脚本；原生 CI 和三平台验收。 | 真实迁移 fixture 合成命令 marker 未执行；完整离线/限额/三平台未验收。 | Not run |
| AUTO01 | 默认手动关闭监听，跟随系统默认为严格模式（兼容 Root mtime 关闭），UI 明暗不触发 Save/终端文件写入；升级旧策略/新建/导入 Profile 不继承 opt-in。 | R4 主实际 Manual 独立外壳与独立 strict 默认兼容关闭（UI 实际未勾选）通过；升级/导入与各平台待验。 | Not run |
| AUTO02 | 两槽选择、预览、草稿、取消零磁盘变化；非活动槽保存不更新 active。 | R4 strict/兼容真实双槽及 preview review cancel 不修改文件、非活动槽 Save 不改 active/Root，通过；其他平台/边界待验。 | Not run |
| AUTO03 | 首次授权准确路径/diff/备份，事务只写管理文件及精确 import；原 base/theme/preset/绑定/非颜色 hash 不变。兼容通知须独立明确确认已验证 Root 路径及仅 mtime 副作用，默认不触碰 Root。 | R4 两实际分支真实初次受管 import/授权审查与原 sources hashes，通过；授权 mtime-only 与严格无 Root 自动改动均已证明；完整异常及各平台待验。 | Not run |
| AUTO04 | 真实 OS Light↔Dark ≥10 轮；默认严格模式首次设置后完整退出/重启受影响 Alacritty 进程一次，后续每次只替换 active、Root SHA/身份/权限/mtime 不变；兼容 opt-in 分支须证明启用 import 前已运行的同一实际目标进程/窗口不重启并真实切换 ≥10 轮，每次仅 Root mtime 通知、其 bytes/身份/权限等不变；重复/同色去重，无额外通知。0.16+ 仅准确目标窗口只读 IPC/可复核观察，0.15.1 实际终端观察；不以全局或其他窗口值冒充。 | R6 compatibility 真实既有 PID/准确窗口十次，strict 独立一次 fixture restart 后同新 PID/窗口十次；global/exact-window read-only get-config 和文件状态验证，不是 pixel；其他平台/版本仍未验收。 | Not run |
| AUTO05 | 无 IPC、live reload 关闭、CLI 未安装；区分系统/磁盘/兼容通知/准确终端确认，未经证据不宣称生效。live reload off 无 mtime 通知、不擅改开关；首次严格模式完整重启指引，不仅新开同一进程窗口，不自动关闭或启动终端。 | R4 真严格的 review/状态明确一次完整进程重启，实际 fixture 重启而非 app 代为终止；兼容准确窗口只读 IPC，live reload off/无 IPC 与其他异常仍待验。 | Not run |
| AUTO06 | Root 颜色覆盖、legacy imports、混合主题、相对路径、循环/缺失/Nix symlink/只读/多 Profile 共用冲突安全拒绝，Doctor 可定位；兼容通知前必须核验 Root 所有权、规范路径、真实文件身份与安全权限，任何危险链接/歧义拒绝。 | AT core root/mixed/身份守卫与 R2 native 单测；实际硬链接 Profile alias 拒绝，完整 Auto 异常组合待验。 | Not run |
| AUTO07 | dirty/Save/恢复操作期间暂停最新系统事件，恢复后只应用最终期望，草稿不丢失；未成功提交 active 内容变化、仅预览/非活动槽/重复事务不触碰 Root mtime。 | R4 主实际 Pause/Resume/dirty Discard 最新信号及独立 strict nonactive Save/Pause/Resume 保证 Root 元数据不变；完整并发/各平台待验。 | Not run |
| AUTO08 | 外部编辑、权限失败、中断、并发实例/重复事件不抢写，保留最后成功颜色，可恢复；兼容模式 Root 已变/身份冲突/通知失败时不重写、不替换不安全路径，清晰区分 active 已保存与通知失败/原生未知，不伪成功。核对 Root SHA256、inode 或文件 ID、权限及 mtime。 | R4 真 strict/兼容 Root 内容、实际身份/权限和去重、strict mtime/ctime 不变；外部冲突/权限失败/并发实例等完整仍待验。 | Not run |
| AUTO09 | 暂停保持 active，恢复复验；恢复启用前配色/保留当前并解除管理两分支、外部冲突保护；撤回兼容通知后继续严格模式，下次真实变化只更新 active，不更新 Root mtime。 | R4 两真实分支 Disable/Restore-original 实际原配色+import/原件保留且关闭不再写，暂停恢复通过；Keep current、撤回兼容、全异常仍待验。 | Not run |
| AUTO10 | 前台默认、托盘与登录启动独立 opt-in、Quit/禁用/卸载清理、重启补偿，不残留未经授权监听。 | 后台/login helper 已实现；真实 login/tray/uninstall 仍未验；应用包外注册与启用后实际卸载需按 COMPATIBILITY §7 的独立 disposable OS fixture 验证。 | Not run |
| AUTO11 | macOS/Windows/Linux X11 与 Wayland 各真实系统信号和终端生效；严格/兼容通知 0.17 主验收、0.16.1/0.15.1 回归；使用真实准确目标终端而非模拟、全局或未确认窗口值；不可支持的环境明确降级。 | R6 Linux X11 0.17 两策略实际 Portal 各十轮、named window loading/IPC/file-state 成功；Wayland/macOS/Windows/0.15/0.16 等真实平台/版本未验收。 | Not run |
| AUTO12 | 双语、两种外壳主题、键盘、状态/错误/取消，真实系统/期望/磁盘/兼容通知/准确终端已验证状态区别；兼容开关明确仅 mtime、默认关闭与可撤回；无网络/遥测/写 IPC。 | R2 真实 Linux 英文状态及授权文案在烟测中观察、准确窗口证据获；双语/明暗、窄窗/辅助技术完整待验。 | Not run |
| PRF01 | Default 固定置顶且不可移除/改名/任意换绑（UI 与后端双重保护，清单损坏/restart 仍保留）；按三版本/平台发现实际路径；无文件显示内置值，只有显式确认才创建；只读/损坏交 Doctor、不自动修复；选择器搜索、键盘、明暗双语、窄窗、重启恢复。 | R6 真 Linux Default 实际发现/无 --config-file、虚拟 Default 不自动写、显式创建、Default protected/retained 通过；native core 损坏 manifest 创建前拒绝，未创建父目录/目标且原 bytes 保留；损坏 UI、跨版本平台仍待验。 | Not run |
| PRF02 | 新建空白、登记既有、重名/别名/缺失/权限异常处理，外部 hash 不变。 | R3 真 Linux Work 登记与同 inode 硬链接别名拒绝，原 Work/Default 源哈希未改；完整异常与独立新建待验。 | Not run |
| PRF03 | 复杂图深拷贝（嵌套、相对/绝对、重复、特殊字符、TOML1.1/旧版、未知/注释）；只改副本；失败清掉 staging 不注册。 | R6 真 Linux 独立深复制相对依赖、实际保存 font21、原 Work hash 保留，解除登记副本文件保留；复杂图及失败/各平台仍待验。 | Not run |
| PRF04 | 共享基线真实优先级；标量 overlay 生效且 Base 不变；继承数组删除/不可表达拒绝；外部变更冲突。 | R6 真 Linux shared base 继承 font20、own overlay 保存22，源与输出 hashes 保留；复杂数组/外部变更及各平台仍待验。 | Not run |
| PRF05 | 自定义改名/移除/重定位不删移原文件，不停止已有终端；全部自定义移除后 Default 仍存在；移除当前项时遵循草稿保护并回 Default；清单损坏、保存失败、重启恢复。 | R6 真 Linux 独立 Clone 与 portable 解除登记后文件哈希保持，Default 保留；完整 rename/relocate/损坏与重启恢复、各平台仍待验。 | Not run |
| PRF06 | dirty/主题试览/无效输入切换三分支；Save/目标读失败、快速切换与过期异步事件无串写。 | R3 真 Linux 独立 Work 连续真实字体编辑/Cancel/Discard/Save 切换全部通过，目标20实际写回、Root 哈希隔离，R2 raw018 竞态实际复验已通过；其他异常/平台和代际并发完整待验。 | Not run |
| PRF07 | 各 root Save/备份恢复隔离、外部修改保护、独立预览不显示已切走数据。 | R6 真 Linux Work 与独立副本 Save 哈希隔离、原源未动；完整备份恢复/独立预览及跨平台仍待验。 | Not run |
| PRF08 | 实际 shell/cwd/env 编辑回读，空格/Unicode/argv、缺 shell/目录、旧键和权限冲突，日志不记录 env 值。 | R3 真 Linux Default/Work 启动审核 argv、实际进程 cwd/env、合成子进程/shell 校验无秘密值回显；完整跨平台/冲突等边界待验。 | Not run |
| PRF09 | 三平台实际启动 Default（无 --config-file、正确默认发现/无文件时内置值）与不同 root 的自定义 Alacritty 0.17 窗口、两色/标题/cwd/shell；自定义启动不改全局配置，发现路径变化或坏文件不可虚报；0.15.1/0.16.1 回归，失败不虚报。 | R3 真 Linux 0.17 Default 不带 --config-file、Work 用明确 root，实际 global+准确窗口只读 IPC title/font13/20；无文件/其他平台/旧版本及失败边界尚未完整。 | Not run |
| PRF10 | 首次或参数变更授权、外部命令/环境审查不自动 launch；无 CLI/版本未知, dirty 启动三分支及保存失败不会启动。 | R3 真 Linux dirty Launch Cancel 与 Launch saved；实际终端已保存20而编辑器23保留至主动 Discard，无文件串写；Save and launch、权限复核及其他失败/目标版本平台待验。 | Not run |
| PRF11 | 目录包 export/import round-trip、相对导入、机器依赖、敏感排除、不带授权；路径逃逸/链接/碰撞拒绝。 | R6 真 Linux portable 默认 env 不出包、实际 export/import round-trip/解除登记文件哈希保留；所有路径/碰撞/异常及平台仍待验。 | Not run |
| PRF12 | Doctor scope/过时计划拒绝，路径身份哈希不串。 | R4 真 Work/Default scope/hash 实际隔离，Doctor external stale-plan 拒绝与显式保存仅 Work 通过；跨 scope 切换/并发及各平台待验。 | Not run |
| PRF13 | Auto 与 Profile 唯一路径/默认关闭/移除停监听；Default 无真实可写文件不可启用自动主题，实际根变化暂停策略；跨 Profile 并发/共享基线冲突，其他源原 hash。 | AT/PF backend root/共享守卫；真实 OS 跨 Profile 未验收。 | Not run |
| PRF14 | 现有六页/五步引导/主题选中 Save/已有 85 项回归；新增项真实功能无占位，缺证据不得标通过。 | R6 四常规 CI jobs 与真实 Linux X11 0.17 主14/独立 strict7 范围通过；全85+38、其他平台/版本未验收。 | Not run |


## v1.4 新增验收登记（68 项；全部 Not run）

原评审原型完成浏览器设计交互 smoke：Saved/Draft/Trial/A-B 与 stale、字体安全单码点、主题比较/导入、focused capture、Hints local match、双语/明暗与 800×600。原型不是真实 Tauri/Alacritty；无新原生测试。新生产证据在实际执行前不得填 Pass。完整条件见 [ACCEPTANCE.md](ACCEPTANCE.md)；[COMPATIBILITY §7](COMPATIBILITY.md#7-v14-已批准的版本化行为与具体回归-fixture) 的源级测试合同按对应 ID 实施。

| ID | 模块 | 完整条件 | 证据及未覆盖项 | 完整验收 |
|---|---|---|---|---|
| NPL01 | Native Preview Lab | 默认即时模型保留；用户显式 Try 才进入原生，未安装/版本未知/二进制不符均可恢复；无配置显示模型或明确内置值试览，绝不自动创建 Default。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL02 | Native Preview Lab | Saved/Draft/Theme trial/Auto 非活动槽严格辨别来源、待保存状态不变；真实草稿的单项色/字号变化可试览，Saved 实际保持旧值，主题试览未应用。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL03 | Native Preview Lab | 生成实际版本可解析的视觉 allowlist TOML，完整复核源字段/强制安全替换；无原 import、shell/env、command/chars bindings、hints/bell/debug 外部路径；含恶意 fixture 仍不执行其命令。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL04 | Native Preview Lab | 真实已选绝对二进制、结构化 argv、固定 bundled helper、最小环境和唯一临时 cwd；含空格/Unicode 路径正确，链接/替换/版本变更/资源错误/缺依赖安全拒绝。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL05 | Native Preview Lab | 固定有限 ANSI 样本、四字形和 Unicode 样本在实际原生窗口展示；helper 不能变 shell、不会执行输入/子进程/网络；控制字符、超限标量/任意参数安全拒绝。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL06 | Native Preview Lab | 真实 macOS/Windows/Linux 目标版默认键鼠动作及 hints opener、默认新进程/新窗口路径已审计并实际测试禁用（空配置不能作证明）；无写 IPC/OSC52/自动剪贴板修改。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL07 | Native Preview Lab | 实际两个独立真实 A/B 窗口，标签/版本/来源正确、最大并发受控；一侧失败明确报告与清理，不将同一进程/网页窗口当双侧已启动。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL08 | Native Preview Lab | 0.17 三个平台及 X11/Wayland 实际视觉效果：颜色/透明度/字体/字符网格/内边距与安全窗口默认配置，特殊窗口模式经明确选择才试；不支持 blur/装饰等真实门控。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL09 | Native Preview Lab | 准备/刷新/停止时校验 RootIdentity/GraphRevision/外部变化、Auto 与当前草稿/Profile 的竞态；旧计划拒绝、新结果不串页、现有窗口标快照过期；未保存草稿不丢失。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL10 | Native Preview Lab | 用户关闭/窗口关闭/刷新/取消/超时/退出/失败收回所属子代与临时目录；同名其他进程/旧 PID/未知归属完全不动；Windows Job/Unix 子进程实际验证。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL11 | Native Preview Lab | 中断/崩溃恢复、路径替换和文件占用清理安全，旧会话目录身份不符拒绝删除；源 Root/Base/Theme/preset/自动主题哈希、mtime、文件身份/权限及备份不变。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL12 | Native Preview Lab | 进程发起/helper 就绪/真实窗口验证/观察/模型证据分级，原生失败、timeout、CLI output limit 不报假成功；无终端内容、键盘、env、原始日志采集或网络上传。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL13 | Native Preview Lab | 0.15.1、0.16.1 实际 CLI 与 native preview/helper 回归，Linux X11/Wayland、macOS、Windows 各注明实际支持与 Not run；包内 helper 架构/签名/权限/无外部运行时依赖、离线可用。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| NPL14 | Native Preview Lab | 两种应用主题、两种语言、800×600 窄窗、键盘/焦点回退、关闭/过期/错误正常；不影响原独立 Webview、Guide、普通 Profile Launch 和原 123 项流程；不新增第七页。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| FD01 | Font Doctor | 四个字形各自实际系统 face 查询、显式值/继承/默认及匹配来源正确；Normal 存在、Bold/Italic 缺失等分别识别，现有原值不改。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| FD02 | Font Doctor | 同名/本地化/generic family/集合 index/variable font/合成样式区别，实际 face identity 与候选/未知准确；无法解析、安全权限拒绝可恢复。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| FD03 | Font Doctor | 固定样本 ASCII、Nerd PUA、Powerline、CJK、Emoji、box drawing 按每 face 实际码点 cmap 查询，有/无/未知与 x/y 分母正确；参考具有已知覆盖的许可合规 fixture。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| FD04 | Font Doctor | 自定义单码点本地检查，有效代理对表示单个补充平面标量时正确接受，未配对代理项、ESC/C0/C1/DEL/双向或格式控制/行分隔符/任意多行/超限拒绝；不执行/拼接输入，不保存用户文本或上传。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| FD05 | Font Doctor | 真实母字形 advance/等宽 metadata 和测量容差、比例字体与固定宽度 fixture、双宽/零宽/缺失字符正确隔离；不能由 CSS 判定真实终端。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| FD06 | Font Doctor | 实际平台 fallback API 可证时才列候选，版本化匹配日志只展示受控证据；无可用 API/真实最终 face 未确认时 Unknown，不伪报 Alacritty 最终 fallback 链。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| FD07 | Font Doctor | Emoji ZWJ/组合和 VS 样本只能作原生视觉观察，单码点命中不等同完整 shaping；不同 Nerd Fonts 版本/PUA 字形差异不宣称通用支持。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| FD08 | Font Doctor | `builtin_box_drawing` 真开关、0.17 内建字符与旧版差异在实际窗口验证，文件缺字但内建可见的分支不标错误；0.15.1/0.16.1 回归。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| FD09 | Font Doctor | 用户显式采用已安装候选仅改变当前正确 face 草稿；取消/单项撤销/实际 Save 回读、未知字段及其他 face/Profile/主题原样保留；不创建虚构 font fallback 键。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| FD10 | Font Doctor | 慢字体枚举/坏字体/字体集变化/路径身份改变/外部编辑/切 Profile/Cancel 均中止或过期，缓存有限且不会串 face，离线不阻塞正常页面。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| FD11 | Font Doctor | Font Doctor 与配置 Doctor 导航、Native Preview Lab 复用实际样本；标清所选 face、系统候选、模型、真实用户观察、证据来源，未安装原生程序仍能做本地支持的静态检查。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| FD12 | Font Doctor | 三平台原生字体查询与测试用许可字体覆盖证据；双语两主题键盘/窄窗/焦点，字体不自动安装/下载、无数据上传、扫描/试览不触发 Save；原 Font 功能完整回归。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS01 | Theme Studio | 原主题来源/筛选/搜索与选择 Save 行为保留；收藏实际主题，跨重启本地持久，收藏/取消/筛选无 TOML 或草稿/Save 修改，同名不同源独立。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS02 | Theme Studio | 路径别名/移动/缺失/损坏收藏可见且不猜同名、不删文件；本地偏好损坏可恢复、切 Profile 不串数据。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS03 | Theme Studio | A/B 同固定样品/字体，明确 saved/draft/candidate/slot 来源、有效值/继承，交换/关闭/窄屏均不改现有草稿及磁盘；明确采用才启用 Save。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS04 | Theme Studio | Compare/Contrast/转换旧结果在 source hash、root/profile/slot/revision 变化后失效，异步返回不能覆盖别的目标；外部内容读取错误明确。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS05 | Theme Studio | W3C sRGB 比率黄金测试黑白=21:1、同色=1:1、阈值使用未四舍五入数；正常/高亮/暗色与 foreground/background、样例 cursor/selection/search/hint/indicator/footer 明确配对。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS06 | Theme Studio | 透明度 <1、transparent 背景策略、动态 Cell*、truecolor/OSC/用户自设色时报告“配置/示例/未知”边界；不声明 WCAG 终端认证，不采集桌面、不假最小对比度；软件 UI AA 不回归。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS07 | Theme Studio | 单处建议展示前后色值、实际目标与样例比率；取消零写入，采纳仅明确草稿且可撤销；用户低对比度仍可正常保存。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS08 | Theme Studio | 0–15 映射现有 Normal/Bright；16–231 默认 6×6×6、232–255 灰阶和 16/255 边界准确；阻止 15/256、负数、非整数/无效 RGB 的 indexed 写入，缺失值不物化。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS09 | Theme Studio | 真实三版 indexed 覆盖/清除回退及重复索引首项胜出（含两级 imports）；保护原顺序、注释、非法/未知行；共享只读有效来源不能假覆盖，安全副本可行。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS10 | Theme Studio | hint start/end 独立固定 RGB/Cell* 保存与回读，真实标签首/后字符；indicator 两个独立 None/显式色及实际反向 primary；footer 独立明确定义/省略回退；都用真实三版终端样例验收。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS11 | Theme Studio | 本地 TOML 色片段与混合配置显式提取，TOML 1.0/1.1 版本回归；不跟随 import/执行其他字段/改原件；支持色值往返且未知/非颜色损失可见。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS12 | Theme Studio | iTerm2 标准 XML/普通二进制 plist：ANSI 0–15/主色/光标/选区正确映射，Light/Dark variant 与通用回退明确；导出合法 sRGB 8-bit 映射可复读。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS13 | Theme Studio | 非 sRGB/ICC、legacy/无色域、alpha、超范围/NaN、精度压缩及不支持 iTerm2 字段真实报错或显式接受损失，不能静默近似/改变 opacity。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS14 | Theme Studio | Windows Terminal 单 scheme/多方案/明确本地 settings schemes，JSON/JSONC、#rgb/#rrggbb、purple/brightPurple 映射与可选字段，实际导出单 scheme；从不改真实 WT settings 或执行 profile/action。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS15 | Theme Studio | 导入/导出准确映射表及不支持/缺失/动态符号/目标默认/扩展字段损失；取消、出错、无有效源、必要颜色未知均零写入；有效跨格式 round-trip 用明确交集验证，不称完整无损。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS16 | Theme Studio | 本地文件 size/深度/数量、XML 外部实体/远程 DTD/重复键/损坏二进制、JSON/JSONC/TOML 重复键与恶意命令/path 数据安全拒绝；无网络请求，原件不变，敏感非颜色字段不进入输出/日志。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS17 | Theme Studio | 原子 no-clobber 新建/导出与源 revision、目标权限/别名/系统/预设/已有路径碰撞、并发改动、失败清理、重新解析成功才提示；导出草稿不写当前 Root、不清除 Save 状态。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS18 | Theme Studio | 手动采用明确 Save/复读、原归属/未知字节/备份不回归；Auto 目标 Light/Dark 明确且无串写，非活动槽保存不改变 active 或 Root metadata；活动槽完整快照及恢复、strict/已授权 mtime-only 边界、dirty/外部冲突等均维持 AUTO01–12。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS19 | Theme Studio | 双语、明暗外壳、键盘/焦点/屏幕阅读器、800×600 窄窗、警告不只颜色、真实 256-grid/对比可操作；现有 174 套预设实际读取/应用与源文件保护复验。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| TS20 | Theme Studio | 真实 Tauri+固定 Alacritty 0.17.0 和 0.16.1/0.15.1 原生对照，安全临时 fixture 及实际渲染/配色来源证据；macOS/Windows/X11/Wayland 按实际支持执行，外部目标 iTerm2/WT 真实验证独立记录，未运行项明确 Not run；原版本 123 个 ID 保留。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SS01 | Shortcut Studio | 版本/平台目录精确 SHA、order、位置、内部动作与原生非 test 分支对照；Windows Alt+Enter/macOS Command/Linux 共用，动态协议不假作静态表。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SS02 | Shortcut Studio | 无安装/未知/0.18-dev/跨平台参考只读，WheelUp/Down 0.17、0.16 Vi 新动作兼容门槛，历史未知行不改。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SS03 | Shortcut Studio | 真正多层 import、重复引用、数组合并、默认/custom/继承/覆盖 provenance、未知源不可编辑，稳定源内行身份。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SS04 | Shortcut Studio | 独立测试 native triggers_match 默认删除与 contains(required)/notmode 运行匹配，大小写/同义 mods/特殊键/位置；disjoint required 可共存、互斥模式均覆盖，两结果清楚区分。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SS05 | Shortcut Studio | Ctrl+L 与平台多动作真实顺序、有意重复不自动去重，实际隔离终端多条件/模式行为；跨文件重排拒绝。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SS06 | Shortcut Studio | 覆盖/取消覆盖/恢复、None vs ReceiveChar 单行及有序同组行为，真实自有 helper 接收字节与原生动作。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SS07 | Shortcut Studio | 聚焦键鼠捕获、release/repeat/IME/Dead/AltGr/位置、手工录入，Esc/失焦/取消清理、不可识别不猜；无全局记录。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SS08 | Shortcut Studio | 显式 native 自有窗口诊断，三平台实际 --print-events 与 Winit scancode 往返能力、焦点过滤/限额/进程清理；不可用明确手工兜底。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SS09 | Shortcut Studio | 精确 diff、撤销、显式 Save 往返，限定目标源变更；inline/AOT/Unicode/注释/未知/command/既有 chars 原样或必要语义保留，保护源 hash 不变。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SS10 | Shortcut Studio | 外部修改、快速录入、切 Profile、保存失败、备份恢复、Auto 事件使旧 plan 失效，单写者隔离、草稿不串、无配置/只读不写。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SS11 | Shortcut Studio | 与 Hint 触发冲突/三版本 dispatch 差异；0.17 IPC 缺失显示未知、模型标签，不伪称运行键表；无用户命令、宏、shell 执行。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SS12 | Shortcut Studio | macOS/Windows/Linux X11/Wayland 可用组合真实 UI 明暗双语、焦点、键盘、窄窗、筛选、可恢复错误与旧版本 native 回归。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SH01 | Smart Hints | 默认隐式 URL 与显式空/非空 enabled 区分，平台实际默认只读；首次新增两种明确决策，取消零写，恢复正确，不重写既有 command。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SH02 | Smart Hints | URL、POSIX/Windows path、SHA、UUID 模板真实目标引擎编译，命中/不命中/边界/Unicode 例，默认 Copy，不断言路径存在或链接安全。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SH03 | Smart Hints | Native hybrid DFA/smart-case、inline flags、转义、lookaround/backreference 错误、空匹配/复杂度/worker 限额/取消/超时、Unicode offset/命中限制，不冻结 UI/不持久上传样本。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SH04 | Smart Hints | 实际 alphabet/regex/hyperlinks/post_processing/persist/action/binding/mouse 合法配置往返，旧版作者化验证，command/unknown 与未编辑源 hash 保留。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SH05 | Smart Hints | 原生 Copy/Select/MoveViModeCursor/Paste 在隔离终端固定样例实际观察，Paste 风险提示，任意命令无执行；样本 raw match 与真实 OSC8/网格软换行及后处理分别展示。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SH06 | Smart Hints | 快捷键共享捕获/模式冲突/多 Hint 顺序，真实 0.15.1/0.16/0.17 dispatch 对照，标签/鼠标修饰、mouse reporting Shift fallback、mouse Hint 首个命中及 OSC8 优先、persist 留证。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SH07 | Smart Hints | 嵌套 import/数组拼接、shared/readonly/无法归属、复杂 command/未知版本保留，仅自有行改；不能跨文件伪装删除，默认行为变化清楚确认。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SH08 | Smart Hints | Diff/取消/撤销、外部改动/过期拒绝、Save 失败/备份恢复、切 Profile/并发 Auto 不串写、源与非目标 hash 对照。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SH09 | Smart Hints | 普通文本、软换行、OSC8、隔离 TUI/alt-screen 键鼠与 0.17 已报告 hang 风险有界真实测试；timeout 清理 owned child，不宣称修复上游；0.15/0.16 回归。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
| SH10 | Smart Hints | 可用平台真实 UI 明暗/双语/无障碍/键盘/窄窗，无 Alacritty/未知版本/编译失败/失焦/取消时可用降级；无占位，不以预览代替 native。 | 已批准；仅评审原型与源级合同，生产原生未执行。 | Not run |
