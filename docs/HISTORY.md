# 开发记录

> 记录每次代码提交的变更内容

---

## 2026-06-23

### API 响应结构重构

**变更内容**：
- 将 ApiResponse 从平铺结构改为嵌套结构
- 新增 `ServerInfo` 和 `ClientInfo` 子结构体
- 顶层字段：`status`, `message`, `server`, `client`, `version`, `timestamp`, `data`

**修改文件**：
- `src/proto.rs`：结构体定义
- `crates/dping-server/src/main.rs`：响应构建逻辑
- `apitest/api-ping.hurl`：测试断言更新
- `docs/api.md`：文档更新

**原因**：
- 提高可读性，将相关字段分组
- 更好的扩展性，每个对象可独立扩展
- 符合 REST API 设计惯例

### 文档管理规范建立

**变更内容**：
- 建立文档管理规范：PLAN_0.md（初始版本）、PLAN_CURRENT.md（当前计划）、HISTORY.md（开发记录）
- 删除 `docs/api-review.md`（所有审查问题已解决）

**修改文件**：
- `docs/PLAN.md` → `docs/PLAN_0.md`：重命名，不再修改
- `docs/PLAN_CURRENT.md`：新建，当前计划文档
- `docs/HISTORY.md`：新建，开发记录
- `docs/api-review.md`：删除

---

