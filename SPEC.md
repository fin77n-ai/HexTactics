# HexTactics（海斗战棋参谋）— Windows 落地施工总蓝图（Matt Pocock 体系审定终版 v2.3）

> **目标读者**：Windows 端 AI 编码 Agent（Optimus / Claude Code / Codex）及项目主理人  
> **核心灵魂**：用《炉石传说·酒馆战棋》Tier7 / Firestone 的**动态流派导航状态机（Comp Guide）**重构《英雄联盟·海克斯大乱斗（海斗 / ARAM: Mayhem）》桌面助手——第 1 张卡找“流派定海神针”，锁流派后动态重算后续联动拼图与出装轨道，并结合敌方 5 人实时装备动态插队反制装。  
> **技术栈底座**：`Rust (2024 Edition) + Tauri v2 + React 19 + TypeScript + Tailwind CSS`（体积 < 10 MB，零广告、零积分墙）  
> **首版战场范围**：国服简体中文（`zh_CN`）+ 无边框窗口模式（中心 `16:9` 虚拟视口自适应 `1080p / 2K / 4K / 21:9 带鱼屏`）

---

## 0. 安全高压线（ACE & Riot Vanguard 保号祖训）

国服同时运行 **腾讯 ACE（Anti-Cheat Expert）** 与 **Riot Vanguard（Ring 0 内核驱动）**。任何代码提交与打包前必须通过 `scripts/check-anticheat-safety.ps1` 静态 + 二进制导入表门禁，严守 **“五不沾”铁律**：

1. **零提权**：Manifest 严禁声明 `requireAdministrator` 或 `uiAccess="true"`，100% 普通用户态（Medium Integrity）运行。
2. **零进程/内存触碰**：严禁调用 `OpenProcess`、`NtOpenProcess`、`ReadProcessMemory`、`WriteProcessMemory`、`CreateRemoteThread`、`VirtualAllocEx`、`CreateToolhelp32Snapshot`、`EnumProcessModules`，且严禁引入底层封装上述 API 的第三方 crate（如 `sysinfo`、`proc-mem`、`dll-syringe`）。**特别注意：国服 WeGame 常以管理员权限拉起 `LeagueClientUx.exe`，严禁枚举其命令行参数！**
3. **零图形注入**：严禁 Hook DirectX / DXGI `Present` 交换链（禁 `hudhook`、`retour`），严禁注入任何 DLL。
4. **零键鼠钩子与代操**：严禁调用 `SetWindowsHookEx`、`SetWinEventHook`、`GetAsyncKeyState`、`SendInput`、`mouse_event`、`keybd_event`（禁 `rdev`、`device_query`、`enigo`）。全局快捷键仅允许通过 `tauri-plugin-global-shortcut`（底层走合法的 Win32 `RegisterHotKey`），且**严禁绑定裸 `F1~F5` / `F9`（避免吞掉 LOL 原生切队友视角与锁屏热键）**，统一使用 `Alt+...` 组合键。
5. **零全屏画布拖帧、无焦点抢夺 & Alt-Tab 自动隐身**：
   * 严禁创建铺满 4K 全屏的透明 WebView；仅创建 **2 个紧凑包围盒窗口**（`cards-hud` 选卡顶栏 + `tactics-drawer` 右侧流派抽屉），统一调用 Windows 10 2004+ 原生 API `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)`（`0x00000011`）——由 Windows DWM 合成器在抓屏层天然隐去自身悬浮窗，**无需手工涂黑矩形，零遮挡、零掉 `1% Low` 帧率**。
   * **`cards-hud` 点击防冲突设计（彻底规避 `tauri#15947` 黑框闪烁）**：`cards-hud` 固定为仅 `48px` 高的紧凑顶栏，精准锚定在拳头原卡正文**上方**（`config/rois.json` 的 `hud_anchor`），挂载 `WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE` 且**不挂载 `WS_EX_TRANSPARENT`**——因此顶部 `[点此锁卡]` 按钮永远原生可点且绝不抢占游戏焦点，完全无需动态切换 `set_ignore_cursor_events`，且永不遮挡下方拳头原生卡片点击区。
   * **零钩子 `Alt+Tab` 自动隐身**：后台每 `300ms` 轮询纯用户态只读 Win32 API `GetForegroundWindow()`（零 `SetWinEventHook` / `SetWindowsHookEx`）；仅当前台窗口为 LOL 游戏窗、`HexTactics-CardTestBench` 或本软件自身悬浮窗时显示浮窗，切屏到微信/浏览器瞬间自动隐藏。
