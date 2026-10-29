# 构建与发布现状（2026-10-30 只读审查）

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
