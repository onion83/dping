# 使用场景

本文按排障与日常使用场景组织命令。构建和最小启动步骤见 [README](../README.md)，请求与响应字段见 [API](api.md)，实现结构见 [设计说明](design.md)。命令按当前 CLI 定义整理；截图为历史运行示例，节点、版本和数值不代表当前环境。

## 准备节点与客户端

先运行 `cargo build --release --workspace --locked`。下文假设已将 `target/release` 加入 PATH；在仓库根目录可执行：

```bash
export PATH="$PWD/target/release:$PATH"
dping-cli --help
dping-cli probe --help
```

在每个节点准备 `server.yaml`，将监听地址改为该节点实际地址，并替换密钥：

```yaml
dping-server:
  network:
    bind-ip: [127.0.0.1]
    port: [6666]
  probe:
    enable: true
    encrypt:
      key: "REPLACE_WITH_A_LONG_RANDOM_SECRET"
      require-enc: yes
  speedtest:
    enable: true
    port: [6667]
    data: random
    iperf3:
      enable: false
  shell:
    enable: false
  remote:
    enable: false
```

```bash
dping-server -c server.yaml
```

API 使用 TCP 6666，原生测速使用 TCP/UDP 6667。远程部署时需要放通对应端口并限制来源；测速端口不受 API 密钥保护。不带配置启动时默认绑定回环地址，其他机器无法访问。

在客户端保存 `client.yaml`；以下为文档示例地址，使用前替换为真实节点：

```yaml
dping-cli:
  probe:
    endpoint:
      - "192.0.2.10:6666|isp-a,east|东部 A"
      - "192.0.2.20:6666|isp-b,west|西部 B"
    sequence: parallel
    encrypt:
      key: "REPLACE_WITH_A_LONG_RANDOM_SECRET"
  speedtest:
    endpoint:
      - "192.0.2.10:6667|isp-a,east|东部 A"
      - "192.0.2.20:6667|isp-b,west|西部 B"
    sequence: order
```

`-c` 放在子命令前。命令行覆盖 YAML，未指定的项目使用配置或默认值。端点格式为 `地址|标签列表|显示名称`；IPv6 带端口写成 `[2001:db8::10]:6666`。建议把带逗号的标签写在 YAML 中，避免与命令行 endpoint 列表分隔符混淆。

`--tags isp-a,east` 对有标签的节点使用 AND 匹配且不区分大小写；**无标签节点仍会被包含**。需要精确分组时，应给所有节点设置标签。

## 比较不同运营商到同一目标的质量

```bash
dping-cli -c client.yaml probe ping 1.1.1.1 --count 20 --interval 500 --sequence parallel
dping-cli -c client.yaml probe tcping example.com --port 443 --count 20 --tags isp-a
```

这里测量的是各个 **Server → 目标** 的路径。先比较丢包和延迟分位数，再看平均值与抖动；单次结果受目标限速和当时负载影响。并行模式便于比较相近时间段，`--sequence order` 则逐节点执行。

原生 ICMP 需要系统权限，Linux 通常需要 root 或 `CAP_NET_RAW`；可尝试 `--ping-mode os` 使用系统 ping，但仍受系统权限策略约束。ICMP 不通时可用 TCP 443 检查应用端口可达性。当前 `tcping` 的 `syn` 与 `full` 都调用 TCP connect，不能据此区分半开 SYN 与完整连接测试。

![多节点 Ping](screenshot/dping-cli_probe_ping.png)
![多节点 TCPing](screenshot/dping-cli_probe_tcping.png)

## 排查 IPv4、IPv6 与 DNS 差异

```bash
dping-cli -c client.yaml probe dns example.com --qtype A --dns 1.1.1.1
dping-cli -c client.yaml probe dns example.com --qtype AAAA --dns 1.1.1.1
dping-cli -c client.yaml probe httping https://example.com --inet ipv4 --count 10
dping-cli -c client.yaml probe httping https://example.com --inet ipv6 --count 10
dping-cli -c client.yaml probe mtr 1.1.1.1 --count 10
```

DNS 查询在服务端执行。检查解析结果与实际连接地址，区分解析失败、没有对应地址族记录和目标连接失败。probe 的 `--inet` 控制目标探测地址族，并不意味着 CLI 到 Server 的连接也切换了地址族。若要验证 IPv6 节点入口，可显式指定 `--endpoint '[2001:db8::10]:6666'`。

MTR 需要节点安装系统 `mtr` 并具备相应权限；中间跳不响应不一定表示业务流量丢失，应结合后续跳和终点结果判断。

![DNS 查询结果](screenshot/dping-cli_probe_dns.png)
![HTTPing IPv4 与 IPv6](screenshot/dping-cli_probe_httping.png)

## 检查网站响应与证书

```bash
dping-cli -c client.yaml probe httpcheck https://example.com
dping-cli -c client.yaml probe sslinfo example.com --port 443
dping-cli -c client.yaml probe httpcheck https://example.com --view json > httpcheck.json
```

`httping` 用于观察首字节耗时，`httpcheck` 查看状态码、响应头与正文摘要，`sslinfo` 查看证书信息。网站能建立 TCP 连接并不代表 HTTP 响应或证书符合预期，可以按 TCP → HTTP → TLS 信息逐层核对。

probe、unlock、shell 支持 `--view simple`、`tui`、`json`；JSON 适合保存后比较。导出文件可能包含目标响应或节点信息，分享前应检查内容。

![HTTP 响应摘要](screenshot/dping-cli_probe_httpcheck.png)
![证书信息](screenshot/dping-cli_probe_sslinfo.png)

## 测量客户端到节点的带宽

