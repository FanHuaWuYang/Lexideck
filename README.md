# Lexideck

> **关于内容来源**：本仓库的代码、注释与文档由慕言（FanHuaWuYang）与 AI 助手协作完成 ——
> 大部分代码和文字是 AI 生成的，需求、设计取舍与最终定稿由本人负责。
> 请按「AI 写初稿 + 人工定稿」来看这份仓库；**遇到与设计文档（`AGENT.md`、`Lexideck.md`）
> 不一致的地方，以那两份为准。**

装在班级电子一体机上的**英语词卡看板**：一个控制面板统一管理多个无边框悬浮窗，上课时把英语老师准备好的内容显示在屏幕上。

> **架构原则**：程序只负责显示，内容全在外部文件里。
> 老师给一份词表文件，它就照着显示；换内容 = 换文件，不用重新编译、不用改程序。

> **2026-12-20 · 控制面板重构（CONTROL DECK）**：控制面板已换用
> `eframe / egui 0.38.1 + shadcn-egui 0.10.1` 实装，融合 LATTICE 的浅色圆角卡片与
> COMMAND DECK 的编号轨道/制图细节；新增「圆角 / 直角」切换与第四套「莱茵生命」主题。
> 该主题在 2026-12-21 按参考图校准为**浅米纸底 `#ECE8E4` + 青柠点睛 `#A6DB24`**。
> 2026-12-26 又补入一层真实控制面板动效：切页、侧轨、行反馈、计数滚动、主操作扫光与底栏反馈；
> 并重导全部 23 张 release 截图与切页 GIF。动效不改业务状态，静息即停。
> 以上改动随 **v0.3.0** 发布。
> 截图、设计取舍、测试与产物指纹见 [`docs/control-deck/README.md`](docs/control-deck/README.md)。

> **2026-12-27 · 托盘图标定位提示**：Windows 11 默认把新托盘图标收进 `^` 折叠区；首次关闭到托盘前
> 现在会先说明图标位置，并提供「打开任务栏设置 / 暂不隐藏 / 收进托盘」三个选项（确认后只提示一次）。
> 已复核最终 release 为未签名文件：在普通文件夹能正常登记托盘，Defender 实扫无威胁、无拦截记录；
> 未关闭安全防护或添加自签名证书。详见 [`docs/control-deck/README.md`](docs/control-deck/README.md)。

- 设计与调研记录：`Obsidian/Novawiki/concepts/教室单词悬浮窗-设计记录.md`
- 技术路线调研报告：`Nova/07_报告/reports/教室一体机英语单词悬浮窗-技术路线调研-2026.09.17.md`
- 最早的一句话想法：`IDEA.md`
- 产品目标与形态（要做什么）：`AGENT.md`
- 开发规范（分支 / 提交 / 发布）：`CONTRIBUTING.md` · 版本变化：`CHANGELOG.md`
- 上传 GitHub 的操作步骤：`docs/GitHub上传步骤.md`

## 当前状态（2026-10-02 更新：P3 完成）

**P1 已完成**（词库 / 导入 / 词表管理 / 卡片区块）、**P2 已完成**（展示时间引擎 + 面板三块重写：
策略 / 卡片 / 设置）、**P3 已完成**（分支 `feat/p3-tray`）：托盘驻留 + 关闭行为、开机自启、
单实例、关于，四项都在真机上实测过（注册表开关读写、收进托盘后二次启动唤回、指向旧位置后重写）。
逐项记录（做了哪些、审查发现的问题与处置、验证方式、遗留项）见 `docs/开发记录-P1.md`、
`docs/开发记录-P2b.md` 与 `docs/开发记录-P3.md`；方案见 `docs/P3-实施方案.md`。

