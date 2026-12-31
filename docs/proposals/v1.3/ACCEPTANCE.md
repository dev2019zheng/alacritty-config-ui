# v1.3 新增验收矩阵 · Draft

状态：38 项 **Not run**。既有 [85 项矩阵](../../ACCEPTANCE.md) 与 [真实验证记录](../../VERIFICATION.md) 不变；合计 123 项，不能因为发布过 rolling build 或浏览器原型有交互就标 Pass。每行须记录实际版本、系统、SHA、命令/日志与文件哈希；部分证据仍 Not run 或明确缺口；测试不访问真实用户配置。设计评审独立记录。

| ID | 功能验收（成功和失败分支） | 状态 |
|---|---|---|
| DC01 | 正常/无 root/坏选中文件/旧有效会话独立诊断；不影响草稿与磁盘，行列精确或明确未知。 | Not run |
| DC02 | TOML 语法、类型、范围、枚举、Unicode、重复键、dotted/inline/AOT；三版本真实解析器对照 1.1 差异。 | Not run |
| DC03 | 合法但 UI 不支持、env、复杂数组、未知字段保留；未知版本/无 CLI 明确有限覆盖。 | Not run |
| DC04 | 来源链、同文件重复引用、legacy precedence、数组拼接、字段有效来源；真实 0.17 IPC 对照可报告字段。 | Not run |
| DC05 | 缺失/坏/非字符串/cycle/depth>5/symlink/只读；原生跳过或不完整图明确，禁止危险修复。 | Not run |
| DC06 | 三版本及各平台/restart 规则与真实探测，WheelUp/Down、Wayland、macOS-only/blur；既有值保留。 | Not run |
| DC07 | 白名单修复 diff、取消零变更、接受仅 dirty、Save/重读、非目标 hash 不变；冲突/预设/只读拒绝。 | Not run |
| DC08 | 外部编辑/并发扫描/保存/Profile 切换使旧计划失效；半失败回滚，草稿保留。 | Not run |
| DC09 | 隔离真实三版本 .yml/.yaml CLI 迁移；嵌套、相对/~/绝对、混合 TOML、重复引用、null/注释差异；原件 hash 不变，新 root 实际加载。 | Not run |
| DC10 | 迁移取消、碰撞、路径逃逸、不可读、CLI 缺失/异常/超时/输出坏/中断，原件目标不变，重试另存成功，只有明确 Open 才激活。 | Not run |
| DC11 | 原生 Light/Dark×EN/ZH、键盘/窄窗/空态/取消/过期/加载/错误及辅助技术。 | Not run |
| DC12 | 离线、配额、取消、安全日志；实际携带敏感 env/命令，证明检查不执行配置脚本；原生 CI 和三平台验收。 | Not run |
| AUTO01 | 默认手动关闭监听，UI 明暗不触发 Save/终端文件写入。 | Not run |
| AUTO02 | 两槽选择、预览、草稿、取消零磁盘变化；非活动槽保存不更新 active。 | Not run |
| AUTO03 | 首次授权准确路径/diff/备份，事务只写管理文件及精确 import；原 base/theme/preset/绑定/非颜色 hash 不变。 | Not run |
| AUTO04 | 真实 OS Light↔Dark ≥10 轮；去重/防抖/原子替换，现有与新 terminal 实际效果。 | Not run |
| AUTO05 | 无 IPC、live reload 关闭、CLI 未安装；区分磁盘与终端确认，重启指引正确，不擅改 reload。 | Not run |
| AUTO06 | Root 颜色覆盖、legacy imports、混合主题、相对路径、循环/缺失/Nix symlink/只读/多 Profile 共用冲突安全拒绝，Doctor 可定位。 | Not run |
| AUTO07 | dirty/Save/恢复操作期间暂停最新事件，恢复后只应用最终期望，草稿不丢失。 | Not run |
| AUTO08 | 外部编辑、权限失败、中断、并发实例/重复事件不抢写，保留最后成功颜色，可恢复。 | Not run |
| AUTO09 | 暂停保持 active，恢复复验；恢复启用前配色/保留当前并解除管理两分支、外部冲突保护。 | Not run |
| AUTO10 | 前台默认、托盘与登录启动独立 opt-in、Quit/禁用/卸载清理、重启补偿，不残留未经授权监听。 | Not run |
| AUTO11 | macOS/Windows/Linux X11 与 Wayland 各真实系统信号和终端生效；0.17 主验收以及 0.16.1/0.15.1 回归；不可支持的环境明确降级。 | Not run |
| AUTO12 | 双语、两种外壳主题、键盘、状态/错误/取消，真实系统/期望/磁盘/已验证区别；无网络/遥测。 | Not run |
| PRF01 | Default 固定置顶且不可移除/改名/任意换绑（UI 与后端双重保护，清单损坏/restart 仍保留）；按三版本/平台发现实际路径；无文件显示内置值，只有显式确认才创建；只读/损坏交 Doctor、不自动修复；选择器搜索、键盘、明暗双语、窄窗、重启恢复。 | Not run |
| PRF02 | 新建空白、登记既有、重名/别名/缺失/权限异常处理，外部 hash 不变。 | Not run |
| PRF03 | 复杂图深拷贝（嵌套、相对/绝对、重复、特殊字符、TOML1.1/旧版、未知/注释）；只改副本；失败清掉 staging 不注册。 | Not run |
| PRF04 | 共享基线真实优先级；标量 overlay 生效且 Base 不变；继承数组删除/不可表达拒绝；外部变更冲突。 | Not run |
| PRF05 | 自定义改名/移除/重定位不删移原文件，不停止已有终端；全部自定义移除后 Default 仍存在；移除当前项时遵循草稿保护并回 Default；清单损坏、保存失败、重启恢复。 | Not run |
| PRF06 | dirty/主题试览/无效输入切换三分支；Save/目标读失败、快速切换与过期异步事件无串写。 | Not run |
| PRF07 | 各 root Save/备份恢复隔离、外部修改保护、独立预览不显示已切走数据。 | Not run |
| PRF08 | 实际 shell/cwd/env 编辑回读，空格/Unicode/argv、缺 shell/目录、旧键和权限冲突，日志不记录 env 值。 | Not run |
| PRF09 | 三平台实际启动 Default（无 --config-file、正确默认发现/无文件时内置值）与不同 root 的自定义 Alacritty 0.17 窗口、两色/标题/cwd/shell；自定义启动不改全局配置，发现路径变化或坏文件不可虚报；0.15.1/0.16.1 回归，失败不虚报。 | Not run |
| PRF10 | 首次或参数变更授权、外部命令/环境审查不自动 launch；无 CLI/版本未知, dirty 启动三分支及保存失败不会启动。 | Not run |
| PRF11 | 目录包 export/import round-trip、相对导入、机器依赖、敏感排除、不带授权；路径逃逸/链接/碰撞拒绝。 | Not run |
| PRF12 | Doctor scope/过时计划拒绝，路径身份哈希不串。 | Not run |
| PRF13 | Auto 与 Profile 唯一路径/默认关闭/移除停监听；Default 无真实可写文件不可启用自动主题，实际根变化暂停策略；跨 Profile 并发/共享基线冲突，其他源原 hash。 | Not run |
| PRF14 | 现有六页/五步引导/主题选中 Save/已有 85 项回归；新增项真实功能无占位，缺证据不得标通过。 | Not run |

## 验收执行顺序
1. 每个 Rust 核心 fixture 的失败分支及文件哈希；TOML 1.1/1.0、原生实际解析/导入顺序对照。
2. TypeScript/设计 Token 与 EN/ZH 测试；开发 mock 仅验证交互状态。
3. 实际生产 Tauri + 目标 Alacritty 版本；Linux Xvfb 真 GUI/IPC；macOS/Windows 实机（Intel 与 Apple Silicon 如有对应包）、Wayland，平台实际生效。未验证的功能不得标 Pass。
4. 权限、恢复、后台退出和安装卸载；签名、公证及稳定版本门槛分开记录。禁止以跳过断言解决失败。

记录格式：`ID | SHA | 平台/版本 | fixture/步骤 | 实际结果 | 日志/哈希 | Not run/Pass/Fail | 待验收说明`。原型只记录设计交互测试，不填入真实验收列。
