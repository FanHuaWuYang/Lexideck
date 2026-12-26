# Lexideck CONTROL DECK · 控制面板实装重构与动效（v0.3.0 · 2026-12-27 发布）

![控制面板四联总览](overview.png)

这不是概念稿：本轮把**真实 Lexideck 的主控制面板**换成了
`eframe / egui 0.38.1 + shadcn-egui 0.10.1` 的融合界面。数据仍然来自真实的
`lexideck.json`、`设置.txt`、`状态.json`；排期开关、词表勾选、立即展示、导入、托盘、开机自启、
浮窗等既有业务路径全部保留，由原来的 `app.rs` 状态机继续负责。

> 说明：文中出现的 `ui-demos/` 是本机设计 / 验收工作台路径（含较大的方案 exe、QA 副本和原始帧），
> 不随仓库发布。仓库里的正式说明与截图都在 `docs/control-deck/`；引用本地路径只为保留当时的取证过程。

2026-12-26 的收尾补充：在真控制面板上加入一层轻量 UI 动效（切页、侧轨、行反馈、计数滚动、主操作扫光与底栏反馈），
并用最终 release exe 重导全部 23 张截图；动效不改业务状态、不延迟点击。

同日又修复了导入冲突弹窗把处理按钮和策略说明推到窗口外的问题（导入错误弹窗的同一布局缺陷一并修复），
见下方「导入冲突弹窗修复」。

2026-12-27 又处理了「换到普通文件夹后仍看不到托盘」：核查确认不是未签名被 SmartScreen / Defender
拦截，而是 Windows 11 默认把新托盘图标收进 `^` 折叠区。现在首次关闭到托盘前会先说明图标位置并给出
可操作选项，见下方「托盘定位提示与未签名 / SmartScreen / Defender 核查」。

## 这一版把两套参考合在了一起

| 来自 LATTICE | 来自 COMMAND DECK |
|---|---|
| 浅色纸面与呼吸感、细边框圆角卡片、`shadcn-egui` 按钮/输入框/Tabs/Switch/Checkbox/Slider | 深色编号侧轨、模块索引与英文小标、制图网格底纹、等宽诊断字样、状态读数与结构化页头 |
| 变量化的设计令牌（颜色、字体、圆角）与轻量内容字体 | 仪表式信息密度：顶栏状态簇、底部 LIVE CONSOLE、卡片页的校准角标与实时预览 |

四页都做了实际排版，而不是套同一张模板：

- **词表**：四枚 KPI 磁贴（总数/已选/今日生效/已上屏）、搜索框、清空/屏幕键盘、筛选 Tabs、
  带 `Checkbox` 的虚拟化结果表；选中行有浅色底与左侧强调条，整行点击展开真实明细。
- **卡片**：左侧「实时预览」直接取当前**真正上屏的第一张卡**和它真实的 hide 集合；
  右侧是内容来源 Tabs、`A− / Slider / A+ / 重置`、上屏队列。预览使用独立滚动区，字号实时联动。
- **排期**：今日生效/今天上屏/已关闭/未来排期四枚磁贴 + 按状态分组的真实排期行；
  `Switch` 写回 `状态.json`，整行点击展开来源、日期、hide、操作提示；已结束组可折叠。
- **设置**：四主题大卡（带迷你色板预览）、界面轮廓切换、界面语言、层级、穿透、隐藏全部卡片、
  关闭行为、任务栏设置、自启动（仍以注册表为事实）、vsync、当前会话、关于与解析诊断。

## 本轮新增的两项

### 1. 界面圆角 / 直角

- 设置 → 外观与主题 →「界面轮廓」：`圆角` / `直角`，默认 `圆角`。
- `设置.txt` 新键：`corner_style = rounded | square`，旧设置缺省时按 `rounded` 加载。
- 圆角模式：卡片 16、控件/输入框 12（shadcn radius）、胶囊 12/Half；
  直角模式：**自绘与 shadcn 控件的圆角全部归零**（包括按钮、输入框、Tabs、Switch、Checkbox、主题卡、徽标和顶栏按钮）。
