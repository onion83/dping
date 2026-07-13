# YAML 配置解析兼容性背景

## 1. 背景

`dping-cli` 使用 `serde_yaml`（见 `Cargo.toml` 的 `serde_yaml = "0.9"`）解析 `examples/dping-cli.yaml` 等配置文件。我们在配置文件里大量使用锚点/别名（`&`/`*`）和合并键（`<<`）来复用片段，例如：

```yaml
endpoint: &endpoint
  server: 127.0.0.1:6666
  port: 6666
probe:
  <<: *endpoint        # 期望把 endpoint 的内容合并进来
  type: tcping
```

但 `serde_yaml` 不会把 `<<` 折叠进父映射，导致被合并的内容**被静默丢弃**。为此我们在 `crates/dping-cli/src/main.rs` 的 `apply_merge_keys()` 中手动重放 YAML 1.1 的合并语义。

本文档梳理这件事的来龙去脉：**规范为何分裂、各语言现状、Rust 为何依赖 “libyaml”、官方为何没有解释器，以及为什么这个补丁长期去不掉。**

## 2. 问题根因：YAML 1.1 与 1.2 Core 的规范分裂

- **合并键 `<<` 在 YAML 1.1 里有定义**，但在 **YAML 1.2 Core 中被删除**（它被视为 1.1 的“私货”，不属于 Core 子集）。
- `serde_yaml` 严格按 **YAML 1.2 Core** 实现，于是把 `<<` 当成一个普通的字符串键。上面那段配置在它眼里等价于：

  ```yaml
  probe:
    "<<": { server: 127.0.0.1:6666, port: 6666 }   # 字面量字符串 "<<" 成了字段名
    type: tcping
  ```

- `"<<"` 这个字段在 `ClientConfig` 结构体里不存在，于是这部分配置被悄无声息地丢掉——没有任何报错。

## 3. 我们的解决方案：apply_merge_keys

### 原理

对 `serde_yaml::from_str` 解析出的 `serde_yaml::Value`（JSON 风格 AST）做递归后处理：

1. 遇到 `Mapping`：先递归所有子值（自底向上，保证嵌套的 `<<` 先展开），再 `map.remove("<<")` 把合并键取出（同时从映射里删掉，避免反序列化时报“未知字段”）。
2. merge 的值有两种形态：`<<: *anchor`（单个映射）或 `<<: [ *a, *b ]`（序列），统一归一化成 `Vec` 后逐来源折叠。
3. 遍历每个来源映射，把它的键值**逐个插入**父映射，但**只有父映射还没有该键时才插入**（`if !map.contains_key(&k)`）——即“显式键优先、多个来源时早者优先”，这正是 YAML 1.1 的合并规则。
4. 遇到 `Sequence`：对列表元素继续递归；遇到标量：什么都不做。

### 调用链

关键点：**先解析成通用的 `serde_yaml::Value`（而不是一步到位成结构体），展开完 merge key 之后，才用 `from_value` 反序列化成强类型配置**（`crates/dping-cli/src/main.rs:516-520`）：

```rust
match serde_yaml::from_str::<serde_yaml::Value>(&content) {
    Ok(mut value) => {
        apply_merge_keys(&mut value);                       // 先展平 <<
        match serde_yaml::from_value::<dping::config::Config>(value.clone()) {
            // ... 再反序列化成真正的结构体
```

### 性能开销（可忽略）

- **时间复杂度 O(N)**，N 是 YAML 文档节点总数；配置通常几十到几百个节点，亚毫秒级。
- **唯一被复制的是“键”**：第 22 行 `map.keys().cloned().collect()` 把当前映射的键拷一份到 `Vec`，纯粹是为了绕开 Rust 借用检查（既要遍历又要 `remove`/`insert` 同一个 map）。值（`k`、`v`）在 `for (k, v) in src_map` 里是从来源映射**移动**出来的，没有深拷贝。
- **anchor 的数据重复发生在解析阶段**：`serde_yaml` 在 `from_str` 时就把别名 `*endpoint` 引用的数据深拷贝到别名位置，**与 `apply_merge_keys` 无关**——无论有没有这个函数，这份成本都在。
- **只在启动时加载配置文件时调用一次**，不在探测/请求热路径上。

## 4. 各语言 / 库对 merge key 的支持对比

| 语言 | 主流库 | `<<` 合并键支持 |
|------|--------|------------------|
| **Go** | `gopkg.in/yaml.v2` / `v3`（Canonical 出品，纯 Go 重写 libyaml） | ✅ 支持（K8s 生态的 `sigs.k8s.io/yaml` 包了 v2，天然支持） |
| **Python** | `PyYAML`、`ruamel.yaml` | ✅ 支持（含 `safe_load`） |
| **JS / TS** | `js-yaml`、`yaml`（npm） | ✅ 支持（明知 1.2 删了，仍主动保留以兼容现实配置） |
| **Java** | `SnakeYAML`、`jackson-dataformat-yaml` | ✅ 支持 |
| **Ruby** | `Psych`（标准库） | ✅ 支持 |
| **Rust** | `serde_yaml` / `serde_yaml_ng` | ❌ **不支持**（严格按 1.2 Core） |

值得注意：`js-yaml` 的维护者明确表态“merge key 在 1.2 被删，但我们仍支持”——大多数库的态度是**为了兼容现实配置文件（Compose、CI、K8s）而保留合并键**。Rust 的 `serde_yaml` 是少数站到“严格符合 1.2 Core”一侧的实现。

## 5. 为什么 Rust 的 serde_yaml 依赖 “libyaml”

一个常见误解是“Rust 通过 FFI 链接了系统的 C libyaml”。事实更微妙（`Cargo.lock` 中 `serde_yaml` 依赖 `unsafe-libyaml`）：

