use crossterm::{
    event::{self, Event, KeyCode},
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    execute,
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, Paragraph, Sparkline},
    Frame, Terminal,
};
use std::io;
use std::time::{Duration, Instant};

// ─── Constants ──────────────────────────────────────────────

const MIN_CANVAS_WIDTH: u16 = 50;
const MIN_CANVAS_HEIGHT: u16 = 20;
const MAX_CANVAS_WIDTH: u16 = 90;
const MAX_CANVAS_HEIGHT: u16 = 28;
const CANVAS_SCALE: f32 = 0.8; // 80% of terminal area

// ─── Data structures ────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum TestPhase {
    Download,
    Upload,
    Complete,
}

struct EmaSmoother {
    alpha: f64,
    value: Option<f64>,
}

impl EmaSmoother {
    fn new(alpha: f64) -> Self {
        Self { alpha, value: None }
    }

    fn update(&mut self, sample: f64) -> f64 {
        let s = match self.value {
            Some(p) => self.alpha * sample + (1.0 - self.alpha) * p,
            None => sample,
        };
        self.value = Some(s);
        s
    }

    fn reset(&mut self) {
        self.value = None;
    }
}

// ─── App state ──────────────────────────────────────────────

struct App {
    download_speeds: Vec<u64>,
    upload_speeds: Vec<u64>,
    current_download: f64,
    current_upload: f64,
    smooth_download: f64,
    smooth_upload: f64,
    current_ping: f64,
    current_jitter: f64,
    current_loss: f64,
    progress: f64,
    phase: TestPhase,
    max_speed: f64,
    start_time: Instant,
    ema_dl: EmaSmoother,
    ema_ul: EmaSmoother,
}

impl App {
    fn new() -> Self {
        Self {
            download_speeds: vec![],
            upload_speeds: vec![],
            current_download: 0.0,
            current_upload: 0.0,
            smooth_download: 0.0,
            smooth_upload: 0.0,
            current_ping: 20.0,
            current_jitter: 0.5,
            current_loss: 0.01,
            progress: 0.0,
            phase: TestPhase::Download,
            max_speed: 2000.0,
            start_time: Instant::now(),
            ema_dl: EmaSmoother::new(0.25),
            ema_ul: EmaSmoother::new(0.25),
        }
    }

    fn update(&mut self) {
        let elapsed = self.start_time.elapsed().as_secs_f64();
        let total = 15.0;
        let prog = (elapsed / total).min(1.0);

        // Simulate speed with realistic patterns
        let base_dl = 800.0;
        let base_ul = 400.0;
        let vary = 300.0 * (elapsed * 0.5).sin() + 100.0 * (elapsed * 1.7).cos();
        let noise = rand::random::<f64>() * 80.0 - 40.0;

        match prog {
            p if p < 0.48 => {
                if self.phase != TestPhase::Download {
                    self.phase = TestPhase::Download;
                    self.ema_dl.reset();
                }
                let r = ramp(p / 0.48);
                self.current_download = (base_dl + vary + noise) * r.max(0.02);
                self.current_upload = 0.0;
            }
            p if p >= 0.52 && p < 0.95 => {
                if self.phase != TestPhase::Upload {
                    self.phase = TestPhase::Upload;
                    self.ema_ul.reset();
                }
                let r = ramp((p - 0.52) / 0.43);
                self.current_download = 0.0;
                self.current_upload = (base_ul + vary * 0.5 + noise * 0.8) * r.max(0.02);
            }
            _ => {
                self.phase = TestPhase::Complete;
                self.current_download = 0.0;
                self.current_upload = 0.0;
            }
        }

        self.current_ping = 15.0 + 8.0 * (elapsed * 0.35).cos() + rand::random::<f64>() * 2.0;
        self.current_jitter = 0.3 + 0.15 * (elapsed * 0.9).sin();
        self.current_loss = 0.005 + 0.003 * (elapsed * 0.25).sin();

        self.progress = prog;
        self.smooth_download = self.ema_dl.update(self.current_download);
        self.smooth_upload = self.ema_ul.update(self.current_upload);

        const MAX_N: usize = 40;
        if self.phase == TestPhase::Download && self.current_download > 0.0 {
            self.download_speeds.push(self.smooth_download as u64);
            while self.download_speeds.len() > MAX_N {
                self.download_speeds.remove(0);
            }
        } else if self.phase == TestPhase::Upload && self.current_upload > 0.0 {
            self.upload_speeds.push(self.smooth_upload as u64);
            while self.upload_speeds.len() > MAX_N {
                self.upload_speeds.remove(0);
            }
        }
    }