- 作用域：**只作用于控制面板**。悬浮词卡仍保持原有的直角卡片 + 右侧色条版式；卡片页实时预览也按实际浮窗显示。

### 2. 明日方舟 · 莱茵生命配色主题

- 名字：**莱茵生命**（`RHINE LAB`）；`设置.txt`：`theme = rhine`。
- 取向：**大面积浅米纸 + 墨色结构，鲜亮青柠只做少量点睛**。不照搬角色立绘或官方素材，只提炼纸、墨、信号的配色关系：
  - **画布与浮窗底** `#ECE8E4`：取自参考截图的主背景；侧轨 `#E4E0DC`、暖白卡面 `#F8F5F0`、墨色正文 `#1D1A15`
  - **青柠点睛** `#A6DB24`：取自 RHINE OS 浅色主题的 lime 令牌（`Nuo-cl/dsh-arknights-skins`）；用于主操作按钮、已勾选 Checkbox / 打开的 Switch、KPI 灯点、当前侧轨项文字与浮窗右侧色条
  - **浅底强调文字** 用深橄榄绿 `#4E6A06`（对卡面约 5.7:1），避免亮青柠小字对比不足；键盘焦点环与已选主题卡描边同步改用这一深色
  - 选中行、强调胶囊与提示词用中性暖米灰 `#E3DED5`，不把整行刷成绿色；侧轨当前项是墨底 `#1A1814` + 青柠字
  - **浮窗词卡**：`#ECE8E4` 底、`#1B1813` 墨字、`#A6DB24` 右侧色条、`#4E6A06` 词性/变形强调；卡片页实时预览与浮窗使用同一份色值
  - 成功 / 警告 / 危险保留原有语义色，不随主题强调色改变
- 实测最终 release 真帧：精确青柠 `#A6DB24` 像素在中文四页中占 **0.20%–0.84%**（词表 0.70%、卡片 0.84%、排期 0.20%、设置 0.50%），英文三页为 **0.59%–1.06%**；直角变体为 0.54%–0.86%。其余面积由浅米纸、暖灰卡面和墨色构成。
- 顶栏「主题 · ××」可快速循环：纯白 → 浅青 → 莱茵生命 → 黄黑 → 纯白。

## 控制面板动效（2026-12-26）

实现在 `src/control/motion.rs`，由 `shell.rs` / `words.rs` / `cards.rs` / `plans.rs` / `settings.rs` 在真实排版中调用。
统一语言是 **短时线性推进 + 三次缓出、无弹跳、可中断重定向**：线性时钟只负责推进，出来的是缓出曲线；
目标快速变化时从当前视觉值继续，不排队、不闪回。状态只存在 egui 临时内存里，仅在运动期间请求重绘，到位即停；
没有常驻动画线程或定时器，静息后的重绘节奏仍是原来的 2s。

| 部位 | 实际行为 | 时长 |
|---|---|---|
| 切页 | 新页按侧轨顺序方向滑入（到更高索引 `+14px`，反向 `-14px`）并从 72% 淡入到 100%；旧页不留残影，控件命中区与视觉一起移动 | 240ms |
| 侧轨 | 悬停淡入；当前项墨色底快速交接；左侧细标记线独立滑到新项；按住时略收缩、松开回弹 | 底色 100ms / 细线 280ms / 按压 160ms |
| 词表与排期行 | 悬停/选中底色按当前值混合，选中左侧强调条伸入，按下的轻薄遮罩松开后衰减；Checkbox、Switch 保留 shadcn 自带动画 | 选中 200ms / 按压 160ms |
| 数字 | KPI 与 LIVE CONSOLE 的整数读数滚动到新值，灯点随上屏数同步点亮；变化时数字轻抬并短暂染深 | 滚动 300ms / 脉冲 260ms |
| 卡片页 | 真实预览换词条时淡入；字号读数缓动追随并脉冲；预览排版仍即时，避免连续字号造成字体光栅抖动 | 淡入 200ms / 读数 160ms |
| 设置与顶栏 | 主题卡悬停淡入、按压遮罩、选中勾脉冲；主操作/保存/点击主题卡有一次单向扫光；顶栏主题循环和窗口按钮悬停淡出淡入 | 扫光 380ms / 悬停 160ms |
| 底栏反馈 | 新状态文字上滑淡入，状态点扩散一圈后消失；快速连续操作从当前脉冲接续 | 180ms |