- **数据**：`lexideck.json`（唯一主库）· `设置.txt`（人的偏好）· `状态.json`（运行态，记被永久关闭的策略）
- **展示时间**：一个词可以有多段日期；同一天多段生效就全部显示，没有生效段就是空白（不沿用上一批）
- **控制面板**（主窗口）= 四个板块：词表 / 卡片 / 策略 / 设置；随窗口宽度自适应，控件按触摸加大
- **悬浮窗**（可开多个）= 纯展示：无边框、可拖拽、默认置底，可切「置顶 ＋ 鼠标穿透」
- 版式与入场动画自 9-25 冻结（直角控件 · 白底卡片 · 右侧 2.2% 色条 · 闪烁 + 色块滑出）

| 文件 | 作用 |
|---|---|
| `src/deck.rs` | 词库数据模型 + 格式校验 + 合并计划 |
| `src/schedule.rs` | 展示时间引擎：多日期段解析、按天生效集合、`状态.json` |
| `src/library.rs` | 主库读写、旧 `词表.json` 一次性升级、主库不可信标记 |
| `src/import.rs` | 导入会话（解析 → 校验 → 分类 → 问冲突 → 提交）与结果清单 |
| `src/card.rs` | 卡片内容与版式（六个区块，可关闭默认展示） |
| `src/control.rs` + `src/control/` | 控制面板 UI（实装版）：外壳、四页、两种弹窗、色板/主题/字体与无头事件测试 |
| `src/app.rs` | 应用状态机 + 悬浮窗 viewport 管理 + 平铺 |
| `src/float.rs` | 悬浮窗渲染（内容 + 入场动画覆盖层） |
| `src/anim.rs` | 入场动画（flashing 节奏 / easeOutExpo / 状态机） |
| `src/icons.rs` | 面板图标的矢量绘制（不依赖图片素材） |
| `src/theme.rs` | 四套浮窗词卡配色：纯白（默认）/ 浅青 / 黄黑 / 莱茵生命 |
| `src/config.rs` | 设置读写（exe 同目录 `设置.txt`，写失败静默） |
| `src/util.rs` | 宽容读文本（BOM / GBK）与文件时间戳 |
| `src/window.rs` | 主窗口 / 悬浮窗 viewport 定义 |
| `src/tray.rs` | 托盘图标（`tray-icon`）+ 左键切换 / 右键开菜单的事件通道 |
| `src/menu.rs` | 自绘托盘右键菜单（系统原生菜单会冻住主循环） |
| `src/autostart.rs` | 开机自启（写当前用户 `HKCU\...\Run`，事实以注册表为准） |
| `src/single.rs` | 单实例（命名互斥体判重 + 命名事件把已有窗口唤到前台） |
| `src/main.rs` | 入口 |

## 怎么跑

```bash
cargo run --release     # 控制面板 + 已启用的悬浮窗
cargo test              # 108 个测试（含动效时序、面板无头事件级 UI 回归、色板对比度、配置往返与既有业务测试）
```

数据都写在 exe 同目录：主库 `lexideck.json` + 设置 `设置.txt`。`设置.txt` 首次运行就会生成；
主库在**第一次导入词表**时生成（在那之前面板里就是空库）。
换内容走面板导入，不需要手动改文件。

## 技术选型（已定）

Rust + **eframe / egui 0.38.1**（glow / OpenGL 后端）+ **shadcn-egui 0.10.1**（仅控制面板组件与主题），绿色单 exe。理由：只有 egui 把「无边框 + 逐像素透明 + 置顶 + 拖拽 + 运行时可切换鼠标穿透」全做成了现成 API，其余框架要么缺、要么得自己写 Win32；面板层选 shadcn-egui 是因为它与现有 egui 状态机同栈、改造成本最低。

## 已经踩过并解决的坑

1. **eframe 0.36 的 API 变了**：`App` trait 的必需方法是
   `fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)`；
   多窗口的 viewport 回调同样直接给 `&mut Ui`（`|ui, class|`，不再是 `&Context`）。
   照网上教程写会编译失败。

2. **默认编译会依赖 `VCRUNTIME140.dll`**：教室机器没装 VC++ 运行库就直接打不开。
   `.cargo/config.toml` 里的 `+crt-static` 解决 —— 要在项目一开始就加。

