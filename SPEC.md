# HexTactics（海斗战棋参谋）— 架构与工程规范（v3.0）

> **核心定位**：用《炉石传说·酒馆战棋》Tier7 / Firestone 的**动态流派导航状态机（`CompTrack`）**重构《英雄联盟·海克斯大乱斗（ARAM: Mayhem）》桌面参谋——首轮锁定 `PivotAugment` 确立流派，后续动态重算 `SynergyAugment`、`CoreBuild`、`FlexItem` 与 `CounterAlert`，并在灰屏回泉水时给出 `ShoppingPlan`。  
> **技术底座**：`Rust (2021 Edition) + Tauri v2 + React 19 + TypeScript + Tailwind CSS`（体积 < 10 MB，零广告、零登录墙）  
> **战场范围**：国服简体中文（`zh_CN`）+ 无边框窗口模式（中心 `16:9` 虚拟视口自适应 `1080p / 2K / 4K / 21:9 带鱼屏`）  
> **权威文档**：领域词表见 `GLOSSARY.md`；Rust 单一真源与默认穿透决策见 `docs/adr/0001-rust-authoritative-tactical-session.md`。

---

## 0. 安全高压线（ACE & Riot Vanguard 保号铁律）

国服同时运行 **腾讯 ACE（Anti-Cheat Expert）** 与 **Riot Vanguard（Ring 0 内核驱动）**。任何代码提交与打包前必须通过 `scripts/check-anticheat-safety.ps1` 三层门禁（源码符号 + `Cargo.lock` + Release `.exe` PE 导入表），严守 **“五不沾”**：

1. **零提权**：Manifest 严禁声明 `requireAdministrator` 或 `uiAccess="true"`，100% 普通用户态（Medium Integrity）运行。
2. **零进程/内存触碰**：严禁调用 `OpenProcess`、`NtOpenProcess`、`ReadProcessMemory`、`WriteProcessMemory`、`CreateRemoteThread`、`VirtualAllocEx`、`CreateToolhelp32Snapshot`、`EnumProcessModules`，严禁引入封装上述 API 的第三方 crate（如 `sysinfo`、`proc-mem`、`dll-syringe`）。严禁枚举 `LeagueClientUx.exe` 命令行。
3. **零图形注入**：严禁 Hook DirectX / DXGI `Present` 交换链（禁 `hudhook`、`retour`），严禁注入任何 DLL。
4. **零键鼠钩子与代操**：严禁调用 `SetWindowsHookEx`、`SetWinEventHook`、`GetAsyncKeyState`、`SendInput`、`mouse_event`、`keybd_event`（禁 `rdev`、`device_query`、`enigo`）。全局快捷键仅通过 `tauri-plugin-global-shortcut`（Win32 `RegisterHotKey`）注册 `Ctrl+Alt+...` 零冲突组合键（避开 LOL `Alt+QWER` 自我施法、`Alt+1..4`/`Alt+C` 与中文输入法 `Alt+Shift`/`Ctrl+Shift`），**严禁绑定裸 `F1~F5` / `F9`**，且 Windows 切出游戏到外部桌面应用时动态 `unregister_all()` 自动释放。
5. **紧凑浮窗、默认穿透 & `Alt+Tab` 自动隐身**：
   * 仅创建 **2 个紧凑包围盒窗口**（`cards-hud` 紧凑单行选卡提示条 `116px` / 含刷新横幅 `148px` + `tactics-drawer` 右侧 `360x640px` 紧凑抽屉，且在 720p/900p 下按 `(client.height - 32).max(320)` 物理限高防溢出），统一调用 `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)`（`0x00000011`），由 Windows DWM 在抓屏层天然隐去自身悬浮窗。
   * **默认点击穿透（`OverlayInteractionMode`）**：两个局内悬浮窗默认挂载 `WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT`，团战中永不吞鼠标点击；按 `Ctrl+Alt+C` 可按需切换交互模式（`Ctrl+Alt+1..4` 锁卡、`Ctrl+Alt+H` 显隐全部浮窗、`Ctrl+Alt+T` 收放右侧抽屉、`Ctrl+Alt+X` 切流派、`Ctrl+Alt+O` 手动重扫、`Ctrl+Alt+C` 切换穿透/可点）。
   * **零钩子 `Alt+Tab` 自动隐身**：后台每 `300ms` 轮询只读 `GetForegroundWindow()`，仅当前台窗口为 LOL 游戏窗、`HexTactics-CardTestBench` 或本软件自身窗口时显示浮窗。
6. **数据纯净铁律（Pure `aram-mayhem` Only）**：所有梯度、出门装、加点与海克斯数据必须 100% 源自海克斯大乱斗（`aram-mayhem`），严禁混入常规 `mode=aram` 数据；`scripts/validate-data.ps1` 与加载器均内置硬性门禁。

---

## 1. 深度模块与单一真源架构（v3.0）