范围取舍：只动**控制面板**；浮窗词卡原有的入场动画（`src/float.rs` / `src/anim.rs`）未改。
不做无限循环装饰动画；主题整体换色本身仍是即时切换，只有主题卡选中脉冲与点击扫光作为反馈。
动效不改圆角/直角、四主题色值或任何业务状态；静息态仍通过原有四主题对比度测试。

**真实动效取证**：[`motion/rhine-nav.gif`](motion/rhine-nav.gif)（GIF，仅缩放并加底栏，20ms/帧略慢于实测约 60fps）
与 [`motion/rhine-nav-contact.png`](motion/rhine-nav-contact.png)（八帧接触表）。
素材来自 v0.3.0 的 22:18 构建（动效收尾版；随后的导入弹窗修复未改页面与动效绘制代码）的隐藏窗口：
`LEXIDECK_QA_NAV_AT=30@cards` 在第 030 帧从「词表」切到「卡片」，
逐帧导出 021 张真实 glow 帧缓冲图，取 029–044（约 0.25s、本机隐藏窗口实测约 60fps）制作，未合成、未改动 UI 像素。

![真实切页动效：莱茵生命 词表 → 卡片](motion/rhine-nav-contact.png)

自动化侧：`motion.rs` 有 7 项时序/颜色/一次性触发单测；`control/tests.rs` 另加 1 项事件级切页测试，
验证首帧已静息、向后/向前方向、快速换页重定向，以及最终 `dx=0 / alpha=1 / active=false`（不再进入重绘请求）。

## 截图（全部来自最终 release exe 的真实 glow 帧缓冲）

`screenshots/` 共 23 张，主尺寸 1440×900 与用户默认的紧凑尺寸 1004×640（另有两张导入冲突弹窗实拍
与两张托盘定位提示实拍，见后续小节）。
全部 23 张均由当前最终 release exe 重新导出（与 `ui-demos/real-panel/final-shots/` 中对应文件 SHA-256 一致），
不再混用上一版 EXE 的旧帧。截图时统一 `LEXIDECK_QA_SELECT=7`、`LEXIDECK_QA_FRAMES=80`，等待所有动效静息后取帧。

| | |
|---|---|
| ![浅青 · 词表](screenshots/wuling-words-1440.png) | ![浅青 · 卡片](screenshots/wuling-cards-1440.png) |
| 浅青 · 圆角 · 词表（真实数据选定 7 条） | 浅青 · 卡片实时预览 / 字号 Slider / 上屏队列 |
| ![浅青 · 排期](screenshots/wuling-plans-1440.png) | ![浅青 · 设置](screenshots/wuling-settings-1440.png) |
| 浅青 · 排期四磁贴与真实排期组 | 浅青 · 设置（四主题卡 + 界面轮廓 + 行为设置） |
| ![莱茵生命 · 词表](screenshots/rhine-words-1440.png) | ![莱茵生命 · 卡片](screenshots/rhine-cards-1440.png) |
| 莱茵生命 · 浅米纸 + 青柠点睛 · 词表 | 莱茵生命 · 卡片实时预览（浅米纸 + 青柠色条） |
| ![莱茵生命 · 直角 · 词表](screenshots/rhine-square-words-1440.png) | ![莱茵生命 · 直角 · 设置](screenshots/rhine-square-settings-1440.png) |
| 莱茵生命 + 直角：按钮、列表、轨道全部方形 | 莱茵生命 + 直角：浅米纸底、青柠主题卡点睛与设置行 |

其他已实拍并目视检查的画面：

- `plain-words-1440.png` / `plain-settings-1440.png`（纯白）
- `yellow-words-1440.png`（黄黑）
- `english-words-1440.png` / `english-cards-1440.png` / `english-settings-1440.png`（英文界面）
- `compact-words-1004.png` / `compact-cards-1004.png` / `compact-plans-1004.png` / `compact-settings-1004.png`（默认 1004×640 紧凑窗口）
- `rhine-plans-1440.png`、`rhine-square-cards-1440.png`、`english-words-1440.png`、`english-cards-1440.png`、`english-settings-1440.png`、`wuling-words-expanded-1440.png` 等

