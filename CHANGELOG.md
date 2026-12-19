# HexTactics 更新日志（CHANGELOG）

## [3.3.0] — Click-First Interactive Overlay, Big Font Zoom & Heartsteel Melee Advisor (2026-12-19)

### 交互体验重构、大字号缩放 & 心之钢近战叠层顾问
- **全鼠标点击互动浮窗（彻底摆脱快捷键失效困扰）**：
  - 解决国服 WeGame 管理员权限下 Windows UIPI 拦截全局热键导致无法操作的问题；浮窗默认开启鼠标可点击（`Interactive` + `WS_EX_NOACTIVATE` 点击不抢游戏焦点、不切屏）。
  - 右侧战术面板收起态化身为 `320×68` 顶右悬浮胶囊（不挡走位，一键点击展开 `420×740` 完整面板）。
  - 发牌条 `CardsHud` 新增「点击选此卡 ✓ / 🔄 换牌重扫 / ✕ 收起」纯鼠标按钮。
- **全面大字号重排 + 一键三档字号缩放**：
  - 移除微小字号，全面放大卡牌标题、推荐理由、装备与流派文字。
  - 新增跨窗口同步的 `标准 100% / 大字 115%（默认）/ 特大 130%` 一键字号切换（自动记忆）。
- **流派大卡片与装备一键点选交互**：
  - 流派切换升级为带适配分、打法说明与 3 件核心装图标的可视化卡片。
  - 核心装 / 备选装 / 反制装全部支持鼠标一键点击标记 `✓ 已出`，实时联动泉水差价抵扣、反制警报消警与海克斯反向加分。
- **「心之钢 / 钢化你心」敌方近战叠层顾问（173 英雄近/远程全覆盖）**：
  - 内置 173 英雄近战/远程识别（2999 自动统计 + 面板 4 档近战人数一键点选测算）。
  - 对面 `3+` 近战自动判定「爽叠神局」并大幅上调 `钢化你心 (1152)` 与 `心之钢 (3084)`。
  - 对面 `0-1` 近战自动拉响「⚠️ 叠钢陷阱」警报、降权 `钢化你心` 并将核心装 `心之钢` 智能替换为 `狂徒铠甲 (3083)`。

## [3.2.0] — RSI Round 6: LoL Zero-Conflict Hotkeys & Full-Stack Stress/Fuzz Certification (2026-12-19)

### 零冲突全局热键架构升级 & 全栈压力/模糊测试认证
- **彻底消除 P0 英雄联盟自我施法热键冲突**：
  - 原 `Alt+E`（自我套盾）、`Alt+R`（自我大招）、`Alt+1..4`（主动装备）、`Alt+C`（角色属性面板）全面升级为 **`Ctrl+Alt+{1..4, H, T, X, C, O}`**（同时避开 LOL `QWERDF` 技能键与中文 Windows `Alt+Shift`/`Ctrl+Shift` 输入法切换）。
  - Windows 端新增基于前台窗口（`GetForegroundWindow()`）的动态热键自动释放机制：切出 LOL / 工作台进入外部桌面应用时自动 `unregister_all()`，切回游戏或工作台时即时恢复注册。
- **全栈模糊测试与审计发现的边界加固**：
  - `vision/tracker.rs`：新增 `0x0` / `1x1` 异常帧裁剪与算术下溢防护，杜绝极端最小化窗口帧引发 panic。
  - `vision/ocr.rs`：新增 `>64` 字符 OCR 文本截断防 DoS 护栏，防止畸形长文本拖慢模糊匹配。
  - `engine.rs`：强制 `owned_augments <= 6` 上限约束，防止异常事件序列导致状态膨胀。
  - `ConsoleWorkspace.tsx`：新增中文拼音输入法 `isComposing` 守卫，打字选词期间不再误触工作台单键快捷键。
  - `GameIcons.tsx`：`GameAvatar` 在 `src` 变更时重置错误回退状态，消除英雄切换时的头像残留。
  - `sessionClient.ts` / `browserFallback.ts`：改用 `Set` 管理 Tauri `unlisteners` 并补充 `BroadcastChannel` post-dispose 守卫，杜绝高频重连/销毁时的监听器泄漏。
