#![windows_subsystem = "windows"]

mod compress;
mod content;

use eframe::egui;
use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Layout, Margin, Pos2, Rect,
    RichText, Sense, Stroke, Ui, vec2,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

// Paleta "Precision Bento".
const CONCRETE: Color32 = Color32::from_rgb(0xEA, 0xED, 0xF2);
const MODULE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const MODULE_ALT: Color32 = Color32::from_rgb(0xF7, 0xF8, 0xFA);
const INK: Color32 = Color32::from_rgb(0x11, 0x13, 0x18);
const INK_MUTED: Color32 = Color32::from_rgb(0x5C, 0x63, 0x70);
const INK_SUBTLE: Color32 = Color32::from_rgb(0x8D, 0x95, 0xA5);
const GRIDLINE: Color32 = Color32::from_rgb(0xD4, 0xD9, 0xE2);
const SIGNAL: Color32 = Color32::from_rgb(0xC2, 0x41, 0x0C);
const SIGNAL_SOFT: Color32 = Color32::from_rgb(0xFF, 0xF2, 0xEB);
const OK: Color32 = Color32::from_rgb(0x15, 0x80, 0x3D);
const OK_SOFT: Color32 = Color32::from_rgb(0xDC, 0xFC, 0xE7);
const ERR: Color32 = Color32::from_rgb(0xDC, 0x26, 0x26);
const ERR_SOFT: Color32 = Color32::from_rgb(0xFE, 0xE2, 0xE2);

enum Status {
    Queued,
    Working,
    Done {
        before: u64,
        after: u64,
        secs: f32,
        out: PathBuf,
    },
    Failed(String),
}

struct Item {
    id: u64,
    path: PathBuf,
    status: Status,
}

#[derive(Default)]
struct App {
    items: Arc<Mutex<Vec<Item>>>,
    next_id: u64,
}

fn mb(b: u64) -> String {
    format!("{:.2} MB", b as f64 / (1024.0 * 1024.0)).replace('.', ",")
}

fn fam(name: &str) -> FontFamily {
    FontFamily::Name(name.into())
}
fn display(size: f32) -> FontId {
    FontId::new(size, fam("display"))
}
fn semibold(size: f32) -> FontId {
    FontId::new(size, fam("semibold"))
}
fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}
fn mono_bold(size: f32) -> FontId {
    FontId::new(size, fam("mono-bold"))
}

/// Rótulo pequeno em caixa alta, estilo "ENTRADA" / "ARQUIVOS".
fn caption(ui: &mut Ui, text: &str, color: Color32) {
    ui.label(
        RichText::new(text.to_uppercase())
            .font(mono(11.5))
            .color(color),
    );
}

/// Abre o Explorer com o arquivo selecionado.
fn reveal(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn();
    }
    #[cfg(not(windows))]
    let _ = path;
}

#[derive(Clone, Copy)]
enum Icon {
    Upload,
    Check,
    Cross,
    Info,
    Compress,
}

/// Desenha ícones com linhas: não depende de glifos que a fonte pode não ter.
fn icon(p: &egui::Painter, c: Pos2, s: f32, icon: Icon, color: Color32) {
    let st = Stroke::new(s * 0.11, color);
    let pt = |x: f32, y: f32| c + vec2(x * s, y * s);
    match icon {
        Icon::Upload => {
            p.line_segment([pt(0.0, 0.2), pt(0.0, -0.4)], st);
            p.line(vec![pt(-0.28, -0.14), pt(0.0, -0.4), pt(0.28, -0.14)], st);
            p.line(
                vec![pt(-0.4, 0.2), pt(-0.4, 0.4), pt(0.4, 0.4), pt(0.4, 0.2)],
                st,
            );
        }
        Icon::Check => {
            p.line(vec![pt(-0.38, 0.0), pt(-0.12, 0.27), pt(0.4, -0.27)], st);
        }
        Icon::Cross => {
            p.line_segment([pt(-0.28, -0.28), pt(0.28, 0.28)], st);
            p.line_segment([pt(-0.28, 0.28), pt(0.28, -0.28)], st);
        }
        Icon::Info => {
            p.circle_stroke(c, s * 0.42, st);
            p.line_segment([pt(0.0, -0.04), pt(0.0, 0.22)], st);
            p.circle_filled(pt(0.0, -0.2), s * 0.06, color);
        }
        Icon::Compress => {
            p.line_segment([pt(-0.42, -0.06), pt(0.42, -0.06)], st);
            p.line_segment([pt(-0.42, 0.06), pt(0.42, 0.06)], st);
            p.line_segment([pt(0.0, -0.45), pt(0.0, -0.2)], st);
            p.line(vec![pt(-0.15, -0.34), pt(0.0, -0.2), pt(0.15, -0.34)], st);
            p.line_segment([pt(0.0, 0.45), pt(0.0, 0.2)], st);
            p.line(vec![pt(-0.15, 0.34), pt(0.0, 0.2), pt(0.15, 0.34)], st);
        }
    }
}