```bash
# 单节点，先下载后上传；各方向运行 10 秒
dping-cli -c client.yaml speedtest --tags isp-a --mode tcp --bidir both --dl-timeout 10 --ul-timeout 10 --dl-concurrency 4 --ul-concurrency 4

# 同时双向
dping-cli -c client.yaml speedtest --tags isp-a --mode tcp --bidir pair

# UDP 从较小 payload 开始
dping-cli -c client.yaml speedtest --tags isp-a --mode udp --bidir both --udp-packet-size 1400 --dl-timeout 10 --ul-timeout 10
```

测速发生在 **CLI ↔ Server**：`dl` 为 Server → CLI，`ul` 为 CLI → Server，`both` 为依次双向，`pair` 为同时双向。使用 6667 数据端口，不是 API 的 6666。多节点并行测速会争用客户端出口，比较节点带宽时宜先用 `--sequence order`。

吞吐基于应用数据量，受并发、CPU、MTU、socket 缓冲与路径容量影响。UDP 无节制发送可能主动造成拥塞；丢包高不等于线路故障，jitter 也不是 RFC 3550 单向 transit jitter。报告缺失时可能仅有部分统计，未知对端接收量显示为 0 时不能当作真实零吞吐，详见 [UDP 测速说明](UDP_SPEEDTEST.md)。

测速会实际消耗两端带宽；`--enc` 不适用于独立测速通道。

![TCP 测速结果](screenshot/dping-cli_speedtest.png)

## 测量节点到 HTTP 下载源的速度

```bash
# 将 URL 换为自己准备的测试文件
dping-cli -c client.yaml probe httpload https://example.com/test.bin --load-type download --coroutine 4 --timeout 10000
```

`httpload` 的流量发生在 **Server ↔ HTTP 目标**，不会把测试文件下载到 CLI。它适合检查节点访问下载源的能力，不能代替客户端到节点的 speedtest。目标文件大小、源站限速及并发数都会影响结果；`--timeout` 使用毫秒，而 speedtest 的 `--dl-timeout` / `--ul-timeout` 使用秒。

上传模式使用 `--load-type upload`，应指向自己控制且支持上传请求的测试服务，会实际向目标发送数据。未提供目标时可使用 `--httpload-preset cn` 或 `cb`，预设第三方地址的可用性需要当次确认。

![HTTP 下载负载测试](screenshot/dping-cli_probe_httpload.png)

## 检查平台可用性

```bash
dping-cli unlock --list-platform
dping-cli -c client.yaml unlock --endpoint 192.0.2.10:6666 --platform Netflix,ChatGPT --timeout 15
dping-cli -c client.yaml unlock --endpoint 192.0.2.10:6666 --platform-group ai --coroutine 5
```

此处显式指定 API endpoint，密钥可回退使用 `probe.encrypt.key`。长期使用可单独配置 `dping-cli.unlock.endpoint`。按地区筛选使用 `--region jp` 等地区代码；平台与分组以 `--list-platform` 为准。这里的 timeout 单位为秒。

结果表示节点当次请求的观察，不等同于账户权限或长期可用性。平台可能调整接口或风控规则，失败时结合具体错误复查。平台说明与截图见 [平台可用性检测](unlock-check-platforms.md)。

## 在节点执行命令与传输文件

在前述服务端配置中将 `shell.enable`、`remote.enable` 改为 `true` 后重启服务。两者默认关闭，启用后仍强制要求认证隧道，回环访问也不例外。握手密钥统一来自 `probe.encrypt.key`。

```bash
# 命令在服务端执行；外层引号避免本地 shell 提前展开
dping-cli -c client.yaml shell 'uname -a' --endpoint 192.0.2.10:6666

# 从节点下载文件到已经存在的本地目录
mkdir -p downloads
dping-cli -c client.yaml remote get /tmp/report.txt ./downloads --endpoint 192.0.2.10:6666

# 由节点访问 URL，再传回本地；替换为实际文件地址
dping-cli -c client.yaml remote get https://example.com/test.bin ./downloads --endpoint 192.0.2.10:6666

# 上传本地文件到节点，目标目录应已存在且可写
dping-cli -c client.yaml remote put ./report.txt /tmp/report.txt --endpoint 192.0.2.10:6666
```

命令与文件操作使用服务端进程的权限；Shell 可在支持的系统上配置执行用户。`remote get` 的目标是本地目录，同名本地文件可能被覆盖；`remote put` 受服务端过滤规则与覆盖策略控制，默认不覆盖已有文件而改名保存，单次上传请求上限为 64 MiB。

多 endpoint 下载按 selector 选择节点；上传可使用 `--sequence order` 或 `parallel`。`remote get --concurrency` 当前为预留参数，不代表已经实现多流下载。协议和访问策略见 [加密说明](ENCRYPTION.md)。

![多节点 Shell](screenshot/dping-cli_shell.png)
![文件下载](screenshot/dping-cli_remote.png)

## 常见排查入口

| 现象 | 优先检查 |
|---|---|
| 远程连接失败 | 监听是否仍为 127.0.0.1、API/测速端口是否用错、节点防火墙 |
| `Encryption required` / 握手失败 | 两端 PSK 是否一致、客户端是否加载了配置、服务端 require-enc 策略 |
| Shell / Remote 不可用 | 功能是否启用、是否真正经过隧道、路径或执行权限 |
| 标签筛选结果不符合预期 | 节点是否全部带标签、多个标签是否同时匹配 |
| 单元测试通过但平台检测失败 | 外网、DNS、系统工具及平台接口状态；离线测试不覆盖这些条件 |

需要复现时保存两端版本、命令、脱敏配置和输出；`--debug` 可辅助查看请求细节，分享日志前检查敏感内容。
