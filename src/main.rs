#![windows_subsystem = "windows"]
mod display;
use display::{label, Config, Method, Screen};
use eframe::egui::{self, Color32, RichText};
use std::time::{Duration, Instant};

const BLUE: Color32 = Color32::from_rgb(49, 88, 184);
const INK: Color32 = Color32::from_rgb(28, 43, 65);
const MUTED: Color32 = Color32::from_rgb(77, 96, 117);
struct Preview {
    original: Config,
    method: Method,
    deadline: Instant,
}
struct App {
    rows: Vec<Screen>,
    pending: Option<Preview>,
    message: String,
}
impl App {
    fn reload(&mut self) {
        match Config::read().and_then(|c| c.screens()) {
            Ok(s) => self.rows = s,
            Err(e) => {
                self.rows.clear();
                self.message = e
            }
        }
    }
    fn rollback(&mut self) {
        if let Some(preview) = &mut self.pending {
            match preview.original.restore(&self.rows) {
                Ok(()) => {
                    self.pending = None;
                    self.message = "已撤销试用，恢复到试用前的配置".into();
                    self.reload();
                }
                Err(e) => {
                    self.message = format!("撤销失败 · {e}");
                    preview.deadline = Instant::now() + Duration::from_secs(15);
                }
            }
        }
    }
    fn keep(&mut self) {
        let Some(preview) = &self.pending else { return };
        match preview.method.save(&self.rows) {
            Ok(()) => {
                self.pending = None;
                self.message = "已保存显示配置".into();
                self.reload();
            }
            Err(e) => {
                self.rollback();
                self.message = format!("{e} · {}", self.message);
            }
        }
    }
    fn start(&mut self) -> Result<(), String> {
        let original = Config::read()?;
        let method = original.trial(&self.rows)?;
        let preview = self.pending.insert(Preview {
            original,
            method,
            deadline: Instant::now() + Duration::from_secs(15),
        });
        if let Err(e) = preview.method.verify_trial(&self.rows) {
            self.rollback();
            return Err(format!("{e} · {}", self.message));
        }
        preview.deadline = Instant::now() + Duration::from_secs(15);
        self.message.clear();
        Ok(())
    }
}
impl Drop for App {
    fn drop(&mut self) {
        if let Some(preview) = &self.pending {
            let _ = preview.original.restore(&self.rows);
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::TopBottomPanel::bottom("actions")
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(18))
            .show(ctx, |ui| {
                if !self.message.is_empty() {
                    ui.colored_label(MUTED, &self.message);
                }
                ui.horizontal_wrapped(|ui| {
                    if let Some(preview) = &self.pending {
                        let left = preview
                            .deadline
                            .saturating_duration_since(Instant::now())
                            .as_secs_f32()
                            .ceil() as u32;
                        ui.strong(format!("{left} 秒后撤销试用"));
                        if left == 0 || ui.button("撤销试用").clicked() {
                            self.rollback()
                        } else if ui.button("保留设置").clicked() {
                            self.keep();
                        }
                        ctx.request_repaint_after(Duration::from_millis(150))
                    } else {
                        let n = self.rows.iter().filter(|r| r.changing()).count();
                        let native = n > 0
                            && self
                                .rows
                                .iter()
                                .filter(|r| r.changing())
                                .all(|r| r.preferred == Some(r.target));
                        let action = if native {
                            "试用首选分辨率"
                        } else {
                            "试用所选分辨率"
                        };
                        ui.label(format!("{n} 台待调整"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    n > 0,
                                    egui::Button::new(RichText::new(action).color(Color32::WHITE))
                                        .fill(BLUE)
                                        .min_size(egui::vec2(155., 38.)),
                                )
                                .clicked()
                            {
                                ctx.request_repaint();
                                if let Err(e) = self.start() {
                                    self.message = e
                                }
                            }
                        });
                    }
                });
            });
        let busy = self.pending.is_some();
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(240, 244, 249))
                    .inner_margin(24),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("已连接显示组  ·  {}", self.rows.len()))
                            .size(23.)
                            .strong()
                            .color(INK),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(!busy, egui::Button::new("刷新")).clicked() {
                            self.message.clear();
                            self.reload()
                        }
                    });
                });
                ui.add_space(14.);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, r) in self.rows.iter_mut().enumerate() {
                        let displayed = if busy && r.changing() {
                            r.target
                        } else {
                            r.current
                        };
                        ui.push_id(i, |ui| {
                            egui::Frame::new()
                                .fill(Color32::WHITE)
                                .corner_radius(12)
                                .stroke(egui::Stroke::new(
                                    1.0_f32,
                                    if r.selected {
                                        BLUE
                                    } else {
                                        Color32::from_gray(220)
                                    },
                                ))
                                .inner_margin(16)
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (rect, _) = ui.allocate_exact_size(
                                            egui::vec2(76., 56.),
                                            egui::Sense::hover(),
                                        );
                                        let p = ui.painter();
                                        let ratio = (displayed.0 as f32
                                            / displayed.1.max(1) as f32)
                                            .clamp(0.5, 3.);
                                        let w = (42. * ratio).min(68.);
                                        let screen = egui::Rect::from_center_size(
                                            rect.center() - egui::vec2(0., 4.),
                                            egui::vec2(w, w / ratio),
                                        );
                                        p.rect_filled(screen, 4., INK);
                                        p.rect_filled(
                                            screen.shrink(3.),
                                            3.,
                                            Color32::from_rgb(203, 222, 248),
                                        );
                                        p.text(
                                            screen.center(),
                                            egui::Align2::CENTER_CENTER,
                                            (i + 1).to_string(),
                                            egui::FontId::proportional(14.),
                                            INK,
                                        );
                                        let base = screen.center_bottom();
                                        p.line_segment(
                                            [base, base + egui::vec2(0., 5.)],
                                            (2., INK),
                                        );
                                        p.line_segment(
                                            [base + egui::vec2(-8., 6.), base + egui::vec2(8., 6.)],
                                            (2., INK),
                                        );
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(&r.title)
                                                    .size(19.)
                                                    .strong()
                                                    .color(INK),
                                            );
                                            ui.colored_label(
                                                MUTED,
                                                format!(
                                                    "{}  {}     首选  {}",
                                                    if busy && r.changing() {
                                                        "试用"
                                                    } else {
                                                        "当前"
                                                    },
                                                    label(displayed),
                                                    r.preferred.map(label).unwrap_or("未知".into())
                                                ),
                                            );
                                            if let Some(signal) =
                                                r.signal.filter(|&s| !busy && s != r.current)
                                            {
                                                ui.colored_label(
                                                    MUTED,
                                                    format!("输出信号  {}", label(signal)),
                                                );
                                            }
                                        });
                                    });
                                    ui.add_space(8.);
                                    ui.add_enabled_ui(!busy, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.checkbox(&mut r.selected, "选择此屏");
                                            ui.separator();
                                            ui.label("目标分辨率");
                                            egui::ComboBox::from_id_salt("mode")
                                                .selected_text(label(r.target))
                                                .show_ui(ui, |ui| {
                                                    for &m in &r.modes {
                                                        if ui
                                                            .selectable_value(
                                                                &mut r.target,
                                                                m,
                                                                label(m),
                                                            )
                                                            .changed()
                                                        {
                                                            r.selected = true
                                                        }
                                                    }
                                                });
                                        });
                                    });
                                });
                        });
                        ui.add_space(10.);
                    }
                });
            });
    }
}
fn main() -> eframe::Result<()> {
    if std::env::args().any(|s| s == "--check") {
        match Config::read().and_then(|c| c.screens()) {
            Ok(rows) => {
                for r in rows {
                    println!(
                        "{} desktop={:?} preferred={:?} modes={} signal={:?} target={:?} selected={}",
                        r.title,
                        r.current,
                        r.preferred,
                        r.modes.len(), r.signal, r.target, r.selected
                    )
                }
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        return Ok(());
    }
    let opt = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([650., 385.])
            .with_min_inner_size([450., 290.]),
        ..Default::default()
    };
    eframe::run_native(
        "显示器分辨率恢复",
        opt,
        Box::new(|cc| {
            let mut fonts = egui::FontDefinitions::default();
            let dir = std::path::PathBuf::from(
                std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()),
            )
            .join("Fonts");
            for name in ["msyh.ttc", "msyh.ttf", "simsun.ttc", "Deng.ttf"] {
                if let Ok(data) = std::fs::read(dir.join(name)) {
                    fonts
                        .font_data
                        .insert("Chinese".into(), egui::FontData::from_owned(data).into());
                    for family in fonts.families.values_mut() {
                        family.push("Chinese".into())
                    }
                    break;
                }
            }
            cc.egui_ctx.set_fonts(fonts);
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            cc.egui_ctx.style_mut(|s| {
                s.spacing.interact_size.y = 32.;
                s.spacing.item_spacing = egui::vec2(10., 7.);
                s.visuals.selection.bg_fill = BLUE;
            });
            let mut app = App {
                rows: vec![],
                pending: None,
                message: String::new(),
            };
            app.reload();
            Ok(Box::new(app))
        }),
    )
}
