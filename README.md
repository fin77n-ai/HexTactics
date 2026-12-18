# HexTactics（海斗战棋参谋）

面向国服《英雄联盟·海克斯大乱斗（ARAM: Mayhem）》的零注入动态流派参谋桌面助手。

> **技术栈**：`Tauri v2 + Rust + React 19 + TypeScript + Tailwind CSS v4 + Vitest`  
> **安全红线**：100% 用户态零提权、零进程/内存读取、零图形注入、零键鼠钩子与代操（通过三层 ACE / Riot Vanguard PE 二进制门禁）。

## 核心功能

- **实时 2999 局内同步**：自动识别本局英雄、敌我 10 人装备、阵亡状态与金币，跨局自动清零海克斯状态。
- **35ms 高频识卡 + WinRT 简体中文 OCR**：单图拼接批处理 OCR + 卡名像素指纹差分，同阶重 Roll 仅重扫变化卡槽，支持 3 选 1 / 4 选 1 及 `16:9` / `21:9` 带鱼屏。
- **100% 免按键视觉自动锁卡**：结合选卡悬停高亮追踪与左下角海克斯槽位 ZNCC 图标匹配自动锁卡，内置 25 秒摇骰子自动回滚保护。
- **流派方案驱动决策**：内置 1566 万场国服海斗数据 + 173 全英雄 OP.GG 海斗档案 + 26 套中文流派轨道（`data/comp_tracks.json`），支持局内 `Alt + X` 切换目标流派方案，明确提示「靠什么玩」与「目标海克斯清单」。
- **2K 高清全穿透动画 Overlay**：`WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WDA_EXCLUDEFROMCAPTURE` + Win11 DWM 去阴影边框，零遮挡操作、防截屏、`Alt+Tab` 自动隐身。

## 本地开发与验收

```powershell
# 1. 环境初始化 & 冒烟测试
powershell -ExecutionPolicy Bypass -File scripts/test-windows-smoke.ps1

# 2. 安装前端依赖并运行前端单测
npm install
npm test

# 3. 运行全量质量与三层 ACE/Vanguard 反作弊门禁
powershell -ExecutionPolicy Bypass -File scripts/verify-all.ps1

# 4. 构建 Release 便携包
npm run tauri build
```

## 局内快捷键

| 快捷键 | 功能 |
| :--- | :--- |
| `Alt + X` | 在「常规高胜」与当前英雄 Top 3 流派方案间循环切换 |
| `Alt + H` | 一键隐藏 / 显示全部悬浮窗 |
| `Alt + E` | 收起 / 展开右侧战棋教练面板 |
| `Alt + R` | 手动触发重新识卡与 2999 盘面同步 |

完整架构与安全铁律详见 [SPEC.md](./SPEC.md)。