6. **数据纯净铁律（Pure `aram-mayhem` Only）**：**严禁混入常规极地大乱斗（`mode=aram`）数据，所有梯度、出门装、加点与海克斯数据必须 100% 源自海克斯大乱斗（`aram-mayhem`）模式**。`scripts/validate-data.ps1` 与前端 `statsLoader.ts` 均已内置结构化门禁：若检测到 `data/opgg/aram_champions.json` 或 `meta.mode != "aram-mayhem"` 立即硬性报错拦截。

---

## 0.5 v2.3 已预置就绪资产清单 (Pre-Built Assets Ready for Windows)

本工程包在打包前已在 macOS 端完成全部纯海克斯大乱斗数据校验与前端/策略大脑构建验证，**今晚 Windows 端 Agent 严禁推倒重写以下已就绪资产**：

- **`data/aramhex/`**：国服 1566 万场海克斯大乱斗底座数据（含全文件 SHA256 校验与反推生成的 `item_recipes.json`）。
- **`data/opgg/mayhem_champions.json`**：OP.GG 全球纯海克斯大乱斗（`mode: "aram-mayhem"`）全 **173/173** 英雄数据（海斗梯度 `tier/rank`、召唤师技能、`0:00` 出门装、推荐鞋、加点顺序、全球海斗 Top 10 海克斯双服认证与 129 条中文补充装备字典）。
- **`data/comp_tracks.json`**：经国服 16.24 字典 100% 校验的 **26 大中文战棋流派轨道（CompTracks）** 与全局破钢/重伤/眼泪反制规则。
- **完整 `src/` 前端与纯函数策略引擎（`React 19 + TypeScript + Tailwind v4 + Vitest`）**：
  - `src/engine/tacticsEngine.ts` + `9/9` 确定性 Vitest 单测全绿；
  - **v2.4 三无极简半透明 HUD 规范**：零花哨渐变/发光/装饰框、零 `backdrop-blur`（避免技能/雪球糊屏与 WebView2 DWM 拖帧）、统一真半透明底 `rgba(10,12,16,0.42)`（支持 `30%/45%/65%` 一键切换）+ 锐利 `text-shadow`。
  - 已支持 `?window=cards-hud`（`28px` 极薄单行选卡提示条）、`?window=tactics-drawer`（右上角 `215px` 宽自适应高度 5 行紧凑工作条，停靠于 KDA 下方/小地图上方，支持 `Alt+H` 收起为 `64×22px` 标签）与 `/` 极地大乱斗 16:9 交互沙盒。
- **今晚 Windows Agent 唯一施工范围**：仅需构建 `src-tauri/`（`WGC` 黄框守卫抓屏 + `WinRT OCR zh-CN` + `2999 LiveClient` 自签名 HTTPS 轮询 + `WS_EX_NOACTIVATE / WDA_EXCLUDEFROMCAPTURE` + `GetForegroundWindow()` 前台自动隐身 + `Alt+1..4 / H / E` 全局热键）并对接 `tauri.conf.json`！

---

## 1. 领域词表（Domain Glossary — `domain-modeling` 标准）

全仓 Rust 结构体、TS 类型、`data/comp_tracks.json` 与单测必须严格统一以下词汇，禁止混用模糊词：

