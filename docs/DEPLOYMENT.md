# 构建与发布

## 当前公开预览（2026-11-30）

- 默认构建：`cargo build --release --workspace --locked`，生成 Server 和 CLI。默认构建不再引用本地 vendor/iperf3 二进制。
- iperf3 集成默认关闭；启用后从 PATH 调用外部 `iperf3`，需在运行节点安装并验证版本。原生 TCP/UDP 测速不依赖它。
- 使用当前稳定版 Rust；最低支持版本尚未建立验证矩阵。当前默认监听 `127.0.0.1`，远程访问须显式配置地址。
- 发布前执行 workspace 的 fmt、clippy、test，并在干净检出中构建。CI 文件存在不等于对应平台已通过。
- 核对仓库示例中的个人节点、域名、路径和固定密钥；公开示例改用保留地址及占位密钥。已有个人配置不要直接覆盖。
- 根目录已提供 [MIT LICENSE](../LICENSE)，三包 Cargo 元数据统一声明 MIT；仍需核对第三方依赖及移植代码的许可证。
- Release 应同时提供两端产物、对应源码提交及校验文件；不要用日期版本号代替提交标识。
- `make dist` 包含私有 Ansible 部署副作用；仅准备 GitHub 构建产物时使用 Cargo 或明确的单平台目标。

下面保留旧审查记录，其内嵌 iperf3 描述已被当前实现取代；外部私有 playbook 本轮未重新验证。

## 本次本地验证（2026-11-30）

- 文档相对链接检查与 `git diff --check` 通过。
- `cargo test --workspace --locked` 完成编译；共享库 64 项通过，CLI 8 项通过、3 项失败。
- 3 项失败均发生在 UDP 回环测试绑定 socket 时，环境返回 `Operation not permitted`，未完成协议行为验证；测试在 CLI 阶段终止，不能据此声称 Server 测试或完整 workspace 测试通过。
- 本轮未执行远程部署、GitHub 推送、跨平台构建及在线平台检测。

## 历史审查（2026-10-30）

本次未执行 Makefile 发布目标、Ansible、远程部署、GitHub 建仓或推送。下文记录现有流程及待议方向，不代表已批准修改发布架构。

## Makefile

目标名称区分大小写，现有发布入口是小写 `make dist`，没有 `DIST` 目标。

| 目标 | 构建内容 | 副作用 |
|---|---|---|
| 默认 `make` | 当前本机 macOS Server | 编译，不部署 |
| `linux-amd64` / `linux-arm64` | 对应 Linux Server 与 CLI | 拷贝到 dist |
| `server-linux-amd64` / `server-linux-arm64` | 对应 Linux Server | 拷贝到 dist |
| `macos-arm64` | macOS ARM64 两端 | 拷贝到 dist |
| `dist` | Linux 两架构仅 Server，macOS ARM64 两端 | 更新 macOS 稳定链接，随后调用 Ansible |

版本来自 Cargo.toml。只有显式 `set-version` 才更新日期；同一天重新编译不保证文件名唯一。切分支、修改源码不等于更新 PATH 指向的已安装程序。

`make dist` 不构建 Linux CLI，当前 Ansible 也不分发 CLI。在 PVE 或其他 Linux 节点使用客户端时，需要独立确认客户端更新；完整 UDP 统计变更建议双端配套。

## Ansible

Makefile 默认引用控制机 `~/ansible/vps.ini` 与 `~/ansible/dist-dping.yaml`，可以通过变量覆盖。实际 inventory、密钥及部署配置不写入此文档。

现有 playbook：读取版本与架构 → 停服务 → 上传 Server 和配置 → 创建链接 → 启动 → 打印进程状态。普通节点使用 systemd，特殊节点使用既有 init 脚本。

已发现但未实施的优化：

1. 先上传并校验产物，最后切换重启，避免复制失败后服务保持停止。
2. 使用服务管理模块，不通过宽泛 `pgrep -f` 强杀进程。
3. `systemctl restart` 后的 `echo` 可能掩盖失败；`pgrep || echo 未运行` 也不会使任务失败。应真实校验服务状态、健康接口和版本。
4. 逐台发布并验证，失败恢复旧二进制链接与配置。需记录不可变的构建标识，避免同日期覆盖导致无法回退。
5. 明确配置是否随发布覆盖，先备份，避免把本地示例当作所有节点的实际配置。
6. 可选构建/部署 Linux CLI，区分 Server 节点与客户端节点。

当前提交继续保留原有内嵌 iperf3 构建方式，依赖未跟踪的本地 vendor/iperf3 资产；因此“本机测试通过”不证明干净克隆可以构建。误操作引入的外部 iperf3 依赖版本不属于本次提交。若后续采纳，部署需补依赖检查。

## 方案讨论结论

- Ansible 适合现有多架构、SSH 分发、systemd 管理的二进制场景，现阶段无须因为工具年代而更换。
- 如果不满意 YAML 或操作体验，可另评估 Fabric/pyinfra、轻量 SSH 脚本、或给 Ansible 增加执行界面；本轮未安装或迁移。
- 自用节点部署与公开软件分发是两件事。GitHub Release 的构建产物、校验文件及安装说明可独立于私有部署实现。
- Docker/Kubernetes 增加的环境封装、实例编排与恢复能力需要实际需求支撑，不以组件多少评价先进性。
- 滚动发布需代理、就绪状态、应用优雅退出配合。后台消费者还需停止领任务、提交结果、ACK 与幂等；Kubernetes 不保证业务任务恰好执行一次。
