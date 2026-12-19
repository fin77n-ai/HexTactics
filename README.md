# HexTactics（海斗战棋参谋 v3.0）

面向国服《英雄联盟·海克斯大乱斗（ARAM: Mayhem）》的零注入动态流派参谋桌面助手。

> **技术栈**：`Tauri v2 + Rust + React 19 + TypeScript + Tailwind CSS v4 + Vitest`  
> **安全红线**：100% 用户态零提权、零进程/内存读取、零图形注入、零键鼠钩子与代操（通过三层 ACE / Riot Vanguard 安全门禁）。

## v3.0 核心架构

- **单一权威 Rust 大脑（`TacticalSession`）**：所有对局状态（英雄、已选海克斯、三/四选一 Offer、重 Roll 防回滚、`RatingBand`、`OverlayInteractionMode`、`SensorHealth`）集中由 Rust `TacticalSession` 维护，并通过 IPC 向无状态前端窗口广播 `SessionProjection` 快照（前端零 `data/` 冗余打包，显着降低 WebView 内存占用）。
- **自适应贝叶斯 + 多支点流派引擎（`TacticalEvaluator`）**：融合 173 全英雄 `aram-mayhem` 基线数据与 26 套中文流派轨道（`data/comp_tracks.json`），结合贝叶斯平滑、`AntiTrap` 避坑过滤、重 Roll 期望收益（EV）、敌方装备克制预警（`CounterAlert`）与灰屏购物清单（`ShoppingPlan`）实时给出决策建议。
- **默认穿透安全悬浮窗 + `Ctrl + Alt + C` 交互解锁（`OverlayPresenter`）**：悬浮窗默认启用 `WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WDA_EXCLUDEFROMCAPTURE`（防截屏、不抢焦点、全穿透零误触、`Alt+Tab` 自动隐身）；需要鼠标点击交互时按 `Ctrl + Alt + C` 临时解锁，再按恢复穿透。
- **桌面战棋控制台 + 沙盒模拟实验室（Desktop Tactical Console & Simulation Lab）**：支持局外自由切换英雄、注入任意已选/候选海克斯与敌方出装，即时演练流派切换、避坑惩罚与购物路线，无需进入游戏即可验证策略。

## 局内快捷键

> 所有全局快捷键统一使用 `Ctrl + Alt + ...` 零冲突组合（规避 LOL `Alt+QWER` 自我施法、`Alt+1..4` 物品、`Alt+C` 属性面板及中文 Windows `Alt+Shift`/`Ctrl+Shift` 输入法切换），且在 Windows 下切出游戏到外部桌面应用时自动释放系统级热键。

| 快捷键 | 功能 |
| :--- | :--- |
| `Ctrl + Alt + 1` / `2` / `3` / `4` | 快速锁定当前 Offer 的第 1–4 张海克斯卡牌 |
| `Ctrl + Alt + X` | 在「常规高胜」与当前英雄 Top 3 流派方案间循环切换 |
| `Ctrl + Alt + C` | 切换悬浮窗交互模式（默认 `WS_EX_TRANSPARENT` 穿透 ↔ 交互解锁） |
| `Ctrl + Alt + H` | 一键隐藏 / 显示全部悬浮窗 |
| `Ctrl + Alt + T` | 收起 / 展开右侧战棋教练面板 |
| `Ctrl + Alt + O` | 手动触发重新识卡与 2999 盘面同步 |

## 快速启动与部署

### Windows 一键部署（推荐）

- **双击 `start-windows.bat`**：若已存在便携包或 Release 可执行文件则直接启动；否则自动调用 `scripts/deploy-windows.ps1` 完成环境预检（Win10 2004+ / WebView2 / WinRT `zh-Hans-CN` OCR）、全量测试、独立 exe 编译、PE 反作弊扫描，并在 `dist-windows/HexTactics-Portable/` 生成便携包。
- **命令行手动构建**：
  ```powershell
  powershell -ExecutionPolicy Bypass -File scripts/deploy-windows.ps1
  # 跳过测试快速重编：
  powershell -ExecutionPolicy Bypass -File scripts/deploy-windows.ps1 -SkipTests
  ```

### macOS 本地验收

- **双击 `preview-mac.command`**：直接启动独立 Release 客户端体验 173 英雄控制台与沙盒模拟实验室。

## 本地开发与验证门禁

### Windows（PowerShell）

```powershell
# 1. 安装前端依赖
npm install

# 2. 运行全量质量与三层 ACE/Vanguard 反作弊门禁（含 cargo clippy/test + vitest + build）
powershell -ExecutionPolicy Bypass -File scripts/verify-all.ps1

# 3. 如更新了 item_metadata.json，可显式重建配方索引
powershell -ExecutionPolicy Bypass -File scripts/validate-data.ps1 -UpdateRecipes

# 4. 构建 Release 安装包
npm run tauri build
```

### macOS / Linux（Bash）

```bash
# 1. 安装前端依赖
npm install

# 2. 运行跨平台 7 步验证门禁（反作弊扫描 + Python3 数据完整性 + clippy + cargo test + tsc + vitest + build）
./scripts/verify-all.sh

# 3. 仅验证前端（typecheck + vitest + build）
npm run verify:web
```

完整架构与安全铁律详见 [SPEC.md](./SPEC.md) 与 [GLOSSARY.md](./GLOSSARY.md)。