| 术语（代码类型名） | 中文名 | 精确定义 |
| :--- | :--- | :--- |
| **`OfferFrame`** | 候选卡帧 | 局内弹出的海克斯选择界面快照（兼容经典 **3 选 1** 与新图 **4 选 1**，含边框阶位 `Silver / Gold / Prismatic` 及开局全棱彩标记 `is_opening_prismatic`）。 |
| **`OwnedAugments`** | 已持有海克斯集 | 本局当前玩家已确认落袋的海克斯有序列表（最多 4～6 枚），作为驱动流派锁定的核心状态源。 |
| **`CompTrack`** | 流派轨道 | 类似酒馆战棋的“阵容成型导航线”。由 1 张或多张核心海克斯锚定的构建轨道（定义于 `data/comp_tracks.json`，含起手过渡件、核心三神装、备选池与技能加点偏移）。 |
| **`PivotEnabler`** | 流派转职核 | 第 1～2 轮拿到即可重塑英雄机制的质变海克斯（如 `1029 虚幻武器`、`1015 死亡之环`、`1134 亮出你的剑`、`3086 小蜜蜂！！！`、`3081 命运之武器`）。路人裸胜率可能被错误出装拉低，但在配对 `CompTrack` 下上限极高。 |
| **`SynergyPiece`** | 联动拼图 | 单卡裸胜率平庸，但在当前已激活的 `CompTrack` 下产生乘算质变的组件海克斯（UI 标金色 `联动拼图` 角标）。 |
| **`AntiTrapRule`** | 互斥防呆锁 | 一旦持有特定海克斯或装备即触发的硬性排斥规则（例：持有 `1004 回归基本功` 锁死大招后，直接拉黑 `6696 公理圆弧`、`3118 残疫` 及一切大招收益类海克斯；未叠满女神泪严禁推荐第二件眼泪装）。 |
| **`BoardSnapshot`** | 十人盘面快照 | 从 `https://127.0.0.1:2999/liveclientdata/allgamedata` 只读获取的敌我 10 人英雄、实时装备栏、KDA、`isDead` 阵亡状态、游戏时长与本人当前金币 `current_gold`。 |
| **`CounterTrigger`** | 敌方针对触发器 | 基于敌方 5 人实时成装与发育触发的动态插队规则（例：敌方 ≥ 2 件心之钢/狂徒触发破败/百分比破甲插队；敌方高回复英雄超神且己方 0 重伤装时触发 800 金小重伤顶格闪烁）。 |
| **`GrayscreenBrief`** | 灰屏泉水简报 | 玩家 `isDead == true` 回泉水瞬间，读取当前目标下一件核心成装在 `data/aramhex/item_recipes.json` 中的反向合成散件表，结合 `current_gold` 贪心筛出的“当前手头金币立刻能买的散件组合”。 |

---

## 2. 深度模块与接缝设计（Deep Modules & Seams — `codebase-design`）

全系统砍除一切单用途冗余接口，收敛为 **3 个高杠杆深度模块 + 1 个轻量会话编排器（`AppSession`）**：

```
                   UserCommand (Alt+1..4 锁卡 / Alt+R 重扫 / 切分段口径)
                                      │
                                      ▼
┌─────────────────────────────────────────────────────────────────────────┐
│ 1. GameSensor (感知深模块 — 内部独立线程采集，对外非阻塞 mpsc 吐事件)    │
│ Seam: trait ObservationSource {                                         │
│   fn try_poll(&mut self) -> Vec<GameEvent>;                             │
│   fn trigger_rescan(&mut self);                                         │
│ }                                                                       │
│  ├─ Adapter A: WindowsLiveSensor (2999 HTTPS只读 + WGC窗口抓屏 + OCR)   │
│  └─ Adapter B: FixtureReplaySensor (本地截图+JSON回放，免开游戏跑全链路)│
└─────────────────────────────────────┬───────────────────────────────────┘
                                      │ GameEvent
                                      ▼
┌─────────────────────────────────────────────────────────────────────────┐
│ 2. AppSession + TacticsEngine (纯内存状态归约 + 战棋策略纯函数核心)      │
│  • MatchState::apply(SessionInput) -> 维护英雄、轮次 r、OwnedAugments   │
│  • TacticsEngine::evaluate(&MatchState, &StatsDb) -> TacticalPlan       │
│    (100% 纯函数，零系统/网络依赖，单测直接断言结构体与黄金 JSON 快照)    │
└──────────────────────┬───────────────────────────────┬──────────────────┘
                       │ TacticalPlan                  │ 边缘事件 (开局/灰屏)
                       ▼                               ▼
┌─────────────────────────────────────┐ ┌─────────────────────────────────┐
│ 3A. OverlayPresenter (双紧凑窗渲染) │ │ 3B. ByokAdvisor (可选异步嘴替)  │
│  • cards-hud (48px 顶栏，原生可点)  │ │  • 默认关闭；填 Key 后仅在开局  │
│  • tactics-drawer (右侧3段式抽屉)   │ │    与阵亡灰屏时异步流式推 2 句  │
└─────────────────────────────────────┘ └─────────────────────────────────┘
```