## 导入冲突弹窗修复（2026-12-26）

反馈「词表导入处理冲突时窗口内看不到处理策略和选择」。修复前在 1004×640 复现：弹窗只画出标题、
提示和两行释义对比，五个处理按钮与底部「全部 / 取消导入」策略说明都在窗口下方，等 80 帧后仍如此。

- **根因**：`dialogs.rs` 把 `ui.with_layout(Layout::right_to_left(Align::Center), …)` 直接放进自动尺寸的
  `Area`。egui 的 RTL 水平布局在 Center 对齐时会把子 UI 撑到全部可用高度；Area 下一帧又把这层高度当作
  新的可用高度，于是逐帧长高。旧代码里算出的 `max_h` 也没被使用，没有上限或滚动兜底。
- **修复**：按钮行改用固定 44px 高的 `allocate_ui_with_layout`（`action_row`）；弹窗改用
  `Area::anchor(CENTER_CENTER)`，正文放进 `ScrollArea`，最大高度为窗口高减 32px 外边距与 48px 内边距。
  正常窗口内一屏显示全部内容，极端矮窗口可滚动。导入错误弹窗的「知道了」按钮走同一操作条，一并修复。
- **未改**：导入会话、冲突顺序、五个选项的语义、主库内容与任何业务状态。
- **回归**：新增无头测试在 1004×640 与最小支持窗口 720×460、中英文界面下静置 80 帧，
  检查实际绘制出的按钮与策略说明全部在窗口内、五个选项同一行，并用绘制位置的中心真实点击验证回调。
  同时把错误弹窗的「知道了」测试加强为同样检查。该测试在旧的未限定高度写法上会失败（策略说明不可见）。

1004×640（当前最终 release 的 12,835 条主库作为背景）：

![导入冲突弹窗：1004×640 下五个选择和策略说明完整可见](import-conflict-1004x640.png)

720×460 最小支持窗口 / 英文界面（说明自动换成两行，仍完整在窗口内）：

![导入冲突弹窗：720×460 英文界面](import-conflict-720x460-en.png)

两张截图均由当前最终 release exe 的隐藏窗口导出：`LEXIDECK_QA_CONFLICT=1` 只注入一条冲突展示数据，
等待 80 帧后取真实 glow 帧；不创建导入会话、不改主库。

## 托盘定位提示与未签名 / SmartScreen / Defender 核查（2026-12-27）

反馈「已经能在其他文件夹启动，托盘还是没有；怀疑软件未签名被 SmartScreen 或 Defender 拦截」。
复核后的结论是：**不是签名或 Defender 拦截了托盘**。最终 release 仍未签名，但同一份未签名的 exe
复制到普通文件夹后可以成功登记托盘图标；问题实际有两层：

1. 工作区内的副本会被本机的沙箱/安全工具发受限 token（见仓库 README 坑 10）。最终 release 放在
   `ui-demos/.../scratch` 等工作区内目录启动时，`托盘诊断.log` 仍记录「自检未通过」；
   同一份 exe 放到工作区外（`%TEMP%` 下的隔离副本）立刻正常（两次日志都保存在
   `ui-demos/real-panel/scratch/tray-e2e-final/`）。
2. 工作区外能登记成功，但 **Windows 11 默认把新托盘图标收进任务栏右下角的 `^` 折叠区**，
   应用无法自己把它固定在常驻区。旧逻辑收到关闭请求就直接把面板挪到屏外，用户没看到图标，
   很容易以为「软件关没了」。

### 未签名 / 安全软件证据

- 最终 release 的 Authenticode 状态为 **`NotSigned`**；备用数据流只有 `:$DATA`，**没有
  `Zone.Identifier`**（本机构建不是下载文件）。相同二进制的签名状态在测试前后未变。