- **压力测试与模糊测试认证指标**：
  - 评估引擎吞吐 **`35,037 ops/s`**，延迟 **`P99 = 39µs`**；8 线程 `16,000` 并发会话操作零竞争、零 panic。
  - `25,000` 帧 OCR 状态机耐久浸泡、`50` 组畸形 2999 JSON 模糊用例、`1,000` 轮前端状态与 `BroadcastChannel` 压力循环全部通过。

## v3.1.0 — RSI Round 5 (2026-12-19)

### 深度实战优化与 Windows 现场工程加固
- **双向装备→海克斯协同（`owned_items -> offered_augments`）与 Oracle 差距再收敛**：
  - 评估候选海克斯时反向读取当前已购装备在 `hero_augment_items` 中的实证胜率提升，满足置信阈值时给予有界协同加分（最高 `+3.2`）、升级 `⚔️ 已购装强联动` 标签并注明契合装备。
  - 收紧未锁定流派时的投机性转职加权与 OP.GG 权重（`0.55 / 0.30 / 0.15`，负胜率差时归零），RSI Oracle 胜率保留差距从 `0.068% (All) / 0.140% (Top)` 进一步收敛至 **`0.051% (All) / 0.062% (Top)`**，坏轨道覆盖回归保持 **`0`**。
- **LiveClient 2999 6 位模式前缀装备归一 + 复活倒计时**：
  - 新增 `normalize_riot_item_id`，将大乱斗/竞技场 6 位前缀装备 ID（如 `223084` 心之钢、`223153` 破败）自动归一为标准 4 位 ID，同时作用于我方已购装与敌方出装快照。
  - 透传 `respawnTimer`，阵亡灰屏期间在工作台顶栏与战术抽屉展示 `阵亡补装窗 · Xs 后复活`。
- **16:10 游戏本对称 ROI 视口 + WGC 分辨率热切换 + 高对比度 OCR 二次兜底**：
  - `roi.rs::convert_norm_rect` 升级为对称居中 `16:9` 虚拟视口，完美适配 `2560x1600` / `1920x1200`（`16:10` 游戏本）且保持 `16:9` 与 `21:9` 像素级一致。
  - `PersistentWgcSession` 记录捕获尺寸，局内切换分辨率时自动重建 WGC 会话，杜绝画面裁切错位。
  - WinRT OCR 新增 `enhance_contrast_rgba` 亮度拉伸二次兜底，显著提升棱彩/白银高光标题识别率。
- **现场诊断与工作台提速**：
  - `WindowsVisionSensor::health()` 实时展示捕获后端（`WGC` / `BitBlt`）、分辨率与最近识别海克斯名称；新增 `cmd_export_roi_diagnostic` 与工作台「导出 ROI 校准图」一键导出带标注框的诊断 PNG。
  - 工作台新增 BYOK 状态胶囊、单键快捷键（`/` 聚焦搜索、`1-4` 锁定发牌、`R` / `Shift+R` 随机发牌、`Esc` 失焦清空）以及搜索框一键清空 `×`。

## v3.0.0 (2026-12-19)

### 1. 核心架构重铸（消灭双脑裂与三窗精分）
- **单一权威 Rust 状态机（`TacticalSession`）**：将英雄、已选海克斯、三/四选一 Offer、重 Roll 骰子守卫、`RatingBand`、`OverlayInteractionMode`、`SensorHealth` 全部收敛至 Rust 侧，前端窗口彻底退化为无状态渲染器，仅消费单向 IPC 广播的 `SessionProjection`。
- **瘦身与跨平台解耦**：砍掉前端 7MB+ 重复推荐引擎与 `vendor/` 2.7MB 死包；将单体 `vision.rs` 拆分为 `vision/{mod,capture,ocr,tracker}.rs` 跨平台管线，核心识别与状态机逻辑在 macOS / Linux / Windows 上均可零依赖跑通 `cargo test`。

### 2. RSI 量化进化成绩单（173 英雄 × 238 海克斯 × 26 流派）