3. **中文字体**从 `C:\Windows\Fonts\msyh.ttc` 读；**雅黑不含国际音标字符**
   （`ə` `ˈ` 会变方块）→ 字体回退链：雅黑 → Segoe UI → Arial。

4. **多个悬浮窗**用 `show_viewport_immediate` + 每个窗独立的 `ViewportBuilder`；
   置顶切换用 `send_viewport_cmd_to` 对每个窗单独发送。

5. **`App::ui` 只对根 viewport 调用，绝不能用「画布尺寸」判断当前在画哪个窗口**
   （2026-09-25 排查后修正）。曾经在 `ui()` 里用 `w≈600 && h≈560` 猜「这一 pass 是控制面板」，
   想拦住「面板被画进悬浮窗」——实测那段判断是**死代码**：`App::ui` 每帧只被调用一次，
   且只带根窗口的 Ui（实测日志连续 249 帧全是 `viewport_id=ROOT / 600×560`）。
   而它一旦因面板被拖动改过尺寸而失配，后果正是它想防的那件事：整幅控制面板按面板版式
   被压进悬浮窗的小画布（字挤成一团、词卡正文被盖掉）。**正确写法**：

   ```rust
   if ui.ctx().viewport_id() != egui::ViewportId::ROOT { return; }
   ```

   `ctx.viewport_id()` 是 egui 给的权威身份，任何窗口尺寸下都不会误判。
   悬浮窗的画面只由 `show_viewport_immediate` 的回调闭包（`float::draw`）负责。

6. **`Painter::galley` 的 `fallback_color` 不是「文字颜色」**：排版时
   `Painter::layout(text, font, color, wrap)` 已经把颜色烘进 galley 了，
   `galley(pos, g, fallback)` 的第三个参数只在字形颜色是占位符时才生效。
   把回退色临时改成 `Color32::RED` 调试，正文**不会**变红，只有占位字形会——
   想改文字颜色要改排版那一侧。

7. **⭐ 词卡排版必须在悬浮窗自己的 pass 里做**（2026-09-25 真正的主 bug，冷启动"乱字"的根因）。
   `card::plan` 早期是在主窗口（控制面板）那一 pass 里用 `ctx.layer_painter(...)` 预先排版，
   把排好的 `Galley` 存起来，再拿到悬浮窗的 pass 里绘制。**这是错的**：galley 里的字形
   UV 绑定的是「排版那一刻」的字体图集状态，隔一个 pass 才真正画出来，字形就取错了位置。
   症状非常有辨识度：

   - **行位置、行高、字号、颜色全对**，但**每个字都是错的形状**（用户描述"乱字"）
   - 文字的**抗锯齿过渡像素几乎消失**（实测 712 个纯色 vs 1493 个过渡，比值接近 0）
   - **随便点一下控制面板就正常**——因为交互触发了重绘，galley 在正确的 pass 里重排
   - 冷启动必现、稳定复现（不是偶发）

   **修法**（`app.rs`）：计划改为**惰性重建** —— `FloatWin::plan_dirty` 置脏后，
   在 `show_viewport_immediate` 的回调闭包里调 `card::plan(ui.ctx(), ...)`，
   排完顺便 `ViewportCommand::InnerSize` 调窗口大小。绝不在别的 pass 里预排。
   修复后实测：词头清晰可辨、过渡/纯色比 = 4.04。

8. **悬浮窗的入场动画必须由悬浮窗自己驱动**（2026-09-25 冷启动排查结论）。
   两个坑叠在一起：

   - **计时起点错了**：在 `spawn_float` 里 `anim.play()` 就开始计时，但窗口从创建到
     真正出现在屏幕上还有几百毫秒延迟 —— 等画面出来，0.70s 的闪烁段已经跑掉三分之一。
     改成窗口**第一帧真正画出来**时才启动计时（`FloatWin::replay_anim` /
     `start_anim_if_pending`）。
   - **帧率靠别人施舍**：`float::draw` 里只判断动画在播，重绘却依赖根窗口（控制面板）
     的节奏 —— 而面板常态节流是 **300ms 一帧**。面板一慢下来，浮窗动画就一顿一顿地停在
     半路，**必须点一下面板触发重绘才继续**（这是"点一下就好了"的另一个来源）。
     改成在 `float::draw` 里直接
     `ctx.request_repaint_of(ctx.viewport_id())`，让浮窗自己给自己要下一帧。

   实测（冷启动逐帧抓屏）：窗口 0.92s 出现 → 闪烁 → 扫出 → **2.63s 静止**，全程自驱。