- **`unsafe-libyaml` 是用 `c2rust` 把 libyaml 的 C 源码机器翻译成的 `unsafe Rust`**（官方仓库原话：“libyaml translated from C to unsafe Rust with the assistance of c2rust”）。它不是 FFI 动态链接，而是**源码翻译**——变量名、裸指针、`unsafe` 块全保留，行为与原版 C libyaml 逐字节一致。
- **为什么选“翻译”而非“从零手写”**：
  1. `serde_yaml` 的维护者 dtolnay 是单兵作战、维护着几十个超流行 crate，一个干净的人工移植是持续沉重的人力投入；而 `c2rust` 翻译是一次性 + 上游一更新重新跑一遍即同步，几乎零人力。
  2. **行为保真优先**：机械翻译保证 Rust 端解析结果和全生态的 libyaml 完全对齐，杜绝“我们的解析器和别人不一样”这类兼容性 bug。
- **Rust 其实“会自己写”**：早期 `serde_yaml` 用的就是纯 Rust 的 `yaml-rust`；现在也有纯 Rust、无 `unsafe` 的 `saphyr`（带独立的 serde 桥接层）。`serde_yaml` 从 yaml-rust 切到 `unsafe-libyaml` 是**有意识权衡**（换行为保真度 + 减维护负担），而非“写不出来”。
- **merge key 缺失是“主动选择”，不是“写不出”**：Go 的 go-yaml 同样是 libyaml 的移植，却照样支持 merge key——说明基于 libyaml 算法与补 merge key 并不冲突。dtolnay 本可在 serde 层补，只是主动选择严格遵循 1.2 Core。

## 6. 各语言“自己写”的真相

把各语言拆开看，“基于 libyaml” 和 “从零写” 其实混在一起：

| 语言 | 库 | 怎么来的 |
|------|----|----------|
| **Ruby** | `Psych`（标准库） | 直接 **FFI 绑定 C libyaml**——最“依赖 libyaml”的其实是 Ruby |
| **Go** | `yaml.v2/v3` | **人工把 libyaml 算法重写成干净 Go**（pkg.go.dev 原话：“a pure Go port of the well-known libyaml C library”），且支持 merge key |
| **Python** | `PyYAML` | 从零纯 Python 实现（作者恰好也是 libyaml 作者 Kirill Simonov） |
| **JS** | `js-yaml` | 从零 JS 实现 |
| **Java** | `SnakeYAML` | 从零 Java 实现 |
| **Rust** | `serde_yaml` | **c2rust 机器翻译 libyaml**（unsafe Rust） |

结论：**“基于 libyaml 算法”和“支持 merge key”并不冲突**（Go 的移植就是证明）。所以 `serde_yaml` 不支持 `<<` 不是能力问题，是规范选择问题。

## 7. YAML 官方治理：为什么没有官方解释器

- YAML **现在已有官方组织**：`github.com/yaml/`（The YAML Project，含 `yaml-spec`、`yaml-grammar`、`yaml-test-suite`），并有商业实体 The YAML Company（yaml.com），YAML 1.3 正在开发中。
- **但标准组织只出“规范 + 官方一致性测试套件”，不出也不该出官方解释器**。类比：W3C 不出浏览器、IETF 不出 HTTP 服务器、ECMA/TC39 不出 JS 引擎——官方用 `yaml-test-suite`（每个用例给输入 YAML + 标准输出）当质量闸门，具体实现由各语言社区做。
- **单一解释器在 YAML 这里物理上不成立**：YAML 嵌进每种语言的类型系统（Rust 映射到 `serde`，Go 映射到 struct，Python 映射到 dict……），必须每种语言一个原生实现；维护 10+ 语言的官方实现是无底洞。
- **事实参考实现是 libyaml（C）**，现由 The YAML Project 接管维护（如 `yaml-serde`、`libyaml-rs` 等官方 fork），但**仍建立在 libyaml 之上**。
- **坑的真正根源是规范自身分裂**：merge key 在 1.1 里有、1.2 Core 里被删，官方测试套件也反映了这种分裂。The YAML Project 正在做的 **1.3** 正是想厘清这类 1.1/1.2 的混乱。

## 8. 结论：apply_merge_keys 为什么去不掉

1. **根因是规范 1.1/1.2 对 merge key 的定义分裂**，dtolnay 选择 1.2 Core 是规范内的合法选择，于是 `<<` 被当普通键。
2. **换 `serde_yaml_ng` 没用**：它是 `serde_yaml` 的 fork，底层仍是同一个 `unsafe-libyaml` 引擎，merge key 照样不支持，libyaml 的历史隐患也照样带着。
3. **真正的出路是迁到基于 `saphyr` 的纯 Rust 方案**（无 unsafe、无 transpiled libyaml），但 `saphyr` 不是 `serde_yaml::` 的简单替换，迁移成本比换 `serde_yaml_ng` 大得多，需评估是否值得。
4. **跨语言互传注意**：若将来服务端/前端用 Go 或 JS 读写同一份含 `<<` 的配置，它们会原生解析；但若 Go 解析后 re-marshal，`<<` 会被**展平**（合并键消失），再喂给 Rust 侧时 `apply_merge_keys` 找不到 `<<` 直接跳过，反而更省事、不会出错。

> 一句话：`apply_merge_keys` 是在 `serde_yaml` 的 AST 上手动重放 YAML 1.1 合并语义的补丁。它不是 Rust 解析不了 YAML，而是上游故意按 1.2 Core 实现、把合并键留给用户处理；只要严格守 1.2 Core，无论 Rust 还是 Go、翻译还是手写在 libyaml 之上，都得自己处理。