全系统收敛为 **4 个高杠杆 Rust 深度模块**；所有前端窗口（`cards-hud`、`tactics-drawer`、本地沙盒 `/`）均为无状态渲染器，仅消费 Rust 通过 IPC 广播的 `SessionProjection` 快照（详见 `ADR-0001`）：

```
                  UserCommand (Ctrl+Alt+1..4 锁卡 / Ctrl+Alt+C 切穿透 / 切 RatingBand)
                                      │
                                      ▼
┌─────────────────────────────────────────────────────────────────────────┐
│ 1. GameSensor (感知深模块 — 独立线程采集，非阻塞 mpsc 吐领域事件)        │
│  • 2999 LiveClient HTTPS 只读轮询 (仅对 127.0.0.1 放行自签名证书)        │
│  • WGC / BitBlt 窗口捕获 + WinRT OCR (zh-CN)                            │
│  • OfferTrackerPipeline (纯 Rust 跨平台状态机，macOS/Linux/Win 可测)     │
│  • FixtureReplaySensor (本地截图+JSON 回放，免开游戏跑全链路)            │
└─────────────────────────────────────┬───────────────────────────────────┘
                                      │ GameEvent
                                      ▼
┌─────────────────────────────────────────────────────────────────────────┐
│ 2. TacticalSession (唯一权威会话状态机) + 3. TacticalEvaluator (纯函数)  │
│  • 维护 Hero、已选 Augment、OfferStage、Reroll 防护、RatingBand、         │
│    OverlayInteractionMode、SensorHealth                                 │
│  • TacticalEvaluator::evaluate -> 173 英雄底座 + 26 CompTrack 覆写       │
│  • 对外广播不可变 SessionProjection 快照至所有窗口                        │
└──────────────────────┬───────────────────────────────┬──────────────────┘
                       │ SessionProjection (IPC)       │ 边缘事件 (开局/灰屏)
                       ▼                               ▼
┌─────────────────────────────────────┐ ┌─────────────────────────────────┐
│ 4. OverlayPresenter (双紧凑窗渲染)  │ │ ByokAdvisor (可选异步嘴替)       │
│  • cards-hud (116px/148px 单行顶栏) │ │  • 默认关闭；启用后仅在开局与    │
│  • tactics-drawer (360x640px 抽屉)  │ │    阵亡灰屏异步推 2 句           │
└─────────────────────────────────────┘ └─────────────────────────────────┘
```

### 5 个核心技术闭环

1. **选卡确认与 `Reroll` 防跳轮（`OfferTrackerPipeline`）**
   * 主通道：`Ctrl+Alt+1..4` 全局热键（或在 `Ctrl+Alt+C` 交互模式下直接点击）将候选 `Augment` 写入 `TacticalSession`，立即收起 `cards-hud` 并重算 `CompTrack`。
   * 视觉兜底：`OfferStage` 消失后若 `25s` 内再次弹出新候选框，判定为 `Reroll`，保持当前 `OfferStage` 轮次不递增并替换推荐；否则通过左下角已拥有海克斯槽位比对确认落袋结果。

2. **`2999` 自签名 HTTPS 盘面同步与跨局清零**
   * 读取 `https://127.0.0.1:2999/liveclientdata/allgamedata`（支持 `HEXTACTICS_LIVECLIENT_URL` 指向本地 `mock-liveclient.ps1`），仅对 `127.0.0.1` 开启 `.danger_accept_invalid_certs(true)`。
   * 解析本局 `Hero`、敌我 10 人实时装备、`isDead` 与 `currentGold`，自动维护 `SensorHealth`；对局切换时自动清零已持有 `Augment`，端口异常时优雅降级为手动选 `Hero`。

3. **`16:9` ~ `21:9` 中心虚拟视口归一化**
   * 通过 `DwmGetWindowAttribute(game_hwnd, DWMWA_EXTENDED_FRAME_BOUNDS)` 获取物理窗口 $(W, H)$，所有 `config/rois.json` 坐标按中心 `16:9` 安全区换算：
     $$\text{virtual\_w} = \min\left(W,\ H \times \frac{16}{9}\right),\quad x_{\text{phys}} = \frac{W - \text{virtual\_w}}{2} + x_{\text{norm}} \times \text{virtual\_w},\quad y_{\text{phys}} = y_{\text{norm}} \times H$$
   * 下发 Tauri 窗口定位时直接使用 `PhysicalPosition` / `PhysicalSize`（多屏混 DPI 下保留 Win32 物理原点与尺寸，高度按目标屏 `scale_factor` 缩放），支持 `config/rois.json` 运行时热重载。

4. **`0.15s` 识卡管线与 WGC 黄框守卫**
   * 每 `400ms` 检查 `header_gate_box` 空闲门控，无弹窗时 CPU `< 0.3%`。
   * 调用 `GraphicsCaptureSession::SetIsBorderRequired(false)` 前必须用 `ApiInformation::IsPropertyPresent` 防护 Win10 22H2 崩溃；不支持无边框 WGC 时自动回退 `BitBlt`。
   * 自动探测 3 卡 / 4 卡布局 ➡️ `2x` 双三次放大 + `16px` 留白 ➡️ `Windows.Media.Ocr (zh-CN)` 去空格与感叹号归一化 ➡️ `AugmentTier` 约束 + 感叹号计数惩罚编辑距离匹配（精准区分 `1322 罪恶快感` vs `3004 罪恶快感！`、`1404 属性！` vs `1403 属性叠属性！` vs `1402 属性叠属性叠属性！`）。