### 经对抗式评审（Adversarial Review）锁定的 5 个关键技术闭环

1. **【闭环 A】`2999` 不返海克斯且禁用鼠标钩子，怎么知道玩家每轮到底选了哪张卡（`OwnedAugments`）？**
   * **主通道（零钩子瞬时确认）**：`cards-hud` 仅 `48px` 高、锚定在原卡上方 `hud_anchor`（挂载 `WS_EX_NOACTIVATE | WS_EX_TOPMOST`，**无 `WS_EX_TRANSPARENT`**），每个候选徽章带 `[点此锁卡 / Alt+1..4]` 按钮，点击或按 `Alt+1/2/3/4` 绝不抢占游戏焦点、彻底规避动态切换穿透引发的 `tauri#15947` 黑框闪烁，一键将该卡写入 `OwnedAugments` 并立即收起选卡浮窗、刷新右侧流派轨道。
   * **自动视觉兜底 + 防摇骰子跳轮（Reroll Guard）**：若玩家直接点了游戏内原卡而未按 `Alt+1..4`，当检测到 `OfferFrame` 消失 `400ms` 后：
     * 若 `25 秒` 内再次弹出新的 `OfferFrame`，判定刚才点的是**刷新骰子（Reroll）**，保持当前轮次 $r$ 不递增、直接替换候选卡推荐！
     * 否则抓拍左下角 HUD 已拥有海克斯小图标槽位，与上一帧 `OfferFrame` 候选集比对确认落袋海克斯。

2. **【闭环 B】国服 `2999` 自签名 HTTPS 陷阱与免提权英雄锁定**
   * 拳头局内接口真实协议是 **`https://127.0.0.1:2999/liveclientdata/allgamedata`（强制 HTTPS + Riot 自签名根证书）**，开发测试支持通过环境变量 `HEXTACTICS_LIVECLIENT_URL` 指向本地 `mock-liveclient.ps1`（`http://127.0.0.1:12999/liveclientdata/allgamedata`）。Rust 侧专用 `reqwest::Client` **必须仅针对 `127.0.0.1` 开启 `.danger_accept_invalid_certs(true)`**！
   * 局内直接通过 `activePlayer.summonerName`（或 `riotId`）匹配 `allPlayers` 锁定当前玩家所选英雄、实时 6 格装备、`isDead` 与 `currentGold`（无需管理员权限、无需碰 WeGame 拉起的 `LeagueClientUx.exe` 进程）。若遇极端网络代理占端，支持在右侧抽屉手动点选本局英雄兜底。

3. **【闭环 C】`16:9` ~ `21:9` 带鱼屏 & 高分屏零校准归一化公式 + 首局热微调 SOP**
   * LOL 局内选卡弹窗在 `21:9`（如 `3440x1440`）下**不会横向拉伸**，而是以窗口高度 $H$ 为基准维持中心 `16:9` 安全区等比渲染！
   * 先通过 `DwmGetWindowAttribute(game_hwnd, DWMWA_EXTENDED_FRAME_BOUNDS)` 获取游戏物理矩形 $(W, H)$，所有 `config/rois.json` 裁剪框统一基于**中心 `16:9` 虚拟视口**换算：
     $$\text{virtual\_w} = \min\left(W,\ H \times \frac{16}{9}\right),\quad x_{\text{phys}} = \frac{W - \text{virtual\_w}}{2} + x_{\text{norm}} \times \text{virtual\_w},\quad y_{\text{phys}} = y_{\text{norm}} \times H$$
   * 下发给 Tauri 窗口定位时，再除以当前显示器 `scale_factor` 转为 `LogicalPosition`，一次写对通杀 `1080p / 2K / 4K (150% DPI) / 21:9`。
   * **3 步首局真机微调 SOP**：①真机弹出选卡时运行 `scripts/test-vision-roi.ps1 -CaptureTarget LiveGame`；②打开生成的 `annotated.png` 检查绿框是否紧贴标题与边框；③若存在像素微偏，直接微调 `config/rois.json` 对应比例（运行时热重载，**零 Rust 重编译**）。