    fn live_speed(&self) -> f64 {
        match self.phase {
            TestPhase::Download => self.smooth_download,
            TestPhase::Upload => self.smooth_upload,
            TestPhase::Complete => self.smooth_download.max(self.smooth_upload),
        }
    }

    fn live_label(&self) -> &'static str {
        match self.phase {
            TestPhase::Download => "download",
            TestPhase::Upload => "upload",
            TestPhase::Complete => "complete",
        }
    }

    fn phase_arrow(&self) -> &'static str {
        match self.phase {
            TestPhase::Download => "↓",
            TestPhase::Upload => "↑",
            TestPhase::Complete => "✓",
        }
    }
}

fn ramp(t: f64) -> f64 {
    if t < 0.15 {
        t / 0.15
    } else if t < 0.75 {
        1.0
    } else {
        1.0 - (t - 0.75) / 0.25
    }
    .max(0.0)
    .min(1.0)
}

// ─── UI Layout ──────────────────────────────────────────────
//
// Dynamic canvas size (auto-adapts to terminal):
//
// ┌──────────────────┬──────────────────────┐
// │ Progress          │ Download             │
// │ [████████] 75%   │ 128.45 Mbps          │
// │                   │ ▁▂▃▅▆▇█▇▆▅▃▂       │
// ├──────────────────┼──────────────────────┤
// │                   │ Upload               │
// │                   │ 45.23 Mbps           │
// │                   │ ▁▂▃▅▆▇█▇▆▅          │
// ├──────────────────┴──────────────────────┤
// │ Network Stats                           │
// │ PING  │ JITTER │ LOSS                  │
// │ 20 ms │ 0.1 ms │ 30%                   │
// ├─────────────────────────────────────────┤
// │ Test Info                               │
// │ Mode: TCP       Bidir: dl               │
// │ dl-concurrency: 5    ul-concurrency: 5  │
// └─────────────────────────────────────────┘

fn ui(f: &mut Frame, app: &App) {
    // Dark mask background
    let mask_block = Block::default()
        .style(Style::default().bg(Color::Rgb(20, 20, 28)));
    f.render_widget(mask_block, f.area());

    // Centered canvas with border
    let (cw, ch) = calc_canvas_size(f.area());
    let canvas = centered_rect(cw, ch, f.area());
    let canvas_border = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));
    let inner = canvas_border.inner(canvas);
    f.render_widget(canvas_border, canvas);

    render_canvas(f, inner, app);
}

fn calc_canvas_size(area: Rect) -> (u16, u16) {
    let w = ((area.width as f32 * CANVAS_SCALE).round() as u16)
        .clamp(MIN_CANVAS_WIDTH, MAX_CANVAS_WIDTH);
    let h = ((area.height as f32 * CANVAS_SCALE).round() as u16)
        .clamp(MIN_CANVAS_HEIGHT, MAX_CANVAS_HEIGHT);
    (w, h)
}

fn centered_rect(width: u16, height: u16, parent: Rect) -> Rect {
    let x = parent.x + (parent.width.saturating_sub(width)) / 2;
    let y = parent.y + (parent.height.saturating_sub(height)) / 2;
    Rect::new(x, y, width.min(parent.width), height.min(parent.height))
}

fn render_canvas(f: &mut Frame, area: Rect, app: &App) {
    // Upper (55%) vs Lower (45%)
    let top_bottom = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(area);

    // Lower: Stats == Test Info (50/50)
    let bottom = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(top_bottom[1]);

    // Upper: Progress (38%) | Download/Upload (62%)
    let upper = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
        .split(top_bottom[0]);

    render_progress_panel(f, upper[0], app);

    // Right side: Download top, Upload bottom
    let right_panels = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(upper[1]);

    render_speed_panel(f, right_panels[0], app, true);
    render_speed_panel(f, right_panels[1], app, false);

    render_stats_panel(f, bottom[0], app);
    render_test_info_panel(f, bottom[1]);
}