- Defender 实时保护开启；受控文件夹访问为**关闭**、没有 ASR 规则；`Get-MpThreatDetection`
  没有 lexideck 条目。对最终 release 实跑
  `MpCmdRun.exe -Scan -ScanType 3 -File target\release\lexideck.exe -DisableRemediation`，
  输出 **`found no threats`**，退出码 **0**（日志在 `ui-demos/real-panel/scratch/defender-scan-lexideck.log`）。
- 本机 SmartScreen 的 Debug 日志通道未启用，事件日志没有 lexideck 相关拦截；也没有对应的
  应用崩溃记录。原因上，SmartScreen 是带 MOTW 的下载文件**启动前**的信誉提示，
  不会在进程已经开始运行后挑掉托盘图标。普通文件夹中的同版本未签名 exe 实跑已证明这点。
- **未应对措施**：没有关闭 Defender/受控文件夹访问，没有添加排除项，也没有制作自签名证书。
  自签名证书不能解决 SmartScreen 信誉，只会多一个不受信任的签名。
- **签名边界**：若以后把未签名 exe 放到网上分发，带 MOTW 的下载副本在启动时仍可能弹
  「Windows 已保护你的电脑」；那是启动信誉提示，和托盘注册是两件事。要让分发时少弹提示，
  需要可信的代码签名证书并积累信誉，本轮未做。若从工作区直接运行，仍需遵守本机沙箱限制，
  把 exe 放到普通文件夹。

### 托盘实机证据（最终 release，普通文件夹）

把最终 release 复制到 `%TEMP%\lexideck-tray-e2e-release`（带 `lexideck.json`、1004×640 的
`设置.txt`、`close_action = tray`、无 `tray_hint_seen`），正常可见启动后：

- `托盘诊断.log` 只有一行「创建托盘」，没有任何「自检未通过」；`NotifyIconSettings` 中生成了
  该 exe 路径的条目，`IconGuid = {4C657869-6465-636B-2D74-7261792D3031}`。
- 实拍确认图标位于任务栏 `^` 溢出面板里；左键该图标能把面板从屏外唤回到
  `(100,100)–(1104,740)`。再次启动 exe：第二个进程退出码 0，已有面板被唤回。
- 可见窗口和真实 `WM_CLOSE` 流程见下方「修复后的行为」。

### 修复后的行为

- `Config` 新增一次性标记 `tray_hint_seen`（旧 `设置.txt` 缺省为 `false`，保存时写入
  `tray_hint_seen = true|false`）。不改变 `close_action` 的语义。
- 关闭行为为「驻留托盘」且托盘已确认注册、但还没看过提示时：
  - 系统关闭（`WM_CLOSE`）和面板自绘 ✕ 都不会立刻隐藏，而是弹出定位提示（背景遮罩挡住下面的点击）；
  - 提示标题同时写到界面：图标在 Win11 `^` 折叠区；提供三个出口：
    **「打开任务栏设置」**（调用既有 `ms-settings:taskbar`，弹窗保留，方便从设置页回来后继续选择）、
    **「暂不隐藏」**（面板保持显示，不写已读标记，下次关闭还会提示）、
    **「收进托盘」**（写入一次性标记并沿用原隐藏流程）；
  - 以后关闭直接隐藏；点击托盘图标隐藏面板不弹提示（能点到图标说明用户已经找到它）。
- 未改：托盘注册/自检/重试/事件唤醒、单实例、卡片与词表业务。提示只使用固定高度按钮行，
  不套会自动裁切按钮的 `ScrollArea`；最小支持窗口 `720×460` 下中英文都能完整显示。
- **自动化**：`cargo test` **108 passed / 0 failed / 0 ignored**。新增
  `tray_hint_dialog_keeps_actions_visible_and_emits_all_three_intents`（1004×640 与 720×460、
  中英文，静置 80 帧后断言标题、说明和三个按钮都在窗口内且在同一行，并逐个合成点击验证
  `Hide / Dismiss / OpenSettings`）与 `tray_hint_seen_round_trips_and_defaults_to_unseen`。