4. **【闭环 D】`0.15s` 识卡管线 + Win10/Win11 WGC 黄框安全守卫**
   * **空闲门控**：每 `400ms` 仅检查中心虚拟视口 `header_gate_box` 顶部色带；无弹窗时 CPU 占用 `< 0.3%`。
   * **Win10/Win11 `Windows.Graphics.Capture` 黄框守卫**：调用 `GraphicsCaptureSession::SetIsBorderRequired(false)` 前**必须**用 `ApiInformation::IsPropertyPresent("Windows.Graphics.Capture.GraphicsCaptureSession", "IsBorderRequired")` 防护，杜绝 Win10 22H2 崩溃（`openai/codex#25178`）；若当前系统不支持无边框 WGC，自动无缝回退到无黄框 `BitBlt` / `CopyFromScreen` 窗口抓屏。
   * **识别链路**：捕获 `League of Legends (TM) Client`（或开发态 `HexTactics-CardTestBench`）窗口帧 ➡️ 自动探测 **3 卡布局** vs **新图 4 卡布局** ➡️ 裁剪标题区做 **`2x` 双三次插值放大 + `16px` 深色留白**后跑 `Windows.Media.Ocr (zh-CN)` ➡️ **剥离 WinRT 中文 OCR 自动插入的字间空格并将半角 `!` 统一映射为全角 `！`** + 边框采样判阶位（`silver / gold / prismatic`）➡️ 与 `data/aramhex/augments.json` 做**阶位约束 + 感叹号计数惩罚编辑距离匹配**（精准区分 `1322 罪恶快感` vs `3004 罪恶快感！`、`1404 属性！` vs `1403 属性叠属性！` vs `1402 属性叠属性叠属性！`）。
   * **装备反向合成树**：`item_metadata.json` 原生仅提供正向 `"into": [...]` 数组（无 `from` 字段），已由 `scripts/validate-data.ps1` 自动反推生成 `data/aramhex/item_recipes.json` 供 `GrayscreenBrief` 阵亡金币贪心散件求解直接读取。

5. **【闭环 E】双层策略大脑（100% 覆盖 173 全英雄）+ 摇骰子 EV 信号 + Firestone 3 阶段教练 UX**
   * **Layer 1 · 全英雄数据底座（`czgreat/aramhex-data`，100% 覆盖 173 英雄）**：
     * 读取 `core_builds.json`（`ordered: true` 的 1→2→3 有序核心三件套）+ `hero_item_recommendations.json`（4~6 格摇摆补位）+ `hero_spells.json`（召唤师技能）+ `hero_augment_items.json`（`control` 相对 `baseline` 的胜率增量 $\Delta \text{WR}$）+ `meta.json`（强制应用 `low_sample_threshold: 3000`、`excluded_augments: ["1337", "3176"]` 及 `equipment.excluded_augment_ids` 去偏过滤）。
   * **Layer 2 · 流派转职覆写层（`data/comp_tracks.json`）与摇骰子 EV 信号**：
     $$\text{Score}(h, a, \text{Owned}, r) = \Delta \text{WR}_{\text{shrunk}}(h, a) + \text{PivotBoost}(h, a, r) + \sum_{x \in \text{Owned}} \text{Synergy}(x, a) - \text{TrapPenalty}(h, a, \text{Owned}, \text{Items})$$
     * 当出现 `PivotEnabler` 质变核时由 `data/comp_tracks.json` 覆写/提权流派轨道；对样本数 $n < 3000$ 执行贝叶斯收缩 $\Delta \text{WR}_{\text{shrunk}} = \frac{n}{n + 1500} \Delta \text{WR}_{\text{raw}}$；`gameTime > 480s` 且背包无散件时对心之钢/未买眼泪装降权劝退。
     * **酒馆战棋式摇骰子 EV 信号**：当候选 3/4 张卡综合评分全部低于当前英雄同阶位基准线时，顶部亮起 **`🎲 3张均劣于英雄基准，建议摇骰子`**；否则直出 **`✅ 建议直接拿`** 与最优流派角标。
   * **Firestone 3 阶段教练 UX（`tactics-drawer` 严禁大段文字墙）**：右侧抽屉严格按对局进度渲染当前阶段——**`阶段1: 开局找核/打工稳血`** ➡️ **`阶段2: 流派定型 + 联动拼图寻宝`** ➡️ **`阶段3: 有序三件套 → 摇摆补位 → 针对反制位`**，每阶段只展示当前最该做的 1~2 步行动。