/// Quadrado arredondado com ícone (os "chips" de ícone do layout).
fn icon_box(
    ui: &mut Ui,
    size: f32,
    fill: Color32,
    border: Option<Color32>,
    kind: Icon,
    color: Color32,
) {
    let (r, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let radius = CornerRadius::same((size * 0.25) as u8);
    let stroke = border.map_or(Stroke::NONE, |c| Stroke::new(1.0, c));
    ui.painter()
        .rect(r, radius, fill, stroke, egui::StrokeKind::Inside);
    icon(ui.painter(), r.center(), size * 0.5, kind, color);
}

/// Borda tracejada com cantos arredondados.
fn dashed_rounded(p: &egui::Painter, r: Rect, rad: f32, stroke: Stroke) {
    let corners = [
        (r.right_top() + vec2(-rad, rad), -90.0f32),
        (r.right_bottom() + vec2(-rad, -rad), 0.0),
        (r.left_bottom() + vec2(rad, -rad), 90.0),
        (r.left_top() + vec2(rad, rad), 180.0),
    ];
    let mut pts = Vec::new();
    for (c, start) in corners {
        for i in 0..=8 {
            let a = (start + 90.0 * i as f32 / 8.0).to_radians();
            pts.push(c + rad * vec2(a.cos(), a.sin()));
        }
    }
    pts.push(pts[0]);
    p.extend(egui::Shape::dashed_line(&pts, stroke, 6.0, 4.0));
}

/// Etiqueta com fundo suave (".PDF", "−20%", contador).
fn chip(ui: &mut Ui, text: &str, font: FontId, fg: Color32, bg: Color32, border: Option<Color32>) {
    Frame::new()
        .fill(bg)
        .stroke(border.map_or(Stroke::NONE, |c| Stroke::new(1.0, c)))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| ui.label(RichText::new(text).font(font).color(fg)));
}

/// Módulo do bento: cartão branco com borda fina.
fn module<R>(ui: &mut Ui, min_h: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(MODULE)
        .stroke(Stroke::new(1.0, GRIDLINE))
        .corner_radius(16)
        .inner_margin(24)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height((min_h - 50.0).max(0.0));
            // Conteúdo sempre de cima para baixo, mesmo dentro de linha horizontal.
            ui.with_layout(Layout::top_down(Align::Min), add).inner
        })
        .inner
}

fn setup_style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let prop = fonts.families[&FontFamily::Proportional].clone();
    let monos = fonts.families[&FontFamily::Monospace].clone();
    // Fontes do Windows, se existirem; senão ficam as padrão do egui.
    let dir = Path::new(r"C:\Windows\Fonts");
    let mut load = |key: &str, file: &str, base: &[String]| -> Vec<String> {
        let mut list = base.to_vec();
        if let Ok(d) = std::fs::read(dir.join(file)) {
            fonts
                .font_data
                .insert(key.into(), Arc::new(egui::FontData::from_owned(d)));
            list.insert(0, key.into());
        }
        list
    };
    let body = load("segoe", "segoeui.ttf", &prop);
    let semi = load("segoe-sb", "seguisb.ttf", &prop);
    let disp = load("segoe-b", "segoeuib.ttf", &prop);
    let mono_r = load("consolas", "consola.ttf", &monos);
    let mono_b = load("consolas-b", "consolab.ttf", &monos);
    fonts.families.insert(FontFamily::Proportional, body);
    fonts.families.insert(FontFamily::Monospace, mono_r);
    fonts.families.insert(fam("semibold"), semi);
    fonts.families.insert(fam("display"), disp);
    fonts.families.insert(fam("mono-bold"), mono_b);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Light);
    ctx.style_mut_of(egui::Theme::Light, |s| {
        use egui::TextStyle::*;
        s.text_styles = [
            (Heading, display(24.0)),
            (Body, FontId::proportional(14.0)),
            (Button, FontId::new(13.0, fam("semibold"))),
            (Small, FontId::proportional(12.0)),
            (Monospace, mono(12.5)),
        ]
        .into();
        s.spacing.item_spacing = vec2(10.0, 10.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        let v = &mut s.visuals;
        v.panel_fill = CONCRETE;
        v.override_text_color = Some(INK);
        v.selection.bg_fill = SIGNAL_SOFT;
        v.selection.stroke = Stroke::new(1.0, SIGNAL);
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            w.corner_radius = CornerRadius::same(8);
            w.fg_stroke = Stroke::new(1.0, INK);
            w.expansion = 0.0;
        }
        v.widgets.inactive.weak_bg_fill = MODULE;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, GRIDLINE);
        v.widgets.hovered.weak_bg_fill = MODULE;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, INK_SUBTLE);
        v.widgets.active.weak_bg_fill = CONCRETE;
        v.widgets.active.bg_stroke = Stroke::new(1.0, INK_SUBTLE);
    });
}

