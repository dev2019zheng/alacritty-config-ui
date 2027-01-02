# 交互原型与评审记录（v1.4 Approved）

当前打开 [v1.4.html](v1.4.html)（2027-01-02 已批准四组设计、尚未实施），历史设计为 [v1.3.html](v1.3.html) 与 [index.html](index.html)。原型无需安装依赖、联网或 native 配置访问，不能替代真实验收。

## 已批准六页基线（v1.2）

- 六页统一导航、Light/Dark、English/简体中文、可折叠/独立预览；主题数据来自仓库子模块 172 个可完整解析的预设，另外两条本地主题为明确标注的演示样例。源主题见 [alacritty-theme](https://github.com/alacritty/alacritty-theme)，许可证见 [THEME-LICENSE.txt](THEME-LICENSE.txt)。
- 主题筛选、选择/复制应用、颜色、窗口、字体、终端、配置和导入操作可供交互评审。选择另一终端主题即启用全局 Save，无需先点击 Apply；预设保存会提示确认复制，取消保持原草稿；仅切换外壳明暗不影响保存状态。保存只更新演示内存，“导出示例 TOML”下载演示配置；不会访问或修改真实系统配置。原型字体列表、平台能力和样例路径不是真实系统扫描结果。
- 本次修订方向：保留六页布局，面向 0.17.0 增加已批准的高级颜色（Dim、透明背景范围、Vi/搜索高亮）、启动/置顶/缩放/标题、字距及偏移、闪烁与键鼠绑定、版本/只读运行配置对比等交互；浏览器展示的版本、IPC 和平台行为是演示场景，不读取真实 Alacritty 进程。
- 可选新手引导：首次可用配置时在 Themes 显示简短邀请，只有明确 Start 才启动五步导览（打开配置、主题、预览/应用草稿、其他设置与配置入口、显式保存）；可立即跳过/关闭并从 Help / Quick start 重开。Driver.js 1.14.0（MIT）真实本地 npm 构建嵌入原型 JS/CSS、保留许可证，无需 CDN 或外部网络，不使用自制 tour 引擎。引导各步仅介绍真实设计控件，不强制修改或保存示例；原型的持久化仅为浏览器应用偏好的演示。
- 这不是正式应用，不用于原生功能验收。修订原型设计评审后，按 PRD 和验收矩阵完成真实 Tauri 功能、异常处理、配置读写与多平台 Alacritty 验证。

离线逻辑回归：在仓库根目录执行 `node docs/prototype/smoke-test.cjs`（Node 18+）。可传入临时输出文件路径检查导出 TOML，例如 `node docs/prototype/smoke-test.cjs /tmp/alacritty-prototype-sample.toml`。该测试仅校验示例状态，不代表实际 Tauri 功能通过。

Driver.js 来自正式 npm 1.14.0 版本，未修改上游 JS/CSS；详见 [依赖来源](DRIVER-JS-PROVENANCE.md) 与 [MIT 许可证](DRIVER-JS-LICENSE.txt)。原型引导为真正第三方库交互；产品化后仍需原生无障碍、窄窗、离线及无写入等验收。

状态：v1.2 范围与最终原型已批准，重构已合并；完整原生验收仍有缺口。不得将演示交互视为已实现正式功能。

设计验收快捷入口：在线原型 URL 后加 `?guide=1` 可直接进入五步引导，仅用于用户主动打开的评审链接；启动后清除参数、退出不循环打开，正常产品入口不自动启动。未选择开始/暂不需要前，内联邀请不因网页刷新而消失。


## v1.3 新增交互（Approved，2026-12-31 07:50 UTC；09:43 UTC 重载兼容修订）
浏览器直接打开 [v1.3.html](v1.3.html)（无外部脚本，无实际文件操作）；它是 **三项新增交互的独立示例**，复用六页布局；其余页面链接六页基线评审原型（离线仓库采用相对路径），不替代已完成产品。默认中文便于本次评审，正式应用仍遵循默认 English。切换 EN/中文、Light/Dark 都可用。

## 建议体验
1. 配置 → Config Doctor → 检查配置 → 展开旧键警告 → 预览修复 → 应用到草稿 → 保存确认 → 重新检查。剩余缺失导入仍显示；试迁移 YAML → 预览 → 另存演示目录，当前 Profile 不被改变。
2. 顶部选择 Presentation（独立配置）→ 主题 → 跟随系统 → 双槽 → 保存；右侧模拟系统 Light/Dark；暂停/恢复、关闭并保留当前主题。切换软件界面明暗不会产生草稿。09:43 UTC 批准的新增演示：展开「重载兼容」，默认严格并提示首次完整重启终端进程；可单独勾选兼容 Root mtime，Save 对话框显示当前 Root 路径和仅时间戳的副作用；确认后模拟实际色彩切换只显示通知，始终不宣称真实终端已确认。Default 故意带缺失导入，直接启用受阻并指向 Doctor。
3. 顶部管理 → Default 固定置顶且无移除/改名动作，默认入口可编辑、复制；「无配置文件」模拟不自动创建、显式创建后才有文件。再新建 Profile → 选择 → 改名 → 切换编辑 → 改字号 → 切换时保存/放弃/取消，Launch 展示示例参数与已保存/保存后启动的区别；导出/移除仅示例确认。
4. 已有六页完整设计与五步引导仍由 v1.2 原型评审；本页不是生产实现，无本机探测、文件/进程执行或后台监听。

## 证据（设计态，不是功能验收）
- 09:43 UTC 兼容通知修订：仓库 HTML 演示增加默认未勾选的独立兼容选项、严格重启提示及 Save 确认文案。仅操作演示内存，真实 Root mtime 和窗口均不操作；本次 JavaScript 语法核验，不宣称浏览器端到端或生产验收。此前私有评审站点为原版，未重复发布。
- 2026-12-31 UTC Default 修订：浏览器实测 Default 置顶、无移除/改名按钮、原生默认启动示意不带 --config-file；无文件状态 Save 禁用、取消创建保留无文件、自动主题提示先创建、显式创建后出现源路径；复制 Default 独立登记、移除所有自定义项后仍保留 Default，并可再次创建自定义配置。原生文件/进程行为仍 Not run。
- JS 语法检查通过；在云端真实 Chromium 浏览器运行 HTML，检查 Doctor 初始三条问题、修复取消零草稿、应用后 Save、保存后仅目标警告消失、剩余缺失导入；筛选、YAML 两步另存示例及保持当前 Profile，通过。
- 真实浏览器交互中双语和外壳主题切换、终端自动双槽、选择后 Save、模拟系统明暗、暂停/恢复、关闭保留当前，通过；Profiles 创建、改名、选择、dirty 取消/放弃、Launch 使用已保存草稿、保持 dirty，通过。
- 视觉截图确认暗色 Doctor、明色 Auto 与 Profiles。独立本机 Playwright 测试脚本已提供，但该环境 /usr/bin/chromium 包仅 wrapper、实际二进制缺失，所以脚本整套（含移动宽度及 console 检查）未在本机跑通。真实浏览器检查不等于 38 项生产验收，所有新 ID 仍 Not run。

可在开发机安装 Playwright 和 Chromium 后执行 `CHROMIUM_BIN=/path/to/chromium node docs/prototype/v1.3-smoke-test.cjs`。不修改生产依赖；该测试仅浏览器样例。


## v1.4 新增评审（Approved，2027-01-02 UTC）

评审交互示例与批准版 [PRD](../PRD.md)、[验收矩阵](../ACCEPTANCE.md) 同步；原型只使用受控样例，保留六页、Light/Dark 与 EN/ZH，不直接访问 Alacritty、文件、剪贴板或系统进程。默认保留五步低压力引导。

- P0：Native Preview Lab 的 Saved/Draft/Trial 与 Auto slot A/B、最多两个示意窗口、冻结来源/旧快照/显式关闭；Font Doctor 四 face 与单字符 local sample，拒绝 C0/C1/ESC/bidi/无效 scalar，展示 astral U+1F600；仅样例，不声称实际 cmap 或 native 渲染。
- P1：Theme Studio 收藏不 dirty、交换/对比、明确采用、index255、独立导入与损失确认，完整 replacement 清除旧额外字段；Shortcut Studio focused capture 和 mode/默认映射/有效动作示意，仅修改草稿。
- P2：Smart Hints 固定/粘贴本地样例的 match-preview、拒绝无效/不安全规则、仅 draft Save；浏览器 demo 不表示 native regex、clipboard 或 OSC8 保真。
- 设计阶段实测 Chromium 核心 6 组：上述交互及双主题/双语/800×600 无横向溢出、无未捕获错误；高级规则与完整索引/符号字段以 PRD 为准。生产原生功能与 68 新 ID 全部 Not run。

版本记录：评审来源 HTML SHA256 `3e4bc507f3fa2ec179158a95f2a4748e7d51ed50a4437685c4fda5fd2d475cb2`；仓库版仅将评审标题与 banner Draft/草案改为 Approved/已批准、PRD 链接改为仓库相对路径，保持全部示例交互与限制；文件 SHA256 `76235c087f16f0668b810928471e231ed7ecba353e8e5fc1014e3bfa0ff886c4`。后续 commit 的实际复测另记录于验证文档。