---

## 3. 已预置在工程包内的 10 大纯 ASCII PowerShell 脚本与配置文件清单

当前目录已提前写入以下全部文件（均采用纯 ASCII 脚本源码杜绝 Windows PowerShell 5.1 GBK 乱码炸弹，严禁随意删除或降级）：

| 路径 | 职责说明 |
| :--- | :--- |
| `bootstrap.cmd` / `run-smoke-test.cmd` | 双击自动解除跨系统拷贝 `Zone.Identifier` 锁定并跑环境初始化 / 全链路真机冒烟测试。 |
| `config/rois.json` | 中心 `16:9` 虚拟视口归一化坐标（含顶部空闲门控框、`cards_3`、`cards_4`、左下角 HUD 槽位、右侧抽屉锚点）。 |
| `data/comp_tracks.json` | 经国服 `16.24` 字典 100% 校验的首批 8 大战棋流派原型与全局破钢/重伤/眼泪规则。 |
| `scripts/setup-windows.ps1` | 免管理员检测工具链、WebView2、WinRT `zh-CN` OCR，生成无 BOM `.env.local` 并串联数据同步与安全扫描。 |
| `scripts/sync-data.ps1` | 拉取 `czgreat/aramhex-data` 1566 万场国服数据（内置国内镜像自动回退 + 全文件官方 SHA256 强校验）。 |
| `scripts/validate-data.ps1` | 强校验 `comp_tracks.json` 全部海克斯/装备 ID 零幻觉，并自动反推生成 `data/aramhex/item_recipes.json`。 |
| `scripts/check-anticheat-safety.ps1` | 源码符号 + `Cargo.lock` 高危 crate + Release `.exe` PE 二进制导入表三层 ACE/Vanguard 保号门禁。 |
| `scripts/open-card-testbench.ps1` | 免开 LOL 弹出 `16:9 / 21:9` 无边框仿真选卡靶场窗口（支持 `-DumpPresetsAndExit` 无头批量生成 6 张回归测试 PNG）。 |
| `scripts/test-vision-roi.ps1` | 支持对任意截图、`TestBench` 或真机 `LiveGame` 窗口做零钩子抓屏、画 ROI 校准框图并实测本机 WinRT 中文 OCR 延迟与准确率。 |
| `scripts/probe-liveclient.ps1` | 国服对局中实时嗅探 `https://127.0.0.1:2999` 盘面并支持 `-Watch` 自动脱敏录制真机开局/灰屏/多心之钢 JSON 样本。 |
| `scripts/mock-liveclient.ps1` | 零提权 `TcpListener` 本地模拟 `12999` 端口四大实战剧本（支持 `/_scenario/...` 热切换与 `-SelfTest` 自检）。 |
| `scripts/test-windows-smoke.ps1` | **开工前一键冒烟总检**：串联数据同步、仿真出图、本机 WinRT OCR 标点双胞胎识别与 Mock 2999 自检。 |
| `scripts/replay-fixture.ps1` | 离线桌面悬浮窗回放启动器。 |
| `scripts/verify-all.ps1` | **每棒必跑非阻塞全量门禁**（反作弊扫描 + 数据强校验 + `cargo clippy` + `cargo test` + `tsc` + `npm run build`）。 |

---

## 4. 垂直曳光弹任务拆解（Tracer-Bullet Tickets — `to-tickets` 5 棒通关）

> **Windows AI Agent 执行铁律**：按 `T01 -> T05` 严格串行推进；每完成一棒必须运行 `powershell -ExecutionPolicy Bypass -File scripts/verify-all.ps1` 并确认 `Exit Code 0` 后方可解锁下一棒！