| 核心指标 | 进化前（Before） | 进化后（After） | 提升说明 |
| :--- | :---: | :---: | :--- |
| 全英雄 AD/AP 混装冲突 | 501 例 | **0 例（100% 纯净）** | 引入 `infer_damage_profile` + `hero_default_damage_profile` 伤害画像强约束 |
| Top-80 热门海克斯覆盖率 | 50.81% | **100%** | 全量补齐 173 英雄 × 238 海克斯基线与 26 套中文流派轨道 |
| 刷新池期望收益（EV）决策 | 启发式估算 | **100% 精准建模** | 结合剩余卡池分布与阶段权重计算重 Roll 收益，低期望自动亮灯提示 |
| 已用骰子（Reroll）拦截守卫 | 无 | **100% 防回滚** | 锁定或刷新后严防 OCR 残影倒灌已选海克斯与阶段计数 |
| 分定位敌方反制引擎 | 通用重伤 | **分定位精准反制** | 坦克反甲、AD 巨蛇之牙破盾、AP 影焰穿透、强控水银饰带 + 已购装备自动抑制 |
| 1000 次全量评估耗时 | — | **< 160ms** | 纯 Rust 内存计算，团战切屏零卡顿 |

### 3. 视觉识别与反作弊加固
- **WGC D3D11 会话持久化复用**：捕获会话跨帧复用，避免每帧重建采集图导致掉帧与句柄泄漏；自动校验 Win10 2004+（Build 19041）`ApiInformation::IsPropertyPresent`，不支持时平滑回退 `BitBlt`。
- **WinRT 中文 OCR 抗噪升级**：新增中文标点归一、形近字加权匹配与短词零重叠防误触机制，彻底拦截 `"商店" -> "易损"` 等短词假阳性误报。
- **精确 Riot ID 识别**：通过 `2999` 本地 HTTPS 接口精确匹配当前玩家 Riot ID，彻底杜绝加载页或观战视角冒充 1 楼英雄。
- **三层 ACE / Riot Vanguard 零注入门禁**：编译前源码静态扫描 + 依赖树白名单 + 编译后 PE 导入表扫描，严格维持 Medium Integrity、零进程/内存 API、零图形钩子、零键鼠模拟。

### 4. 桌面工作台与局内浮窗体验升级
- **`Ctrl + Alt + C` 穿透/交互一键切换**：悬浮窗默认开启 `WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WDA_EXCLUDEFROMCAPTURE`（100% 防误触、不抢焦点、防截屏、`Alt+Tab` 自动隐身），需要手动点选时按 `Ctrl + Alt + C` 临时解锁。
- **零 `backdrop-blur` 团战护航**：移除高开销毛玻璃滤镜，杜绝 DWM 合成器在团战高帧率下的掉帧抖动；局内卡牌精简为单行高信噪比推荐理由。
- **全量 173 英雄 T 级分类与秒搜**：替换硬编码英雄表，100% 数据驱动 `T1·强势 / AD·物理 / AP·法系 / 双修·坦辅` 胶囊筛选 + T1/T2 徽章置顶 + 50+ 国服外号（大嘴/火男/VN 等）秒搜；238 海克斯全量可检索；关闭主窗口默认最小化到系统托盘，不中断后台识别。

### 5. macOS 验收与 Windows 真机部署指南
- **macOS 原生秒开验收**：双击根目录 `preview-mac.command`，直接启动独立 Release 应用体验 173 英雄、沙盒预设与流派评估。
- **Windows 一键部署与真机实测**：
  1. 双击根目录 `start-windows.bat`（或运行 `powershell -ExecutionPolicy Bypass -File scripts/deploy-windows.ps1`），自动完成 Win10/11 版本、WebView2、WinRT `zh-Hans-CN` OCR 语言包预检、全量测试、独立 exe 编译、Layer 3 PE 反作弊扫描，并在 `dist-windows/HexTactics-Portable/` 生成便携包。
  2. 国服真机实测清单：游戏内切换**无边框窗口模式** → 启动 `hextactics.exe` → 确认 `Ctrl + Alt + C` 穿透切换正常、`Ctrl + Alt + T` 展开/收起战术抽屉正常 → 选海克斯界面确认卡牌自动识别且鼠标点击无误触 → `Alt + Tab` 切出游戏确认浮窗自动隐藏且全局热键自动释放。
