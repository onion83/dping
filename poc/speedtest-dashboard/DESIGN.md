# Speedtest Dashboard 设计文档

## 1. 整体架构

### 布局设计（参考用户提供的截图）

```
┌─ Title Bar ─────────────────────────────────────────────┐
│ Speedtest Dashboard  ↓ Downloading                      │
├──────────────────┬──────────────────────────────────────┤
│ Progress         │ Download                              │
│ [████████] 65%   │ 456.78 Mbps                           │
│                  │ ▁▂▃▅▆▇█▇▆▅▃▂▁ (sparkline)            │
├──────────────────┤ Upload                                │
│ Live Speed       │ 234.12 Mbps                           │
│ (gauge)          │ ▁▂▃▅▆▇█▇▆▅▃ (sparkline)              │
╰──────────────────┴──────────────────────────────────────╯
│ Network Stats                                            │
│ PING │ JITTER │ LOSS                                   │
└─────────────────────────────────────────────────────────┘
```

### 区域划分

| 区域 | 占比 | 内容 |
|------|------|------|
| Title Bar | 固定 3 行 | 标题 + 当前阶段 |
| Main Content | 自适应 | 左侧 Progress+Gauge，右侧 Download/Upload |
| Network Stats | 固定 6 行 | 三列统计表格 |

**左右比例**: 左侧 35% : 右侧 65%

---

## 2. 组件详细设计

### 2.1 Progress Bar（进度条）

- **位置**: 左上角
- **Widget**: ratatui `Gauge`
- **样式**: 青色填充，白色边框
- **标签**: 百分比数字（如 `75%`）
- **数据来源**: `App.progress` (0.0 ~ 1.0)

```rust
let gauge = Gauge::default()
    .block(Block::default().title(" Progress ").borders(Borders::ALL))
    .gauge_style(Style::default().fg(Color::Cyan))
    .ratio(app.progress)
    .label("75%");
```

### 2.2 Live Speed Gauge（实时速度仪表盘/码表）

- **位置**: 左下角（Progress 下方）
- **Widget**: 自定义 `SpeedGaugeWidget`
- **用途**: 显示当前活跃速度的实时仪表盘

#### 视觉特征

```
╭─ Live Speed ───────────╮
│                         │
│        456.8             │  ← 大号速度值（颜色编码）
│        Mbps             │  ← 单位（灰色）
│   ░░███████████████░░    │  ← 半圆弧形刻度
│  0                 1000  │  ← 刻度范围
╰─────────────────────────╯
```

#### 实现细节

1. **半圆弧形刻度**
   - 底行：`░` 背景 + `█` 填充（宽度自适应）
   - 顶行：`▄` 或 `▖` 字符（每隔一个位置）
   - 颜色渐变：绿(0-40%) → 黄(40-75%) → 红(75-100%)

2. **数值显示**
   - 居中显示当前速度值
   - 自动单位切换：≥1000 Mbps 显示为 Gbps
   - 颜色根据阈值动态变化

3. **刻度标记**
   - 左下角: `0`
   - 右下角: 最大值 (`1000` 或 `1k`)

#### 代码结构

```rust
struct SpeedGaugeWidget {
    value: f64,        // 当前速度
    max_value: f64,    // 最大量程 (1000)
    label: String,     // 标题 ("Live Speed" / "Peak Speed")
    unit: String,      // 单位 ("Mbps")
}

impl Widget for SpeedGaugeWidget {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // 1. 绘制边框和标题
        // 2. 计算显示值（自动缩放到 Gbps）
        // 3. 绘制大号数值 + 单位
        // 4. 绘制半圆弧形刻度（底行 + 顶行）
        // 5. 绘制范围标记（0 和 max）
    }
}
```

### 2.3 Download / Upload Panel（速度面板）

- **位置**: 右侧上下排列
- **内容**:
  1. 当前速度值（1 行，大号字体，颜色编码）
  2. Sparkline 曲线图（剩余空间）

#### 样式

```
╭─ Download ──────────────╮
│ 456.78 Mbps              │  ← 绿/黄/红色
│ ▁▂▃▅▆▇█▇▆▅▃▂▁▂▃▅▆     │  ← Sparkline
╰──────────────────────────╯

╭─ Upload ─────────────────╮
│ 234.12 Mbps               │  ← 蓝/黄/红色
│ ▁▂▃▅▆▇█▇▆▅▃▂▁▂▃▅▆▇      │  ← Sparkline
╰──────────────────────────╯
```

#### 数据流

```
SpeedtestRunner (每秒采样)
    │
    ├── EmaSmoother.update(raw_speed) → smooth_speed
    │
    └── VecDeque::push_back(smooth_speed)
        └── if len > 80: pop_front()  // 环形缓冲区
            └── Sparkline widget 渲染
```

### 2.4 Network Stats Table（网络统计表格）

- **位置**: 底部固定区域
- **格式**: 表格形式，三列

```
╭─ Network Stats ────────────────────────────╮
│  PING    │ JITTER   │ LOSS                │
│ 18.5 ms  │ 0.35 ms  │ 1.02%               │
╰────────────────────────────────────────────╯
```

#### 颜色阈值

| 指标 | 良好 (绿) | 一般 (黄) | 较差 (红) |
|------|-----------|-----------|-----------|
| PING | < 25 ms | 25~80 ms | > 80 ms |
| LOSS | < 1% | 1~5% | > 5% |

---

## 3. 数据结构与算法

### 3.1 采样点结构体