### `T01` · 仓库脚手架与双紧凑窗底座（`WS_EX_NOACTIVATE` + `WDA_EXCLUDEFROMCAPTURE` + `Alt+Tab` 自动隐身）
* **Blocked by**: `None`（立即开工）
* **What to build**: 在保留现有 `scripts/`、`config/`、`data/` 前提下初始化 Tauri v2 + Rust + React 19 + Tailwind CSS 工程；实现 `FixtureReplaySensor` 驱动 `cards-hud`（仅 `48px` 高、锚定原卡上方 `hud_anchor`，挂载 `WS_EX_NOACTIVATE | WS_EX_TOPMOST` **不挂 `WS_EX_TRANSPARENT`**，避免 `tauri#15947`）与 `tactics-drawer`（右侧流派抽屉）两个紧凑窗口，统一挂载 `WDA_EXCLUDEFROMCAPTURE`（`0x00000011`），内置 `300ms` `GetForegroundWindow()` 纯只读轮询实现 `Alt+Tab` 自动隐身，绑定 `Alt+H` 收放全部浮窗、`Alt+E` 收放右侧抽屉、`Alt+1..4` 锁卡。
* **Acceptance criteria**:
  - [ ] `scripts/verify-all.ps1` 返回 `0`。
  - [ ] 离线回放模式下点击 `[点此锁卡]` 不抢活动窗口焦点、切到浏览器瞬间自动隐藏；运行 `test-vision-roi.ps1` 抓屏时自身悬浮窗在截图中天然隐身。

### `T02` · `StatsDb` + 双层 `TacticsEngine`（173 全英雄底座 + 流派覆写 + 摇骰子 EV）与黄金单测
* **Blocked by**: `T01`
* **What to build**: 加载 `data/aramhex/` 全套底座数据（`core_builds.json`、`hero_item_recommendations.json`、`hero_spells.json`、`hero_augment_items.json`、`meta.json`、`item_recipes.json`）与 `data/comp_tracks.json`（支持 `Top 5%` 与 `全分段` 切换、`meta.json` 的 `low_sample_threshold: 3000` 贝叶斯收缩与 `excluded_augments` / `equipment.excluded_augment_ids` 去偏）；实现纯函数 `TacticsEngine::evaluate`（173 英雄默认有序三件套+摇摆位、流派锁定跃迁、联动加权、冲突拉黑、摇骰子 EV 判定、敌方多心之钢/高回血无重伤插队、以及阵亡金币贪心散件推荐）。
* **Acceptance criteria**:
  - [ ] `validate-data.ps1` 与 `cargo test` 全绿：单测验证①未命中 `comp_tracks` 的普通英雄仍可完整输出 `core_builds` 有序三件套+摇摆位；②首轮选 `1029 虚幻武器` 后自动切特效流出装并提权第 2 轮联动卡；③3 张候选卡均劣于基准时触发 `建议摇骰子` 信号；④持有 `1004 回归基本功` 时强制拉黑 `6696 公理圆弧`、`3118 残疫` 与大招类海克斯；⑤25 秒内连续两次 `OfferFrame` 触发 `Reroll Guard` 不跳轮；⑥阵亡 `current_gold = 1650` 时精准给出下一核心成装的可买散件组合。

### `T03` · 3/4 卡自适应视觉识卡管线（WGC 黄框守卫 + `16:9`/`21:9` 中心视口 + `Windows.Media.Ocr`）
* **Blocked by**: `T01`, `T02`
* **What to build**: 实现 `Windows.Graphics.Capture` 窗口级捕获（调用 `SetIsBorderRequired(false)` 前必须用 `ApiInformation::IsPropertyPresent` 防护 Win10 22H2 崩溃，不支持时自动回退无黄框 `BitBlt`/`CopyFromScreen`）+ `400ms` 顶部色带空闲门控 + 中心 `16:9` 虚拟视口坐标换算（热重载 `config/rois.json`）+ `2x` 双三次放大裁剪 + `Windows.Media.Ocr (zh-CN)` 去空格及感叹号归一化匹配。
* **Acceptance criteria**:
  - [ ] 对 `open-card-testbench.ps1 -DumpPresetsAndExit` 产出的 `1080p` 与 `3440x1440 (21:9)` 测试夹具跑 `cargo test`：100% 精准区分 `1322 罪恶快感` vs `3004 罪恶快感！`、`1404 属性！` vs `1403 属性叠属性！` vs `1402 属性叠属性叠属性！`，且 `idle_battle` 空闲帧零误触；单次识卡耗时 `< 180ms`。

