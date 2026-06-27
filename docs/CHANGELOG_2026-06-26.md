# 2026-06-26 变更总结

## 1. 新增 --debug 参数

**变更内容**：
- 为 `dping-cli probe` 添加 `--debug` 参数
- 启用后打印请求/响应详细信息
- 支持多 endpoint 调试输出
- 输出格式：英文显示，字段下横线高亮

**修改文件**：
- `crates/dping-cli/src/main.rs`：添加 `--debug` 参数
- `crates/dping-cli/src/client.rs`：实现调试输出函数
- `docs/api.md`：更新命令行参数文档
- `docs/ENCRYPTION.md`：添加调试参数示例

## 2. 修复服务器配置文件解析

**问题**：服务器无法解析带 `dping-server:` 包装的配置文件

**解决方案**：使用 `Config` 枚举解析配置文件，支持两种格式

**修改文件**：
- `crates/dping-server/src/main.rs`：更新配置解析逻辑

## 3. 简化加密配置（EncryptMode 枚举）

**变更内容**：
- 移除 `encrypt.enabled` 字段（与 `require_enc` 冗余）
- 将 `require_enc` 从布尔值改为 `EncryptMode` 枚举：`yes` | `no` | `follow`
- `yes`：要求加密，拒绝明文请求
- `no`：拒绝加密，接受明文请求
- `follow`（默认）：自动跟随客户端请求方式

**修改文件**：
- `src/config.rs`：添加 `EncryptMode` 枚举，简化 `EncryptConfig`
- `crates/dping-server/src/main.rs`：更新加密逻辑使用 `EncryptMode`
- `examples/server-encrypted.yaml`：更新配置示例
- 更新所有文档中的配置示例

## 2. 修复配置文件缺少 name 字段

**问题**：服务器启动时报错 `Error: missing field name`

**解决方案**：为 `ServerConfig` 的 `name` 和 `version` 字段添加默认值

**修改文件**：
- `src/config.rs`：添加 `default_server_name()` 和 `default_server_version()` 函数

## 2. 将 api-server 重命名为 probe-server

**原因**：保持与 CLI 命令 `dping-cli probe` 的语义一致

**修改内容**：

### 代码修改
- `src/config.rs`：
  - `ApiServerConfig` → `ProbeServerConfig`
  - `api_server` 字段 → `probe_server` 字段
  - 添加 `#[serde(rename = "probe-server")]` 注解

- `crates/dping-server/src/main.rs`：
  - `--api-server-port` → `--probe-server-port`
  - `api_server_port` → `probe_server_port`
  - `config.api_server.port` → `config.probe_server.port`
  - 更新日志消息

- `crates/dping-cli/src/main.rs`：
  - 更新帮助文本

- `apitest/run-tests.sh`：
  - `--api-server-port` → `--probe-server-port`

### 文档修改
- `README.md`：更新架构图和配置示例
- `docs/api.md`：更新配置示例
- `docs/PLAN_0.md`：更新配置示例和描述
- `docs/PLAN_CURRENT.md`：更新配置示例和描述
- `docs/CODE_REVIEW.md`：更新标题
- `TODO.md`：更新标题

### 配置文件修改
- `examples/server-encrypted.yaml`：`api-server` → `probe-server`

## 测试结果

- ✅ 所有单元测试通过（7个测试）
- ✅ 服务器可以正常启动
- ✅ 客户端可以正常连接
- ✅ 加密通信功能正常工作

## 配置示例

### 服务器配置 (`server.yaml`)
```yaml
dping-server:
  name: "my-server"  # 可选，默认 "dping-server"
  version: "2026.6.25"  # 可选

  network:
    bind-ip:
      - "0.0.0.0"

  probe-server:  # 原 api-server
    port:
      - 6666

  speedtest-server:
    port:
      - 6667

  encrypt:
    algorithm: chacha20
    key: "your-secret-key"
    require-enc: follow  # yes | no | follow (default)
```

### 客户端配置 (`client.yaml`)
```yaml
dping-cli:
  api:
    endpoint:
      - "server:6666"
    enc_key: "your-secret-key"
```

## 命令行使用

### 服务器
```bash
# 使用配置文件
dping-server -c server.yaml

# 自定义端口
dping-server --probe-server-port 6666,16666

# 无配置文件（使用默认值）
dping-server
```

### 客户端
```bash
# 不加密
dping-cli probe --endpoint server:6666 --type ping --target example.com

# 使用加密
dping-cli probe --endpoint server:6666 --type ping --target example.com --enc "key"

# 使用配置文件
dping-cli -c client.yaml probe --type ping --target example.com
```

## 向后兼容性

- ✅ 配置文件中的 `name` 和 `version` 字段现在有默认值，不再强制要求
- ✅ `probe-server` 是新的标准字段名
- ✅ 所有文档和配置示例已更新
- ✅ 命令行参数已更新

## 注意事项

1. 如果使用旧的 `api-server` 配置字段，服务器会报错
2. 请更新所有配置文件使用 `probe-server`
3. 命令行参数 `--api-server-port` 已改为 `--probe-server-port`