// ─── Panel renderers ────────────────────────────────────────

/// Progress bar + live speed + phase indicator
fn render_progress_panel(f: &mut Frame, area: Rect, app: &App) {
    let block = Block::default()
        .title(" Progress ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::White));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if inner.height < 4 || inner.width < 20 {
        return;
    }

    // Vertically centered content
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(6), Constraint::Min(0)])
        .split(inner);

    let content = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(2),
            Constraint::Length(1),
        ])
        .split(sections[1]);

    // Gauge
    let gauge_area = centered_rect(content[0].width.saturating_sub(8), 1, content[0]);
    let pct = (app.progress * 100.0) as u16;
    let label = format!(" {}% ", pct);
    let gauge_color = if app.progress < 0.5 {
        Color::Cyan
    } else if app.progress < 0.8 {
        Color::Yellow
    } else {
        Color::Green
    };
    let gauge = Gauge::default()
        .percent(pct)
        .label(label)
        .style(Style::default().fg(gauge_color).add_modifier(Modifier::BOLD));
    f.render_widget(gauge, gauge_area);

    // Speed
    let speed = app.live_speed();
    let speed_text = format!(" {:.2} Mbps", speed);
    let speed_color = vc(speed, app.max_speed * 0.6);
    f.render_widget(
        Paragraph::new(speed_text)
            .style(Style::default().fg(speed_color).add_modifier(Modifier::BOLD))
            .alignment(ratatui::layout::Alignment::Center),
        content[1],
    );

    // Phase
    let phase_text = format!(" {} {}", app.phase_arrow(), app.live_label());
    f.render_widget(
        Paragraph::new(phase_text)
            .style(Style::default().fg(Color::DarkGray))
            .alignment(ratatui::layout::Alignment::Center),
        content[2],
    );
}

/// Speed panel (Download or Upload) with sparkline
fn render_speed_panel(f: &mut Frame, area: Rect, app: &App, is_download: bool) {
    let (speed, speeds, title, color) = if is_download {
        (app.smooth_download, &app.download_speeds, " Download ", Color::Cyan)
    } else {
        (app.smooth_upload, &app.upload_speeds, " Upload ", Color::Magenta)
    };

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::White));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if inner.height < 3 {
        return;
    }

    // Vertically centered content block
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(4), Constraint::Min(0)])
        .split(inner);

    let content = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(3)])
        .split(outer[1]);

    // Speed value
    let val_text = format!(" {:.2} Mbps", speed);
    let val_color = vc(speed, if is_download { 1000.0 } else { 500.0 });
    f.render_widget(
        Paragraph::new(val_text)
            .style(Style::default().fg(val_color).add_modifier(Modifier::BOLD)),
        content[0],
    );

    // Sparkline with 2% horizontal margins
    let spark_area = content[1];
    if spark_area.height >= 2 && spark_area.width >= 10 {
        let margin = (spark_area.width as f32 * 0.02).round() as u16;
        let spark_width = spark_area.width.saturating_sub(margin * 2);
        let spark_x = spark_area.x + margin;
        let spark_rect = Rect::new(spark_x, spark_area.y, spark_width, spark_area.height);

        if !speeds.is_empty() {
            let sparkline = Sparkline::default()
                .data(speeds)
                .style(Style::default().fg(color));
            f.render_widget(sparkline, spark_rect);
        } else {
            f.render_widget(
                Paragraph::new(" waiting... ")
                    .style(Style::default().fg(Color::DarkGray)),
                spark_rect,
            );
        }
    }
}