### `T04` · `https://127.0.0.1:2999` 自签名 HTTPS 实时十人盘面同步与跨局清零
* **Blocked by**: `T02`, `T03`
* **What to build**: 实现独立后台轮询线程（仅对 `127.0.0.1` 开启 `danger_accept_invalid_certs(true)`，并支持 `HEXTACTICS_LIVECLIENT_URL` 联调 `mock-liveclient.ps1`），解析本局英雄、敌我 10 人实时装备、`isDead` 与 `currentGold` 注入 `AppSession`；实现端口异常优雅降级（手动选英雄兜底）与跨局对局重开自动清零 `OwnedAugments`。
* **Acceptance criteria**:
  - [ ] 联调 `mock-liveclient.ps1` 四大剧本通过：敌方双心之钢动态触发破败/大面具插队、切换 `grayscreen_1650g` 瞬间弹出 `GrayscreenBrief`、切换 `new_match` 旧海克斯 100% 归零。

### `T05` · Firestone 3 阶段战棋教练 UI、可选 BYOK 灰屏嘴替与 Release 封包验收
* **Blocked by**: `T03`, `T04`
* **What to build**: 打磨酒馆战棋风 UI（`cards-hud` 仅 `48px` 高顶栏紧凑标签：`流派核心 / 联动拼图 / 冲突拉黑 / 建议直接拿 / 🎲 建议摇骰子` + `tactics-drawer` 右侧 Firestone 3 阶段教练视图：`阶段1: 开局找核/打工稳血` → `阶段2: 流派定型 + 联动拼图寻宝` → `阶段3: 有序三件套 → 摇摆补位 → 针对反制位`）；接入默认关闭的可选异步 `ByokAdvisor`（仅当 `.env.local` 启用时在开局和灰屏流式推 2 句嘴替，3 秒超时静默）；执行 `npm run tauri build` 产出免安装便携包并通过三层反作弊扫描（含 `.exe` PE 二进制层）。
* **Acceptance criteria**:
  - [ ] `npm run tauri build` 成功产出 `.exe`，再次运行 `scripts/verify-all.ps1`（触发 Layer 3 编译产物 `.exe` 二进制导入表扫描）返回 `Exit Code 0`。

---

## 5. 明确不做清单（Out of Scope — 防膨胀护栏）

1. **绝不做**自动点选海克斯、自动买装备、无 CD 秒抢备战席英雄等任何键鼠模拟或写请求。
2. **绝不做**枚举 `LeagueClientUx.exe` 命令行或任何跨权限进程读取。
3. **绝不做**账号登录墙、积分扣费、弹窗广告或未授权遥测上报。
4. **首版不做**全屏拖拽框选校准器（靠中心 `16:9` 视口数学公式直接解决）与外服多语言字库。

---

## 6. 今晚回到 Windows 后的“两步起飞法”

### 第一步：先跑 10 秒真机冒烟自检（免装任何代码依赖即可测！）
把整个 `HexTactics-Windows-Kit` 文件夹拷到 Windows（例如 `D:\HexTactics`），直接双击 **`run-smoke-test.cmd`**（或想进真机海斗先采样就跑 `scripts\probe-liveclient.ps1 -Watch` + `scripts\test-vision-roi.ps1 -CaptureTarget LiveGame -SaveFixtureName my_live_1`）。

### 第二步：把下面这段口令甩给你的 Windows AI 编码 Agent 全自动通关
```text
请完整阅读当前目录下的 SPEC.md，作为本项目的唯一架构与安全铁律。
注意：当前目录下已预置验证通过的 scripts/*.ps1、config/rois.json 和 data/comp_tracks.json（请直接复用，不要覆盖破坏它们）。
请按以下顺序全自动推进，不要跳步：
1. 先运行 powershell -ExecutionPolicy Bypass -File scripts/test-windows-smoke.ps1 确认数据、反作弊门禁、WinRT 中文 OCR 与 Mock 2999 自检全绿；
2. 严格按照 SPEC.md 第 4 节 Tracer-Bullet Tickets（T01 -> T05）逐棒垂直实现，直接复用 config/rois.json、data/comp_tracks.json 与 data/aramhex/item_recipes.json；
3. 每完成一棒必须运行 powershell -ExecutionPolicy Bypass -File scripts/verify-all.ps1 并确认 Exit Code 0 后，再解锁下一棒！
```
