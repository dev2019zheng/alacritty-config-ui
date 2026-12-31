# v1.3 评审记录 · Draft

浏览器直接打开 [prototype.html](prototype.html)（无外部脚本，无实际文件操作）；它是 **三项新增交互的独立示例**，复用六页布局；其余页面链接现行 v1.2 评审原型（离线仓库采用相对路径），不替代已完成产品。默认中文便于本次评审，正式应用仍遵循默认 English。切换 EN/中文、Light/Dark 都可用。

## 建议体验
1. 配置 → Config Doctor → 检查配置 → 展开旧键警告 → 预览修复 → 应用到草稿 → 保存确认 → 重新检查。剩余缺失导入仍显示；试迁移 YAML → 预览 → 另存演示目录，当前 Profile 不被改变。
2. 顶部选择 Presentation（独立配置）→ 主题 → 跟随系统 → 双槽 → 保存；右侧模拟系统 Light/Dark；暂停/恢复、关闭并保留当前主题。切换软件界面明暗不会产生草稿。Work 故意带缺失导入，直接启用受阻并指向 Doctor。
3. 顶部管理 → 新建 Profile → 选择 → 改名 → 切换编辑 → 改字号 → 切换时保存/放弃/取消，Launch 展示示例参数与已保存/保存后启动的区别；导出/移除仅示例确认。
4. 已有六页完整设计与五步引导仍由 v1.2 原型评审；本页不是生产实现，无本机探测、文件/进程执行或后台监听。

## 证据（设计态，不是功能验收）
- JS 语法检查通过；在云端真实 Chromium 浏览器运行 HTML，检查 Doctor 初始三条问题、修复取消零草稿、应用后 Save、保存后仅目标警告消失、剩余缺失导入；筛选、YAML 两步另存示例及保持当前 Profile，通过。
- 真实浏览器交互中双语和外壳主题切换、终端自动双槽、选择后 Save、模拟系统明暗、暂停/恢复、关闭保留当前，通过；Profiles 创建、改名、选择、dirty 取消/放弃、Launch 使用已保存草稿、保持 dirty，通过。
- 视觉截图确认暗色 Doctor、明色 Auto 与 Profiles。独立本机 Playwright 测试脚本已提供，但该环境 /usr/bin/chromium 包仅 wrapper、实际二进制缺失，所以脚本整套（含移动宽度及 console 检查）未在本机跑通。真实浏览器检查不等于 38 项生产验收，所有新 ID 仍 Not run。

可在开发机安装 Playwright 和 Chromium 后执行 `CHROMIUM_BIN=/path/to/chromium node docs/proposals/v1.3/smoke-test.cjs`。不修改生产依赖；该测试仅浏览器样例。
