# Astra Desktop 安全测试报告（P7-04）

**日期：** 2026-12-21  
**关联：** `实施规划.md` §14.2 P7-04  
**范围：** 可自动化验证的安全测试；未实测项明确标注。

---

## 1. 已覆盖的安全测试

| 测试项 | 位置 | 结果 |
|---|---|---|
| Manifest 恶意输入（空 ID、无命名空间、大写、非法类型、错误版本） | `astra-plugin/src/manifest.rs` 单元测试 | ✅ 通过 |
| Manifest 路径穿越类 ID（`../../etc/passwd`、`com.astra/../../x`、`com.astra..foo`、换行注入） | `astra-plugin-install/src/lib.rs::malicious_manifest_ids_are_rejected` | ✅ 通过（并修复 `astra-plugin::is_valid_plugin_id` 拒绝空段/连续点，防止 ID 拼路径逃逸） |
| 路径越权安装（ID `..` 不得逃逸安装根目录） | `astra-plugin-install/src/lib.rs::plugin_id_cannot_escape_install_root` | ✅ 通过 |
| 权限绕过（未授权 Host API/IPC 调用被拒） | `astra-host-api`（unauthorized）、`astra-plugin-process::auth`（PermissionDenied） | ✅ 通过 |
| 插件自报身份不可信（授权使用主进程映射的 plugin_id） | `astra-plugin-process/src/auth.rs::identity_must_come_from_host_not_plugin` | ✅ 通过 |
| IPC 非法消息（畸形 JSON、不完整前缀、超大帧） | `astra-plugin-process`（decode_payload/declared_length 测试） | ✅ 通过 |
| IPC 请求 Schema 校验（token/capability 非空） | `astra-plugin-process::validate_request` 测试 | ✅ 通过 |
| IPC 认证 token 校验（握手回显不匹配则拒绝） | `apps/plugin-host/tests/e2e.rs` + `host_client.rs` | ✅ 通过 |
| 安装完整性（篡改文件后 checksum 不匹配） | `astra-plugin-install::integrity_mismatch_detected` | ✅ 通过 |
| 插件错误隔离（损坏 JS 不 panic 宿主） | P0-03 shell-poc `--broken`（用户手动确认） | ✅ 已验证 |

---

## 2. 安全设计边界

- Host API 所有非公开调用执行前经 `PermissionManager::check_with_audit`，并记录审计（P3/P4）。
- IPC 敏感请求由主进程授权；不因进程隔离而默认信任插件（P6-05）。
- 进程插件传输为 TCP loopback + token 握手（ADR `accepted`）；安全性依赖 token + OS 用户隔离，非加密签名。
- 安装完整性使用 FNV-1a 校验和（防篡改，非加密签名）；在线市场/签名/供应链安全**未实现**，需另行设计。

---

## 3. 未实测 / 未覆盖

- 网络访问能力（`Permission::Network`）：权限定义存在，真实网络调用能力未在 Shell 插件中开放（需 P4+ 扩展）。
- 进程启动能力（`Permission::ProcessExecute`）：权限定义存在，JS 侧未开放任意子进程 API（进程插件由宿主受控启动）。
- 插件资源滥用的运行时硬限制（CPU/内存配额）：未实现，仅有调用频率限制与单值大小限制。
- 插件升级安全（降级攻击、签名校验）：版本比较与回滚已测试，签名校验未实现。
- 跨平台安全行为（Windows ACL / macOS 沙箱 / Linux 用户隔离）：未做平台验收。

---

## 4. 结论

关键安全测试（Manifest 恶意输入、权限绕过、路径越权、IPC 非法输入、完整性）均通过自动化验证；
未覆盖项已诚实标注，不宣称“完全安全”。