- **真实端到端**（最终 release，普通文件夹，合成鼠标点击 + 真实 `WM_CLOSE`）：
  1. 首次 `WM_CLOSE`：窗口保持在 `(100,100,1104,740)`，配置未写 `tray_hint_seen`；截图确认提示出现。
  2. 点「暂不隐藏」：提示消失、面板保持、配置仍无 `tray_hint_seen`。
  3. 再 `WM_CLOSE`：提示再次出现（未看过仍会拦）。
  4. 点「收进托盘」：窗口停靠到 `(-32000,-32000)`，配置写入 `tray_hint_seen = true`。
  5. 打开 `^` 溢出面板并左键 Lexideck 图标：面板回到原位置。
  6. 再 `WM_CLOSE`：立即停靠，不再弹提示；再次启动 exe 能唤回面板。
  7. 全程 `托盘诊断.log` 无自检失败记录，进程健在。

端到端证据副本（关闭/暂不隐藏/二次关闭的窗口截图、溢出面板截图、`托盘诊断.log`、
测试后的 `设置.txt`、stderr 日志）在 `ui-demos/real-panel/scratch/tray-e2e-final/`。

最终 release 的隐藏帧实拍（1004×640 中文与 720×460 英文）：

![首次收进托盘前的定位提示：1004×640 中文](tray-hint-1004x640.png)

![首次收进托盘前的定位提示：720×460 英文](tray-hint-720x460-en.png)

两张截图均由最终 release exe 的隐藏窗口通过 `LEXIDECK_QA_TRAY_HINT=1` 注入显示标志后等待 80 帧导出；
该钩子只替换传给 `control::draw` 的标志，不创建托盘、不改设置文件。实测指纹：

- `tray-hint-1004x640.png`：**621,295 字节**，SHA-256
  `87D8C98914836B696866414B9AADD50111362B88F44975A6C6DB4CDFBD47F7F7`
- `tray-hint-720x460-en.png`：**257,785 字节**，SHA-256
  `654EA663F75BF849760A0A1A1BF95943669751C328DCDF97AC554642F436DCE7`

边界：没有在真实桌面上点击「打开任务栏设置」按钮（避免改动用户任务栏偏好），该出口只做了
无头事件级验证；未在教室一体机或其他用户账户重测。上述普通文件夹证据来自开发机的 `%TEMP%`。

## 验证与产物

### 自动化测试

```powershell
cargo test
```

**108 passed / 0 failed / 0 ignored**（含原有业务测试、色板对比度、配置往返、无头事件级 UI 测试、动效时序测试）。
当前 DSH 会话的默认系统 TEMP 对子进程写入不稳定，测试时把 `TEMP` / `TMP` 指向工作区内
`ui-demos/real-panel/scratch/tmp`；这是环境性处理，未跳过或删除任何测试。

事件级测试使用真实 `control::draw`，以 AccessKit 生成的控件边界（弹窗可见性用最终实际绘制的 shapes 位置）
合成 egui 指针事件，覆盖：

- 四主题卡互切、顶栏主题循环、圆角 ↔ 直角、语言切换、保存按钮
- 鼠标穿透 Switch（一次点击只切换一次）、隐藏全部卡片、关闭行为 Tabs、退出按钮
- 词表 Checkbox 勾选、整行点击展开、搜索框 TextInput、Esc 清空、筛选 Tabs、立即展示/重播/重读/导入
- 排期 Switch 回传 `toggle_off`、整行展开/收起、已结束分组显隐
- 导入错误/冲突弹窗的按钮与回调意图；静置 80 帧后，冲突弹窗五个按钮与「全部」说明在 1004×640 / 720×460、
  中英文下全部位于窗口内且可点击
- 首次收进托盘的定位提示：1004×640 / 720×460 中英文下静置 80 帧，标题、说明和三个按钮均完整可见、
  同一行，并逐个点击验证「收进托盘 / 暂不隐藏 / 打开任务栏设置」三个意图；`tray_hint_seen` 默认值、
  往返读写与旧设置迁移
