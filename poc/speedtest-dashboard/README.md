# Speedtest Dashboard Demo

基于 ratatui 的 TUI 速度测试仪表盘，**固定布局版本**。

## 运行

```bash
cd examples/speedtest-dashboard && cargo run
```

按 `q` 或 `Esc` 退出。

## 布局（固定）

```
┌──────────────────┬──────────────────────┐
│ Progress          │ Download             │
│ [████████░░] 65% │ 456.78 Mbps          │
│                   │ ▁▂▃▅▆▇█▇▆▅▃▂▁      │
├──────────────────┼──────────────────────┤
│ ↓ download        │ Upload               │
│ 456.78 Mbps       │ 234.12 Mbps          │
│                   │ ▁▂▃▅▆▇█▇▆▅▃         │
├──────────────────┴──────────────────────┤
│ Network Stats                           │
│ PING   │ JITTER │ LOSS                 │
│ 20 ms  │ 0.1 ms │ 30%                  │
└─────────────────────────────────────────┘
```

### 面板说明

| 面板 | 内容 |
|------|------|
| **Progress** (左) | 进度条 + 实时速度值 + 当前阶段指示 |
| **Download** (右上) | 下载速度 + 历史曲线 (Sparkline, 青色) |
| **Upload** (右中) | 上传速度 + 历史曲线 (Sparkline, 蓝色) |
| **Network Stats** (底) | PING / JITTER / LOSS 三列统计 |

## 技术要点

- **EMA 平滑** (α=0.25): 防止速度抖动
- **颜色编码**: 绿(正常) → 黄(偏高) → 红(过高)
- **Ramp Envelope**: 模拟真实 speedtest 曲线
- **10 FPS**: 100ms 刷新率

## 数据结构

```rust
pub struct App {
    // Speed history for sparklines
    pub download_speeds: Vec<u64>,
    pub upload_speeds: Vec<u64>,
    // Current smoothed values (EMA)
    pub smooth_download: f64,
    pub smooth_upload: f64,
    // Network metrics
    pub current_ping: f64,
    pub current_jitter: f64,
    pub current_loss: f64,
    // Test state
    pub progress: f64,
    pub phase: TestPhase,  // Download | Upload | Complete
}
```

## 后续集成

1. 将组件移到 `crates/dping-cli/src/dashboard.rs`
2. 添加 `--view dashboard|simple` CLI 参数
3. 对接真实 speedtest 数据流 (channel)
4. 替换模拟数据为实际测量值