impl App {
    fn start(&mut self, paths: Vec<PathBuf>, ctx: egui::Context) {
        let jobs: Vec<(u64, PathBuf)> = paths
            .into_iter()
            .map(|p| {
                self.next_id += 1;
                (self.next_id, p)
            })
            .collect();
        self.items
            .lock()
            .unwrap()
            .extend(jobs.iter().map(|(id, p)| Item {
                id: *id,
                path: p.clone(),
                status: Status::Queued,
            }));
        let items = self.items.clone();
        let set = move |id: u64, status: Status| {
            // Item pode ter sido removido por "Limpar" no meio do caminho.
            if let Some(it) = items.lock().unwrap().iter_mut().find(|it| it.id == id) {
                it.status = status;
            }
            ctx.request_repaint();
        };
        std::thread::spawn(move || {
            for (id, path) in jobs {
                set(id, Status::Working);
                let t = Instant::now();
                let status = std::fs::read(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|data| {
                        let out_data = compress::compress(&data)?;
                        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                        let out = path.with_file_name(format!("{stem}_comprimido.pdf"));
                        std::fs::write(&out, &out_data).map_err(|e| e.to_string())?;
                        Ok(Status::Done {
                            before: data.len() as u64,
                            after: out_data.len() as u64,
                            secs: t.elapsed().as_secs_f32(),
                            out,
                        })
                    });
                set(id, status.unwrap_or_else(Status::Failed));
            }
        });
    }

    fn header(&self, ui: &mut Ui) {
        let saved: u64 = self
            .items
            .lock()
            .unwrap()
            .iter()
            .map(|it| match it.status {
                Status::Done { before, after, .. } => before.saturating_sub(after),
                _ => 0,
            })
            .sum();
        module(ui, 0.0, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                icon_box(ui, 44.0, INK, None, Icon::Compress, MODULE);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.heading("Compressor de PDF");
                    ui.label(
                        RichText::new("Reduz seus PDFs para menos de 10 MB, sem perda visível.")
                            .color(INK_MUTED),
                    );
                });
                // Estatísticas à direita; somem se a janela for estreita.
                const STATS_W: f32 = 2.0 * STAT_W + 16.0;
                if ui.available_width() >= STATS_W {
                    ui.add_space(ui.available_width() - STATS_W);
                    let (value, color) = if saved > 0 {
                        (format!("−{}", mb(saved)), OK)
                    } else {
                        (mb(0), INK_MUTED)
                    };
                    stat(ui, "Limite alvo", "< 10,00 MB", INK);
                    stat(ui, "Economia", &value, color);
                }
            });
        });
    }

    fn input_module(&mut self, ui: &mut Ui, h: f32, dragging: bool) {
        let clicked = module(ui, h, |ui| {
            ui.horizontal(|ui| {
                caption(ui, "Entrada", INK_MUTED);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    chip(ui, ".PDF", mono(12.0), SIGNAL, SIGNAL_SOFT, None);
                });
            });
            ui.add_space(8.0);
            let zone_h = (ui.available_height() - 64.0).max(240.0);
            let clicked = drop_zone(ui, zone_h, dragging);
            ui.add_space(8.0);
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(line, 0, GRIDLINE);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                icon(ui.painter(), r.center(), 15.0, Icon::Info, INK_SUBTLE);
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Salvo ao lado do original como")
                        .size(12.5)
                        .color(INK_MUTED),
                );
                ui.label(
                    RichText::new("nome_comprimido.pdf")
                        .font(mono(12.5))
                        .color(INK),
                );
            });
            clicked
        });
        if clicked
            && let Some(paths) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .pick_files()
        {
            self.start(paths, ui.ctx().clone());
        }
    }

    fn queue_module(&self, ui: &mut Ui, h: f32) {
        module(ui, h, |ui| {
            let count = self.items.lock().unwrap().len();
            ui.horizontal(|ui| {
                caption(ui, "Arquivos", INK_MUTED);
                chip(
                    ui,
                    &format!("{count:02}"),
                    mono(12.0),
                    INK,
                    MODULE_ALT,
                    Some(GRIDLINE),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .button("Limpar")
                        .on_hover_text("Remove os concluídos da lista")
                        .clicked()
                    {
                        self.items
                            .lock()
                            .unwrap()
                            .retain(|it| matches!(it.status, Status::Queued | Status::Working));
                    }
                });
            });
            ui.add_space(4.0);
            if count == 0 {
                let size = vec2(ui.available_width(), ui.available_height().max(200.0));
                let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                dashed_rounded(ui.painter(), r, 12.0, Stroke::new(1.0, GRIDLINE));
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "Nenhum arquivo na fila",
                    FontId::proportional(14.0),
                    INK_MUTED,
                );
                return;
            }
            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    for it in self.items.lock().unwrap().iter().rev() {
                        file_card(ui, it);
                    }
                });
        });
    }
}