9. **「收进托盘」不等于「窗口不见了」**（2026-10-02 慕言真机反馈）：把窗口挪到屏幕外之后，
   任务栏按钮会一直留着 —— 窗口在 Win32 眼里仍是「可见」态，而 winit 给普通顶层窗口加了
   `WS_EX_APPWINDOW`，等于强制进任务栏（实测面板样式 `0x00040110`）。修法：收进托盘时置
   `WS_EX_TOOLWINDOW`、清 `WS_EX_APPWINDOW`（唤回时反过来），改完必须发一次
   `SWP_FRAMECHANGED`，否则 Explorer 不重新评估、按钮赖着不走。**注意**：不能改成隐藏窗口
   （见 `docs/开发记录.md` §3.1：eframe 对不可见窗口会走一条没登记事件循环上下文的旁路，
   建新浮窗时直接崩）。egui 0.36 的 `ViewportCommand` 里没有 Taskbar 变体；`with_taskbar(false)`
   虽然有实现（egui-winit 会接住、映射到 winit 的 `with_skip_taskbar`），但 winit 在 Windows 上
   走 `ITaskbarList::DeleteTab`、且时机在窗口置可见之前，**实测不生效** —— 窗口建出来一律带
   `WS_EX_APPWINDOW`（2026-10-17 评审更正：早先写的「eframe 压根没实现」不成立，
   **别把 `with_taskbar(false)` 当死代码删掉**，它至少在建窗那一刻还摘过一次）。
   所以卡片同样一直挂在任务栏上（实测四种层级/穿透组合全中），修法见坑 11。