5. **双层 `TacticalEvaluator`（173 全英雄 + 26 大 `CompTrack`）与极简 HUD**
   * **Layer 1 数据底座**：`data/aramhex/`（国服 1566 万场：`core_builds.json`、`hero_item_recommendations.json`、`hero_spells.json`、`hero_augment_items.json`、`meta.json`、`item_recipes.json`）+ `data/opgg/mayhem_champions.json`（OP.GG 全球纯 `aram-mayhem` 173/173 英雄梯度、出门装、鞋、`SkillOrder` 与 Top 10 海克斯）。强制应用 `low_sample_threshold: 3000` 贝叶斯收缩与 `excluded_augments` 去偏。
   * **Layer 2 流派覆写层**：`data/comp_tracks.json`（经国服字典 100% 校验的 **26 大 `CompTrack`** + 全局破钢/重伤/眼泪 `AntiTrap` 与 `CounterAlert` 规则）：
     $$\text{Score}(h, a, \text{Owned}, r) = \Delta \text{WR}_{\text{shrunk}}(h, a) + \text{PivotBoost}(h, a, r) + \sum_{x \in \text{Owned}} \text{Synergy}(x, a) - \text{TrapPenalty}(h, a, \text{Owned}, \text{Items})$$
   * **摇骰子 EV 信号**：候选 `Augment` 全部低于当前 `Hero` 同 `AugmentTier` 基准时提示 `🎲 建议摇骰子`，否则提示 `✅ 建议直接拿`。
   * **极简 HUD 规范**：零渐变/发光/装饰框、零 `backdrop-blur`（避免技能糊屏与 DWM 拖帧）、统一真半透明底 `rgba(10,12,16,0.42)` + 锐利 `text-shadow`。右侧 `tactics-drawer` 按 3 阶段教练视图展示：`阶段1: 开局找核/稳血` → `阶段2: 流派定型 + SynergyAugment` → `阶段3: CoreBuild → FlexItem → CounterAlert`（阵亡时展示 `ShoppingPlan`）。

---

## 2. 预置脚本与数据资产

| 路径 | 职责说明 |
| :--- | :--- |
| `data/aramhex/` | 国服 `aram-mayhem` 底座数据 + SHA256 校验 + 反推 `item_recipes.json`（供 `ShoppingPlan` 使用）。 |
| `data/opgg/mayhem_champions.json` | OP.GG 全球纯 `aram-mayhem` 173 英雄梯度、出门装、鞋与 `SkillOrder`。 |
| `data/comp_tracks.json` | 经国服字典 100% 校验的 **26 大 `CompTrack`** 与全局 `AntiTrap` / `CounterAlert` 规则。 |
| `config/rois.json` | 中心 `16:9` 虚拟视口归一化坐标（空闲门控、`cards_3`、`cards_4`、左下角槽位、抽屉锚点）。 |
| `scripts/setup-windows.ps1` | 免管理员检测工具链、WebView2、WinRT `zh-CN` OCR，串联数据同步与安全扫描。 |
| `scripts/sync-data.ps1` / `validate-data.ps1` | 拉取并校验纯 `aram-mayhem` 数据，校验 `comp_tracks.json` 零幻觉 ID 并生成 `item_recipes.json`。 |
| `scripts/check-anticheat-safety.ps1` | 源码符号 + `Cargo.lock` + Release `.exe` PE 导入表三层 ACE/Vanguard 门禁。 |
| `scripts/open-card-testbench.ps1` / `test-vision-roi.ps1` | 免开 LOL 仿真选卡靶场（16:9 / 21:9）与 ROI / WinRT OCR 延迟与准确率实测。 |
| `scripts/probe-liveclient.ps1` / `mock-liveclient.ps1` | 真机 `2999` 盘面脱敏录制与本地 `12999` 四大实战剧本模拟。 |
| `scripts/test-windows-smoke.ps1` / `verify-all.ps1` / `verify-all.sh` | 一键冒烟总检与全量发布门禁（反作弊 + 数据校验 + clippy + cargo test + tsc + build，支持 Windows PowerShell 与 macOS/Linux Bash）。 |

---

## 3. 明确不做清单（Out of Scope）

1. **绝不做**自动点选海克斯、自动买装备、抢备战席英雄等任何键鼠模拟或写请求。
2. **绝不做**枚举 `LeagueClientUx.exe` 命令行或任何跨权限进程读取。
3. **绝不做**账号登录墙、积分扣费、弹窗广告或未授权遥测上报。
4. **首版不做**全屏拖拽框选校准器（由中心 `16:9` 数学公式 + `config/rois.json` 热微调解决）与外服多语言字库。
