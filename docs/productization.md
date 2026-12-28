# Astra Desktop — 产品化与工程体系 (P7)

**关联基线：** `实施规划.md` 第 14 章 P7  
**日期：** 2026-12-21  
**状态：** `completed`（可自动化的工程基础已完成；跨平台/性能实测待目标设备与 CI runner）

---

## 1. 交付概览

| 工作包 | 内容 | 位置 |
|---|---|---|
| P7-01 插件模板 | Shell / 进程插件模板、Manifest 示例、README、类型生成流程 | `templates/shell-plugin/`、`templates/process-plugin/`、`docs/developer/plugin-development.md` |
| P7-02 开发工具 | `astra-plugin-tools` CLI：validate / check-api / check-permission / checksum | `apps/plugin-tools/` |
| P7-03 安装升级 | `astra-plugin-install`：本地安装、卸载、升级、回滚、兼容性、完整性、权限重审标记 | `crates/astra-plugin-install/`（8 单测） |
| P7-04 安全强化 | 恶意 Manifest、路径穿越、权限绕过、IPC 非法输入、完整性测试 + 报告 | `docs/reports/security-test-report.md` |
| P7-05 跨平台验收 | 当前 Windows 实测记录；macOS/Linux 标注未实测 | `docs/reports/platform-validation.md` |
| P7-06 性能 | 无目标设备/预算，不编造阈值；仅记录 debug 二进制大小的真实测量 | `docs/reports/performance-baseline.md` |
| P7-07 发布流程 | CI 工作流（三平台 check/test/clippy/build）+ 发布文档 | `.github/workflows/ci.yml`、`docs/release-process.md` |

---

## 2. 关键实现说明

- 类型生成：`gpui-kit.d.ts` 由锁定版本的 `gpui-shell types` 生成，不手工维护（模板不含手写 d.ts）。
- 安装完整性：FNV-1a 校验和（防篡改，非加密签名）；在线市场/签名/供应链安全需另行设计。
- 升级：先备份旧版本，升级后标记 `needs_permission_review = true`，可回滚。
- 安全测试发现并修复：`astra-plugin::is_valid_plugin_id` 原先允许连续点（`com.astra..foo`、`..`），
  可用于路径穿越；现已拒绝空段，并在安装测试中验证。
- CI 不作跨平台达标声明：仅在三平台运行同一套命令，实际结果以 runner 执行为准。

---

## 3. 验收标准对照

| 标准 | 状态 |
|---|---|
| 新开发者能按文档创建插件 | ✅ `docs/developer/plugin-development.md` + 模板 |
| 插件可本地调试 | ✅ P0-03/05 已验证加载方式 + CLI 校验 |
| 插件可安装和卸载 | ✅ `astra-plugin-install` 8 单测 |
| 升级有兼容性检查 | ✅ `check_manifest` + `is_api_compatible` + 回滚 |
| 权限变更可审计 | ✅ P3 `PermissionAudit`（P4/P6 调用） |
| Windows 构建和测试通过 | ✅ 当前平台已验证 |
| macOS 构建和测试通过 | ❓ 未实测（CI 已配置，待 runner） |
| Linux Wayland/X11 独立验证 | ❓ 未实测 |
| 关键安全测试通过 | ✅ 见安全报告 |
| 性能数据有真实测量 | ⚠ 仅 debug 二进制大小实测；无目标设备/预算，未设阈值 |
| 发布产物可复现/校验 | ⚠ 依赖锁定可复现；产物签名/哈希未实现 |

---

## 4. 退出条件

项目具备可维护、可开发、可测试、可发布的基础工程体系（模板、CLI、安装升级、CI、发布文档）。
仍需真机验收：macOS/Linux 平台、安装包生成、性能基准、产物签名——均已诚实记录为未实测/待完成。