/// Network Stats: PING / JITTER / LOSS
fn render_stats_panel(f: &mut Frame, area: Rect, app: &App) {
    let block = Block::default()
        .title(" Network Stats ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::White));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if inner.height < 1 || inner.width < 30 {
        return;
    }

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1), Constraint::Min(0)])
        .split(inner);

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(33),
            Constraint::Percentage(34),
        ])
        .split(sections[1]);

    let ping_color = scv(app.current_ping, 20.0, 70.0);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("PING", Style::default().fg(Color::Cyan)),
            Span::raw(" "),
            Span::styled(
                format!("{:.1}", app.current_ping),
                Style::default().fg(ping_color).add_modifier(Modifier::BOLD),
            ),
            Span::raw("ms"),
        ]))
        .alignment(ratatui::layout::Alignment::Center),
        columns[0],
    );

    let jitter_color = scv(app.current_jitter, 0.5, 2.0);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("JITTER", Style::default().fg(Color::Cyan)),
            Span::raw(" "),
            Span::styled(
                format!("{:.2}", app.current_jitter),
                Style::default().fg(jitter_color).add_modifier(Modifier::BOLD),
            ),
            Span::raw("ms"),
        ]))
        .alignment(ratatui::layout::Alignment::Center),
        columns[1],
    );

    let loss_pct = app.current_loss * 100.0;
    let loss_color = scv(loss_pct, 1.0, 5.0);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("LOSS", Style::default().fg(Color::Cyan)),
            Span::raw("  "),
            Span::styled(
                format!("{:.1}%", loss_pct),
                Style::default().fg(loss_color).add_modifier(Modifier::BOLD),
            ),
        ]))
        .alignment(ratatui::layout::Alignment::Center),
        columns[2],
    );
}

/// Test Info: Mode, Bidir, concurrency, timeout
fn render_test_info_panel(f: &mut Frame, area: Rect) {
    let block = Block::default()
        .title(" Test Info ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::White));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if inner.height < 2 || inner.width < 40 {
        return;
    }

    // Vertically centered content
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(2), Constraint::Min(0)])
        .split(inner);

    let lines = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(outer[1]);

    // Line 1: Mode + Bidir
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("Mode", Style::default().fg(Color::Cyan)),
            Span::raw(": TCP       "),
            Span::styled("Bidir", Style::default().fg(Color::Cyan)),
            Span::raw(": dl"),
        ]))
        .alignment(ratatui::layout::Alignment::Center),
        lines[0],
    );

    // Line 2: concurrency + timeout
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("dl-concurrency", Style::default().fg(Color::Cyan)),
            Span::raw(": 5    "),
            Span::styled("ul-concurrency", Style::default().fg(Color::Cyan)),
            Span::raw(": 5  "),
            Span::styled("dl-timeout", Style::default().fg(Color::Cyan)),
            Span::raw(": 10   "),
            Span::styled("ul-timeout", Style::default().fg(Color::Cyan)),
            Span::raw(": 10"),
        ]))
        .alignment(ratatui::layout::Alignment::Center),
        lines[1],
    );
}

// ─── Color helpers ───────────────────────────────────────────

fn vc(v: f64, hi: f64) -> Color {
    if v > hi {
        Color::Red
    } else if v > hi * 0.6 {
        Color::Yellow
    } else {
        Color::Green
    }
}

fn scv(v: f64, g: f64, b: f64) -> Color {
    if v <= g {
        Color::Green
    } else if v <= b {
        Color::Yellow
    } else {
        Color::Red
    }
}

// ─── Main loop ───────────────────────────────────────────────

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new();
    let tick_rate = Duration::from_millis(100);
    let mut last_tick = Instant::now();

    loop {
        terminal.draw(|f| ui(f, &app))?;

        let timeout = tick_rate.checked_sub(last_tick.elapsed()).unwrap_or(Duration::ZERO);
        if crossterm::event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                if matches!(key.code, KeyCode::Char('q') | KeyCode::Esc) {
                    break;
                }
            }
        }

        if last_tick.elapsed() >= tick_rate {
            app.update();
            last_tick = Instant::now();
        }

        // Auto-exit 3s after completion
        if app.phase == TestPhase::Complete && app.progress >= 1.0 {
            for _ in 0..30 {
                terminal.draw(|f| ui(f, &app))?;
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            break;
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    // Print results summary
    println!("\n  Speedtest Results");
    println!("  ─────────────────");
    println!("  Download: {:>10.2} Mbps", app.smooth_download);
    println!("  Upload:   {:>10.2} Mbps", app.smooth_upload);
    println!("  Ping:     {:>10.2} ms", app.current_ping);
    println!("  Jitter:   {:>10.2} ms", app.current_jitter);
    println!("  Loss:     {:>10.3} %", app.current_loss * 100.0);

    Ok(())
}