10. **托盘图标「没出现」要分两种**（2026-10-02 更正）：① 图标加成功了、只是 Win11 把它放进右下角
    `^` 折叠区（默认不进常驻区；**每个不同路径的 exe 在系统里算一个单独的图标**，换目录/换机器都
    要重新放一次）；② **`NIM_ADD` 真的失败了** —— 这一种以前会被误判成 ①。怎么分辨（要真证据）：
    - **进程里有 `tray_icon_app` 隐藏窗口 ≠ 图标加成功**：那是 crate 建宿主窗口的产物，`NIM_ADD`
      返回 FALSE 时窗口照样在。**这条曾经把判断带偏**；
    - 看 `HKCU\Control Panel\NotifyIconSettings` 有没有**这个 exe 路径**的条目：新加一个图标必然
      当场生成一条（用 .NET `NotifyIcon` 做过对照实验）⇒ **没有条目 = 从没加成功**，不是被折叠；
    - 也可以直接问外壳：对 crate 的 `TrayIcon` 调 `rect()`（内部带正确 `(hWnd, GUID)` 做一次
      `Shell_NotifyIconGetRect`），返回 `None` 就是外壳不认这个图标。**注意**：`rect()` 成功只代表
      「外壳登记了」，不代表用户看得见（Win11 溢出区里也会返回折叠按钮附近的矩形）。
    失败时 crate 的报错原文会写在面板底部状态栏里，并且会自动重试（前几次每 2 秒、之后每分钟一次；
    以前是「失败不重试」，一次瞬时失败就整轮没图标）。想让图标常驻：`设置 → 个性化 → 任务栏 →
    其他系统托盘图标` 里打开它（面板设置页给了「打开任务栏设置」按钮直达）；实在找不到图标也不怕
    —— 再双击一次 exe 就能把面板唤回来。
    - **还有第三种，也是最坑的**（2026-10-02 追加；**2026-12 已查明**）：`build()` 返回成功、
      **外壳却根本没登记** —— 注册表无条目、`GetRect` 也问不到。根因不在应用里：**当前仓库所在的
      工作区被本机的沙箱/安全工具限制，凡「可执行文件位于工作区目录内」的进程都会拿到受限 token**
      —— 最小探针实测该 exe 调 `Shell_NotifyIcon(NIM_ADD)` 直接返回 FALSE、
      `GetLastError = 5 (ERROR_ACCESS_DENIED)`，连 `%TEMP%` 写文件都被拒；同一份 exe 拷到工作区外
      立刻正常。因此：
      - 调试期把构建产物放到工作区外再跑，例如 `$env:CARGO_TARGET_DIR = "$env:TEMP\lexideck-target"`，
        或把 exe 拷到 `%TEMP%` 运行；
      - 同一原因也会让本沙箱里的 `cargo test` 出现「写临时文件失败」的**假红**（把测试 exe 拷到
        工作区外跑是全绿的）；
      - 应用侧不再自己猜原因：建完图标后**回问外壳**（改用 crate 的 `TrayIcon::rect()`，一次调用、
        带正确身份），确认到了才报「已注册」，没确认就如实报「图标没进通知区」+ 自动重试，
        并把诊断写进程序同目录的 `托盘诊断.log`（release 也写，`eprintln` 在发布版没人看得到）。
    - **2026-12-27 复核（未签名 / SmartScreen / Defender）**：最终 release 的 Authenticode 状态是
      `NotSigned`、文件没有 `Zone.Identifier`；Defender 实时保护开着、没有受控文件夹访问或 ASR 规则，
      `MpCmdRun.exe -Scan -ScanType 3` 实扫该 exe 输出 `found no threats`（退出码 0），
      Defender 事件日志也没有 lexideck 检出。把**同一份未签名 exe** 复制到 `%TEMP%` 的独立目录运行，
      `托盘诊断.log` 只有创建记录、没有自检失败，`NotifyIconSettings` 出现对应 exe 路径条目；
      图标就在 Win11 的 `^` 溢出面板里（实拍确认），左键点击可切换面板显隐，再次启动 exe 也能唤回。
      所以**未签名不是托盘没出现的原因**：SmartScreen 只可能在带 MOTW 的下载文件启动前弹信誉提示，
      不会在进程启动后拦截托盘注册。首次关闭现在会先显示定位提示，避免 Win11 的默认折叠看起来像
      「程序关没了」。未签名版本若要在分发时减少 SmartScreen 启动提示，仍需可信代码签名证书与信誉积累，
      这与本次托盘修复独立。

11. **浮窗（卡片）也会挂在任务栏上**：与坑 9 同一根因 —— `with_taskbar(false)` 实测不生效
    （映射到 winit 的 `with_skip_taskbar`，走 `ITaskbarList::DeleteTab` 且时机在置可见之前；
    2026-10-17 评审更正，不是「eframe 没实现」），`float_viewport` 里那句是摆设，卡片建出来
    照样带 `WS_EX_APPWINDOW`。卡片是 eframe 动态建的、内部拿不到句柄，于是每帧按标题
    `词卡 #n` 用 `FindWindowW` 找回来再改样式（`window::ensure_no_taskbar_hwnd`；托盘菜单同理，
    走 `ensure_no_taskbar_by_title`）。**别记「改过没有」**：卡片隐藏后重新显示时窗口会被
    **重建**，记标记会漏掉新窗口；改成每帧一次廉价自查（读样式，不对才写），且**一张卡每帧
    只查一次句柄、任务栏/触摸/拖拽三处共用**。实测四种层级/穿透组合下卡片都是 `TOOLWINDOW`、
    不占任务栏，而面板保持 `APPWINDOW`（它在任务栏上是对的）。

## 复现体积数字

```bash
cargo build --release
ls -l target/release/lexideck.exe
```

当前 exe 约 **6 MB 量级**（每次构建的实际字节数由 CI 打印在日志里）；二进制里 `VCRUNTIME140` 出现 **0 次**（这一条由 CI 自动卡住）。用 dumpbin（VS BuildTools）可看完整依赖清单：只应出现系统 DLL。