- 四主题语义对比度（正文≥10:1、辅助文字≥4.5:1、主按钮/选中态≥4.5:1）
- 动效基元：三曲线边界、颜色混合/淡出、可重定向 tween、一次性 burst、整数滚动、keyed 入场、变化脉冲、切页方向与自动停止
- 真实 `control::draw` 的连续帧切页：首帧静息 → 向后右滑 → 反向左滑 → 最终位移 0、alpha 1、active=false 落定

### Release 构建

```powershell
cargo build --release
```

- 路径：`target/release/lexideck.exe`
- 大小：**10,435,584 字节**（约 9.95 MiB）
- 构建完成：2026-12-27 00:26:26 +08:00（最终增量 release 构建含 LTO，3m01s；82 warnings / 0 errors）
- SHA-256：`A903696A45A26339DEC9D399DB8D1930E1B56ED869D25EB6FBC8D845F050A1C1`

### 真实帧与可见窗口

- 使用最终 release exe 的 `LEXIDECK_QA_HIDDEN=1 LEXIDECK_QA_PAGE=... LEXIDECK_QA_SHOT=...`
  钩子（`src/qa.rs`，仅环境变量触发）在真实 glow 帧缓冲上导出 23 张页面静帧，不是模型渲染或后期合成；
  23 张全部已用最终 00:26 release 重导（与 `ui-demos/real-panel/final-shots/` 逐文件 SHA-256 对齐），
  `overview.png` 同步重编为 108 项测试与本版日期。
  另用 `LEXIDECK_QA_NAV_AT=30@cards` 逐帧导出 21 张真实切页过程帧（原始帧在
  `ui-demos/real-panel/scratch/motion-frames-release/`），取其中 029–044 派生 `motion/` 下的 GIF 与接触表。
  这组动效帧来自本版 22:18 构建，动效代码未变。
- 同一最终 release 另以 `LEXIDECK_QA_CONFLICT=1` 导出两张冲突弹窗实拍（1004×640 中文与 720×460 英文），
  文件为 `import-conflict-1004x640.png`、`import-conflict-720x460-en.png`。
- 同一最终 release 以 `LEXIDECK_QA_TRAY_HINT=1` 导出两张托盘定位提示实拍（见上一节）。
- 最终 release 在 `%TEMP%` 的普通文件夹里正常可见启动并走通真实 `WM_CLOSE` / 按钮点击 / 托盘图标点击 /
  二次启动唤回；运行期间只启动一个实例，无崩溃、无托盘自检失败。上面「托盘实机证据」有逐步记录。
- 没有改动用户的真实 `设置.txt` 与主库；QA 截图、弹窗与端到端测试均在独立副本目录运行。

### 未验证 / 边界

- 本轮用可见窗口 + 合成鼠标点击 / 真实 `WM_CLOSE` 走通了首次提示、暂不隐藏、收进托盘、托盘图标唤回、
  再次关闭和单实例唤回；没有录像。「打开任务栏设置」没有在真实桌面点击（避免改动用户设置），
  只做了事件级验证；未重测真实任务栏设置页的打开结果。
- 未在物理触摸屏上验证压感/电容触摸、白板节奏；所有指针事件为合成鼠标事件。触屏门槛仍保持 2.5s / 12px。
- 未重测物理高 DPI 缩放、真实 IME、任务栏通知图标的长期驻留/跨重启保留、写入注册表的开机自启。
  这些既有逻辑未改（除 0.38 依赖适配外），但新 shadcn 控件在真实触屏上的手感与高 DPI 仍需教室一体机确认。
- 浮窗词卡的**莱茵生命**配色已接线并参与渲染路径，但没有对浮窗逐个单独截屏；本轮真实帧证据集中在控制面板。
- 本轮 release 构建报告 82 条编译警告（多为旧代码未使用方法/字段、新模块保留的辅助函数与测试辅助项），0 个错误；不影响产物。
- 动效时长、重定向、结束停止与真实帧已验；尚未在教室一体机上实测长时帧耗时/功耗/手感，也未接入系统“减少动态效果”偏好。

## 代码地图