/// Largura total de um bloco de estatística (conteúdo + margens + borda).
const STAT_W: f32 = 140.0;

fn stat(ui: &mut Ui, label: &str, value: &str, color: Color32) {
    Frame::new()
        .fill(MODULE_ALT)
        .stroke(Stroke::new(1.0, GRIDLINE))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(16, 8))
        .show(ui, |ui| {
            ui.set_width(STAT_W - 34.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                caption(ui, label, INK_MUTED);
                ui.label(RichText::new(value).font(mono_bold(14.0)).color(color));
            });
        });
}

/// Área de soltar/clicar. Devolve true se foi clicada.
fn drop_zone(ui: &mut Ui, h: f32, dragging: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let active = dragging || resp.hovered();
    let p = ui.painter();
    let fill = if active {
        MODULE_ALT.lerp_to_gamma(SIGNAL_SOFT, 0.6)
    } else {
        MODULE_ALT
    };
    p.rect_filled(rect, CornerRadius::same(12), fill);
    dashed_rounded(
        p,
        rect,
        12.0,
        Stroke::new(1.0, if active { SIGNAL } else { GRIDLINE }),
    );
    let c = rect.center();
    let ib = Rect::from_center_size(c - vec2(0.0, 34.0), vec2(48.0, 48.0));
    let border = if active {
        SIGNAL.gamma_multiply(0.4)
    } else {
        GRIDLINE
    };
    p.rect(
        ib,
        CornerRadius::same(12),
        MODULE,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    icon(p, ib.center(), 24.0, Icon::Upload, SIGNAL);
    let title = if dragging {
        "Solte para comprimir"
    } else {
        "Arraste seus PDFs aqui"
    };
    p.text(
        c + vec2(0.0, 18.0),
        Align2::CENTER_CENTER,
        title,
        semibold(15.0),
        INK,
    );
    p.text(
        c + vec2(0.0, 40.0),
        Align2::CENTER_CENTER,
        "ou clique para escolher arquivos",
        FontId::proportional(12.5),
        INK_MUTED,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn file_card(ui: &mut Ui, it: &Item) {
    let name = it.path.file_name().unwrap_or_default().to_string_lossy();
    Frame::new()
        .fill(MODULE_ALT)
        .stroke(Stroke::new(1.0, GRIDLINE))
        .corner_radius(12)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let (bg, fg, kind) = match it.status {
                    Status::Failed(_) => (ERR_SOFT, ERR, Icon::Cross),
                    Status::Done { .. } => (OK_SOFT, OK, Icon::Check),
                    _ => (SIGNAL_SOFT, SIGNAL, Icon::Upload),
                };
                icon_box(ui, 36.0, bg, None, kind, fg);

                let right_w = if matches!(it.status, Status::Done { .. }) {
                    170.0
                } else {
                    100.0
                };
                let text_w = (ui.available_width() - right_w).max(80.0);
                ui.allocate_ui(vec2(text_w, 38.0), |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add(
                            egui::Label::new(RichText::new(name.as_ref()).font(semibold(14.0)))
                                .truncate(),
                        );
                        match &it.status {
                            Status::Done {
                                before,
                                after,
                                secs,
                                ..
                            } => {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let m = |t: String| {
                                        RichText::new(t).font(mono(12.0)).color(INK_MUTED)
                                    };
                                    ui.label(m(mb(*before)));
                                    ui.label(m("→".into()));
                                    ui.label(
                                        RichText::new(mb(*after)).font(mono_bold(12.0)).color(INK),
                                    );
                                    ui.label(m("·".into()));
                                    ui.label(m(format!("{secs:.1} s").replace('.', ",")));
                                });
                            }
                            Status::Failed(e) => {
                                ui.add(
                                    egui::Label::new(RichText::new(e).font(mono(12.0)).color(ERR))
                                        .truncate(),
                                );
                            }
                            Status::Queued => {
                                ui.label(
                                    RichText::new("Aguardando")
                                        .font(mono(12.0))
                                        .color(INK_MUTED),
                                );
                            }
                            Status::Working => {
                                ui.label(
                                    RichText::new("Processando…")
                                        .font(mono(12.0))
                                        .color(INK_MUTED),
                                );
                            }
                        }
                    });
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    match &it.status {
                        Status::Done {
                            before, after, out, ..
                        } => {
                            if ui.button("Abrir pasta").clicked() {
                                reveal(out);
                            }
                            let pct = 100.0 - *after as f64 * 100.0 / *before as f64;
                            let (fg, bg) = if *after as usize <= compress::TARGET {
                                (OK, OK_SOFT)
                            } else {
                                (SIGNAL, SIGNAL_SOFT)
                            };
                            chip(ui, &format!("−{pct:.0}%"), mono_bold(12.0), fg, bg, None);
                        }
                        Status::Failed(_) => caption(ui, "Falha", ERR),
                        Status::Working => {
                            caption(ui, "Comprimindo", SIGNAL);
                            ui.add(egui::Spinner::new().size(14.0).color(SIGNAL));
                        }
                        Status::Queued => caption(ui, "Na fila", INK_SUBTLE),
                    }
                });
            });

            if let Status::Done { before, after, .. } = it.status {
                ui.add_space(4.0);
                let frac = (after as f32 / before.max(1) as f32).clamp(0.0, 1.0);
                let color = if after as usize <= compress::TARGET {
                    OK
                } else {
                    SIGNAL
                };
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(
                        vec2(ui.available_width() - 44.0, 6.0),
                        Sense::hover(),
                    );
                    ui.painter().rect_filled(r, CornerRadius::same(3), GRIDLINE);
                    let mut fill = r;
                    fill.set_width(r.width() * frac);
                    ui.painter().rect_filled(fill, CornerRadius::same(3), color);
                    ui.label(
                        RichText::new(format!("{:.0}%", frac * 100.0))
                            .font(mono(11.0))
                            .color(INK_MUTED),
                    );
                });
            }
        });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let (dropped, dragging): (Vec<PathBuf>, bool) = ctx.input(|i| {
            let dropped = i
                .raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")))
                .collect();
            (dropped, !i.raw.hovered_files.is_empty())
        });
        if !dropped.is_empty() {
            self.start(dropped, ctx.clone());
        }

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(CONCRETE)
                    .inner_margin(Margin::symmetric(32, 28)),
            )
            .show(ui, |ui| {
                const MAX_W: f32 = 1152.0;
                const GAP: f32 = 16.0;
                let w = ui.available_width().min(MAX_W);
                let pad = (ui.available_width() - w) / 2.0;
                ui.horizontal_top(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                        self.header(ui);
                        let h = ui.available_height();
                        if w >= 860.0 {
                            // Duas colunas: entrada 5/12, fila 7/12.
                            let lw = (w - GAP) * 5.0 / 12.0;
                            ui.horizontal_top(|ui| {
                                ui.allocate_ui(vec2(lw, h), |ui| {
                                    self.input_module(ui, h, dragging)
                                });
                                ui.allocate_ui(vec2(w - GAP - lw, h), |ui| {
                                    self.queue_module(ui, h)
                                });
                            });
                        } else {
                            self.input_module(ui, 360.0, dragging);
                            let h = ui.available_height();
                            self.queue_module(ui, h);
                        }
                    });
                });
            });
    }
}

fn app_icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .expect("ícone embutido inválido")
        .into_rgba8();
    egui::IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Compressor de PDF")
            .with_icon(app_icon())
            .with_inner_size([1100.0, 680.0])
            .with_min_inner_size([560.0, 560.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "Compressor de PDF",
        options,
        Box::new(|cc| {
            setup_style(&cc.egui_ctx);
            let mut app = App::default();
            // PDFs passados ao .exe (ex.: arrastados sobre o ícone).
            let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
            if !args.is_empty() {
                app.start(args, cc.egui_ctx.clone());
            }
            Ok(Box::new(app))
        }),
    )
}