```rust
#[derive(Debug, Clone, Serialize)]
pub struct SpeedtestSample {
    pub elapsed_secs: u64,
    pub phase: TestPhase,
    pub speed_mbps: f64,
    pub smooth_mbps: f64,
    pub bytes_transferred: u64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub loss_pct: f64,
    pub progress: f64,
}
```

### 3.2 EMA 平滑算法

用于平滑速度波动，防止仪表盘指针抖动：

```rust
struct EmaSmoother {
    alpha: f64,           // 平滑系数 (0.25)
    value: Option<f64>,   // 上次平滑值
}

impl EmaSmoother {
    fn update(&mut self, sample: f64) -> f64 {
        let smoothed = match self.value {
            Some(prev) => self.alpha * sample + (1.0 - self.alpha) * prev,
            None => sample,
        };
        self.value = Some(smoothed);
        smoothed
    }
    
    fn reset(&mut self) {
        self.value = None;  // 切换阶段时重置
    }
}
```

**α 参数选择**：
- α = 0.25：响应快但有一定平滑度
- 更小的 α (如 0.1)：更平滑但响应慢
- 更大的 α (如 0.5)：响应快但抖动明显

### 3.3 Ramp Envelope（模拟真实测速曲线）

真实 speedtest 的速度曲线不是恒定的：

```
速度
  │     ╭──────╮
  │    ╱        ╲
  │   ╱          ╲
  │  ╱            ╲
  │╱              ╲_____
  └────────────────────→ 时间
   ↑ 快速上升  维持  缓慢下降
```

实现：

```rust
fn ramp_envelope(t: f64) -> f64 {
    if t < 0.15 { t / 0.15 }                          // 0-15%: 快速上升
    else if t < 0.75 { 1.0 }                          // 15-75%: 稳定维持
    else { 1.0 - (t - 0.75) / 0.25 }                  // 75-100%: 缓慢下降
}
```

---

## 4. 事件循环与渲染

### 4.1 主循环结构

```rust
#[tokio::main]
async fn main() -> Result<()> {
    setup_terminal();
    
    let mut app = App::new();
    
    loop {
        terminal.draw(|f| ui(f, &app))?;
        
        // 事件处理（带超时）
        if poll(timeout)? {
            handle_input()?;
        }
        
        // 定时更新状态（10 FPS）
        if elapsed >= tick_rate {
            app.update();
        }
        
        // 测试完成自动退出
        if complete { break; }
    }
    
    restore_terminal();
    print_summary();
    Ok(())
}
```

### 4.2 刷新率

- **目标帧率**: 10 FPS (100ms interval)
- **实际刷新**: 取决于终端渲染性能
- **数据更新频率**: 与帧率同步（每次 tick 都更新模拟数据）

### 4.3 退出机制

1. **手动退出**: 按 `q` 或 `Esc`
2. **自动退出**: 测试完成后等待 3 秒显示结果摘要

---

## 5. 颜色主题

### 速度颜色映射

```rust
fn speed_color(ratio: f64) -> Color {
    if ratio < 0.4 { Color::Green }      // 低速: 绿色
    else if ratio < 0.75 { Color::Yellow } // 中速: 黄色
    else { Color::Red }                    // 高速: 红色
}
```

### 全局配色方案

| 元素 | 颜色 | 用途 |
|------|------|------|
| 标题文字 | Cyan | 主标题高亮 |
| 边框 | White | 所有面板边框 |
| 进度条填充 | Cyan | 进度指示 |
| Download 曲线 | Green | 下载历史曲线 |
| Upload 曲线 | Blue | 上传历史曲线 |
| 数值良好 | Green | 低延迟、低丢包 |
| 数值警告 | Yellow | 中等延迟 |
| 数值危险 | Red | 高延迟、高丢包 |

---

## 6. 文件组织

```
examples/speedtest-dashboard/
├── Cargo.toml              # 项目配置
├── README.md               # 使用说明
├── DESIGN.md               # 本文档
└── src/
    └── main.rs             # 完整单文件实现 (~650 行)
        ├── Data Structures
        │   ├── TestPhase (enum)
        │   └── SpeedtestSample (struct)
        ├── Core Components
        │   ├── EmaSmoother (struct + impl)
        │   └── SpeedGaugeWidget (struct + Widget impl)
        ├── App State
        │   └── App (struct + impl with update/logic methods)
        ├── UI Rendering
        │   ├── ui() (主渲染函数)
        │   ├── render_title()
        │   ├── render_main_content()
        │   ├── render_progress_bar()
        │   ├── render_speed_gauge()
        │   ├── render_download_panel()
        │   ├── render_upload_panel()
        │   └── render_network_stats()
        └── Entry Point
            └── main() (terminal setup + event loop)
```

---

## 7. 后续集成到 dping-cli 的步骤

1. **提取组件**
   - 复制 `EmaSmoother` → `crates/dping-cli/src/smoother.rs`
   - 复制 `SpeedGaugeWidget` → `crates/dping-cli/src/gauge.rs`
   
2. **添加 CLI 参数**
   ```bash
   dping-cli speedtest --view dashboard  # 仪表盘模式
   dping-cli speedtest --view simple     # 默认文本模式
   ```

3. **修改 speedtest 流程**
   - 从阻塞调用改为异步 channel 推送
   - 使用 `tokio::mpsc` channel 发送 `SpeedtestSample`
   - DashboardApp 作为消费者实时接收并渲染

4. **集成测试**
   - 验证 TCP speedtest 流式输出
   - 验证 UDP speedtest 流式输出
   - 测试不同终端尺寸下的布局适配