| 文件 | 作用 |
|---|---|
| `src/control.rs` | 控制面板公共契约（`Ctx` / `ControlResult` / `PanelState` / 行模型 / `PreviewCard`）与 `draw` 总入口 |
| `src/control/appearance.rs` | 四套色板 `DeckPalette`、莱茵生命调色、shadcn 主题与字体安装、圆角/直角几何、对比度测试 |
| `src/control/shell.rs` | 深色编号侧轨、顶栏状态簇/主题循环/拖拽窗口按钮、底栏、页头、编辑器网格 |
| `src/control/words.rs` | 词表页：KPI 磁贴、搜索/键盘/清空、筛选 Tabs、虚拟化行（Checkbox + 展开明细） |
| `src/control/cards.rs` | 卡片页：实时预览（真实 `PreviewCard`）、字号 Slider/Draft 步进、上屏队列 |
| `src/control/plans.rs` | 排期页：四磁贴、状态分组、Switch 启停、展开明细、已结束折叠 |
| `src/control/settings.rs` | 设置页：四主题、圆角/直角、行为、会话/关于/诊断 |
| `src/control/dialogs.rs` | 导入错误、导入冲突、首次收进托盘定位提示三个模态弹窗；固定高度右对齐操作条、冲突正文滚动与提示的三个按钮 |
| `src/control/kit.rs` | 自绘文本/卡片/徽标/图标/键盘焦点/网格工具 |
| `src/control/motion.rs` | 轻量动效原语：缓出曲线、可重定向 tween、一次性 burst、按压衰减、颜色过渡与扫光；7 项单测 |
| `src/control/tests.rs` | 无头事件级 UI 回归 Harness 与测试 |
| `src/config.rs` | `CornerStyle` / `corner_style` 读写；`tray_hint_seen` 一次性提示标记（旧配置缺省为 false） |
| `src/theme.rs` | 浮窗词卡的第四主题 `ThemeKind::Rhine` |
| `src/app.rs` | 接入 `sync_appearance`、真实 `PreviewCard`、QA 帧导出；首次关闭到托盘时置 `tray_hint`，处理提示的三个出口并写入 `tray_hint_seen` |
| `src/window.rs` | QA 隐藏窗口时的 `with_visible(false)`；正常路径不变 |
| `src/qa.rs` | 仅环境变量触发的隐藏帧导出与 QA 预置（含 `NAV_AT` 定时切页、`CONFLICT` 冲突样例注入、`TRAY_HINT` 定位提示），不属于正常业务路径 |
| `src/lang.rs` | 新增文案的英文条目 |
| `Cargo.toml` / `Cargo.lock` | eframe/egui 升级到 0.38.1；加入 shadcn-egui 0.10.1、image（PNG QA 导出） |

## 复现截图

`LEXIDECK_QA_HIDDEN=1` 要求 release exe 放在带 `lexideck.json` 与 `设置.txt` 的独立目录里（例如 `ui-demos/real-panel/qa/<变体>/`）。
`LEXIDECK_QA_PAGE=words|cards|plans|settings` 选择起始页，`LEXIDECK_QA_SELECT=7` 预置已选条数（仅内存），
`LEXIDECK_QA_EXPAND=abandon` 可预展开某行，`LEXIDECK_QA_FRAMES=80` 是静帧前等待帧数（让动效落定）。
`LEXIDECK_QA_NAV_AT=30@cards` 在绘制前第 030 帧切到卡片页，用来逐帧重拍动效：把 `LEXIDECK_QA_FRAMES` 依次设为
29..45 即可重跑 `motion/` 的证据；不设这些变量时与正常启动完全一致。
`LEXIDECK_QA_CONFLICT=1`（必须同时 `LEXIDECK_QA_HIDDEN=1`）注入一条固定冲突样例，只替换传给
`control::draw` 的展示数据，用来拍 `import-conflict-*.png`；不会创建导入会话，也不读写主库。
`LEXIDECK_QA_TRAY_HINT=1`（必须同时 `LEXIDECK_QA_HIDDEN=1`）只把传给 `control::draw` 的
`tray_hint` 显示标志置真，用来拍 `tray-hint-*.png`；不会注册托盘图标、不会修改 `设置.txt`
或改变关闭行为。
这只用于验收，正常双击启动不读取这些变量。
