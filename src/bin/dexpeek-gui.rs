#![windows_subsystem = "windows"]

use dexpeek::{Results, Tab, code::valid_target, scan};
use dexpeek::{compare_page, diff::Kind};
use eframe::egui::{self, Color32, RichText, Vec2};
use std::{path::PathBuf, sync::mpsc, thread, time::Duration};

const TABS: [Tab; 5] = [
    Tab::Overview,
    Tab::Classes,
    Tab::Strings,
    Tab::Calls,
    Tab::Compare,
];
const MINT: Color32 = Color32::from_rgb(98, 224, 192);
const MUTED: Color32 = Color32::from_rgb(158, 176, 195);

#[derive(Default)]
struct Page {
    query: String,
    data: Option<Results>,
    selected: Option<usize>,
    detail: usize,
    revision: u64,
    requested: bool,
}

#[derive(Default)]
struct Inspector {
    path: Option<PathBuf>,
    tab: Tab,
    entry: String,
    entries: Vec<String>,
    pages: [Page; 5],
    new_file: Option<PathBuf>,
    kind: Kind,
    generation: u64,
    worker: Option<(u64, Tab, mpsc::Receiver<Results>)>,
}

impl Inspector {
    fn open(&mut self, path: PathBuf) {
        self.new_file = None;
        self.path = Some(path);
        self.entries.clear();
        self.entry.clear();
        self.tab = Tab::Overview;
        self.reset();
    }

    fn reset(&mut self) {
        self.generation += 1;
        for (tab, page) in TABS.into_iter().zip(&mut self.pages) {
            *page = Page {
                query: std::mem::take(&mut page.query),
                revision: self.generation,
                requested: !matches!(tab, Tab::Calls | Tab::Compare),
                ..Default::default()
            };
        }
    }

    fn accept(&mut self, id: u64, tab: Tab, data: Results) {
        let page = &mut self.pages[tab as usize];
        if id == page.revision {
            if tab != Tab::Compare && !data.entries.is_empty() {
                self.entries.clone_from(&data.entries);
            }
            page.data = Some(data);
        }
    }

    fn work(&mut self, ctx: &egui::Context) {
        if let Some((id, tab, rx)) = self.worker.take() {
            match rx.try_recv() {
                Ok(data) => self.accept(id, tab, data),
                Err(mpsc::TryRecvError::Empty) => {
                    self.worker = Some((id, tab, rx));
                    ctx.request_repaint_after(Duration::from_millis(80));
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    let mut data = Results::default();
                    data.error = Some("Scan interrupted".into());
                    self.accept(id, tab, data);
                }
            }
        }
        let Some(path) = self.path.clone() else {
            return;
        };
        let tab = self.tab;
        let page = &self.pages[tab as usize];
        if !page.requested || page.data.is_some() {
            return;
        }
        let (id, query, entry) = (page.revision, page.query.clone(), self.entry.clone());
        let (tx, rx) = mpsc::channel();
        self.worker = Some((id, tab, rx));
        let ctx = ctx.clone();
        let pair = self.new_file.clone();
        let kind = self.kind;
        thread::spawn(move || {
            let data = if tab == Tab::Compare
                && let Some(new) = pair
            {
                compare_page(&path, &new, kind, &query)
            } else {
                scan(&path, tab, &entry, &query)
            };
            let _ = tx.send(data);
            ctx.request_repaint();
        });
    }

    fn choose(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Android files", &["apk", "dex"])
            .pick_file()
        {
            self.open(path);
        }
    }

    fn swap(&mut self) {
        std::mem::swap(&mut self.path, &mut self.new_file);
        self.entry.clear();
        self.entries.clear();
        self.reset();
    }

    fn compare_controls(&mut self, ui: &mut egui::Ui) {
        let previous = self.kind;
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(MUTED, "Whole files");
            if ui.button("Choose new…").clicked()
                && let Some(file) = rfd::FileDialog::new()
                    .add_filter("Android files", &["apk", "dex"])
                    .pick_file()
            {
                self.new_file = Some(file);
                changed = true;
            }
            if ui
                .add_enabled(self.new_file.is_some(), egui::Button::new("Swap"))
                .clicked()
            {
                self.swap();
            }
            ui.selectable_value(&mut self.kind, Kind::Classes, "Classes");
            ui.selectable_value(&mut self.kind, Kind::Strings, "Strings");
        });
        for (label, file) in [("Old", &self.path), ("New", &self.new_file)] {
            if let Some(path) = file {
                let text = format!(
                    "{label}: {}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                );
                ui.add(egui::Label::new(&text).truncate())
                    .on_hover_text(path.display().to_string());
            }
        }
        if changed || previous != self.kind {
            self.generation += 1;
            self.pages[Tab::Compare as usize] = Page {
                revision: self.generation,
                ..Default::default()
            };
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        if self.path.is_some() {
            for (tab, key) in TABS.into_iter().zip([
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
            ]) {
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, key)) {
                    self.tab = tab;
                }
            }
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("dexpeek").strong().size(23.).color(MINT));
            ui.separator();
            if ui.button("Open file…").on_hover_text("Ctrl+O").clicked() {
                self.choose();
            }
            if let Some(path) = &self.path {
                ui.label(
                    egui::RichText::new(path.file_name().unwrap_or_default().to_string_lossy())
                        .strong(),
                )
                .on_hover_text(path.display().to_string());
            }
        });
        if self.path.is_none() {
            return;
        }
        ui.add_space(12.);
        ui.horizontal(|ui| {
            for tab in TABS {
                ui.selectable_value(&mut self.tab, tab, format!(" {tab:?} "));
            }
            if self.tab == Tab::Compare {
                return;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let old = self.entry.clone();
                egui::ComboBox::from_id_salt("entry")
                    .width(155.)
                    .selected_text(if old.is_empty() { "All DEX" } else { &old })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.entry, String::new(), "All DEX");
                        for name in &self.entries {
                            ui.selectable_value(&mut self.entry, name.clone(), name);
                        }
                    });
                if old != self.entry {
                    self.reset();
                }
            });
        });
        if self.tab == Tab::Overview {
            return;
        }
        ui.add_space(10.);
        let compare = self.tab == Tab::Compare;
        if compare {
            self.compare_controls(ui);
        }
        let calls = self.tab == Tab::Calls;
        let page = &mut self.pages[self.tab as usize];
        ui.horizontal(|ui| {
            let hint = if calls {
                "Ljava/lang/String;->length()I"
            } else {
                "Case-sensitive substring · Enter to filter"
            };
            let id = ui.make_persistent_id(("filter", self.tab as usize));
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::F)) {
                ui.memory_mut(|m| m.request_focus(id));
            }
            let edit = ui.add(
                egui::TextEdit::singleline(&mut page.query)
                    .id(id)
                    .desired_width(ui.available_width() - 135.)
                    .hint_text(hint)
                    .font(egui::TextStyle::Monospace),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let escape = (edit.has_focus() || edit.lost_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Escape));
            let go = ui
                .add_enabled(
                    !compare || self.new_file.is_some(),
                    egui::Button::new(if compare {
                        "Compare"
                    } else if calls {
                        "Find calls"
                    } else {
                        "Filter"
                    }),
                )
                .clicked()
                || enter;
            let clear = ui.button("Clear").clicked() || escape;
            if clear {
                page.query.clear();
            }
            if edit.changed() || go || clear {
                self.generation += 1;
                page.revision = self.generation;
                page.selected = None;
                page.data = None;
                page.requested = if compare {
                    self.new_file.is_some() && (go || clear)
                } else if calls {
                    go && valid_target(&page.query)
                } else {
                    go || page.query.is_empty()
                };
            }
        });
    }
}

fn clipboard(value: &str) -> String {
    if value.contains('\0') {
        value.escape_debug().to_string()
    } else {
        value.to_owned()
    }
}

fn short_name(name: &str) -> String {
    if name.chars().nth(18).is_some() {
        format!("{}…", name.chars().take(17).collect::<String>())
    } else {
        name.to_owned()
    }
}

fn empty_message(tab: Tab, query: &str) -> &'static str {
    match (tab, query) {
        (Tab::Classes, "") => "No classes in this selection.",
        (Tab::Strings, "") => "No strings in this selection.",
        _ => "No matches.",
    }
}

fn highlight(text: &str, query: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mut cuts = vec![0, text.len()];
    let spans = text.find("->").and_then(|arrow| {
        let start = arrow + 2;
        let args = start + text[start..].find('(')?;
        let ret = args + text[args..].find(')')? + 1;
        cuts.extend([start, args, ret]);
        Some((start, args, ret))
    });
    let mut hits = Vec::new();
    if !query.is_empty() {
        for (i, _) in text.match_indices(query) {
            cuts.extend([i, i + query.len()]);
            hits.push(i..i + query.len());
        }
    }
    cuts.sort_unstable();
    cuts.dedup();
    for pair in cuts.windows(2) {
        let i = pair[0];
        let color = if hits.iter().any(|h| h.contains(&i)) {
            Color32::GOLD
        } else {
            match spans {
                Some((start, _, _)) if i < start => Color32::LIGHT_BLUE,
                Some((_, args, _)) if i < args => MINT,
                Some((_, _, ret)) if i >= ret => Color32::LIGHT_RED,
                _ => Color32::LIGHT_GRAY,
            }
        };
        job.append(
            &text[i..pair[1]],
            0.,
            egui::TextFormat::simple(egui::FontId::monospace(13.), color),
        );
    }
    job
}

fn results(ui: &mut egui::Ui, tab: Tab, page: &mut Page) {
    let Some(data) = &page.data else {
        if page.requested {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Reading file…");
            });
        } else if tab == Tab::Compare {
            ui.label(
                "Choose a second file, then click Compare. The filter applies to changes only.",
            );
        } else if tab == Tab::Calls && !valid_target(&page.query) {
            ui.label("Enter a full method signature, including its return type.");
        } else {
            ui.label("Press Enter to run this query.");
        }
        return;
    };
    if let Some(error) = &data.error {
        ui.colored_label(Color32::LIGHT_RED, error);
    }
    if tab == Tab::Overview && !data.rows.is_empty() {
        ui.colored_label(
            MUTED,
            if data.error.is_some() {
                "Partial totals"
            } else {
                "Totals across selected DEX files"
            },
        );
        ui.add_space(6.);
        ui.columns(4, |cols| {
            for ((ui, title), n) in cols
                .iter_mut()
                .zip(["DEX bytes", "Strings", "Classes", "Method IDs"])
                .zip(data.totals)
            {
                egui::Frame::new()
                    .fill(Color32::from_rgb(26, 38, 53))
                    .inner_margin(12)
                    .corner_radius(6.)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.colored_label(MUTED, title);
                        ui.label(RichText::new(n.to_string()).size(21.).strong().color(MINT));
                    });
            }
        });
        ui.add_space(14.);
    }
    if data.truncated {
        ui.colored_label(
            Color32::YELLOW,
            "32 MiB result limit reached. Narrow the filter or use the CLI for full output.",
        );
    }
    if tab == Tab::Compare && data.error.is_none() {
        ui.horizontal(|ui| {
            ui.colored_label(MINT, format!("+ {} added", data.totals[1]));
            ui.colored_label(Color32::LIGHT_RED, format!("− {} removed", data.totals[0]));
            ui.colored_label(MUTED, "before filtering");
        });
        if data.totals[..2] == [0, 0] {
            ui.label("No differences in this category.");
            return;
        }
    }
    if data.rows.is_empty() {
        if data.error.is_none() && !data.truncated {
            ui.label(empty_message(tab, &page.query));
        }
        return;
    }
    ui.horizontal(|ui| {
        ui.colored_label(
            MINT,
            format!(
                "{} {}",
                data.rows.len(),
                match tab {
                    Tab::Overview if data.rows.len() == 1 => "DEX file",
                    Tab::Overview => "DEX files",
                    Tab::Classes if data.rows.len() == 1 => "class",
                    Tab::Strings if data.rows.len() == 1 => "string",
                    Tab::Calls if data.rows.len() == 1 => "call site",
                    Tab::Classes => "classes",
                    Tab::Strings => "strings",
                    Tab::Calls => "call sites",
                    Tab::Compare => "changes shown",
                }
            ),
        );
        if let Some(i) = page.selected {
            let value = &data.rows[i].value;
            let copy = ui.input(|input| input.events.contains(&egui::Event::Copy))
                && !ui.ctx().wants_keyboard_input();
            if ui
                .button(if value.contains('\0') {
                    "Copy escaped (contains NUL)"
                } else {
                    "Copy value"
                })
                .clicked()
                || copy
            {
                ui.ctx().copy_text(clipboard(value));
            }
        } else {
            ui.colored_label(MUTED, "Select a row to copy its value");
        }
    });
    ui.add_space(6.);
    if let Some(i) = page.selected {
        let value = &data.rows[i].value;
        let start = page.detail;
        let end = value.floor_char_boundary((start + 2048).min(value.len()));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(start > 0, egui::Button::new("Previous"))
                .clicked()
            {
                page.detail = value.ceil_char_boundary(start.saturating_sub(2048));
            }
            if ui
                .add_enabled(end < value.len(), egui::Button::new("Next"))
                .clicked()
            {
                page.detail = end;
            }
            ui.colored_label(MUTED, format!("Bytes {start}–{end} of {}", value.len()));
        });
        egui::ScrollArea::vertical()
            .id_salt("detail")
            .max_height(60.)
            .show(ui, |ui| {
                let detail = value[start..end].escape_debug().to_string();
                ui.add(
                    egui::TextEdit::multiline(&mut detail.as_str())
                        .desired_width(f32::INFINITY)
                        .desired_rows(1)
                        .font(egui::TextStyle::Monospace),
                );
            });
    }
    ui.monospace(
        RichText::new(format!(
            "{:<19}{}",
            if tab == Tab::Compare {
                "CHANGE"
            } else {
                "DEX FILE"
            },
            match tab {
                Tab::Overview => "VERSION / SIZE / COUNTS",
                Tab::Classes => "CLASS DESCRIPTOR",
                Tab::Strings => "ID        VALUE",
                Tab::Calls => "OFFSET    CALLER",
                Tab::Compare => "VALUE",
            }
        ))
        .color(MUTED),
    );
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt((tab as usize, page.revision))
        .auto_shrink([false, false])
        .show_rows(ui, 24., data.rows.len(), |ui, range| {
            for i in range {
                let row = &data.rows[i];
                let name = &data.entries[row.entry];
                let idx = match tab {
                    Tab::Strings => format!("{:<10}", row.index),
                    Tab::Calls => format!("{:<10}", format!("@{:04x}", row.index)),
                    _ => String::new(),
                };
                let mut preview: String = row
                    .value
                    .chars()
                    .take(256)
                    .flat_map(char::escape_debug)
                    .collect();
                if row.value.chars().nth(256).is_some() {
                    preview.push('…');
                }
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 24.),
                    egui::Sense::click(),
                );
                let fill = if page.selected == Some(i) {
                    ui.visuals().selection.bg_fill
                } else if response.hovered() {
                    Color32::from_rgb(43, 59, 76)
                } else if i.is_multiple_of(2) {
                    Color32::from_rgb(23, 32, 45)
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(rect, 3., fill);
                let text = format!("{:<19}{idx}{preview}", short_name(name));
                let job = highlight(&text, if tab == Tab::Calls { "" } else { &page.query });
                let galley = ui.fonts(|fonts| fonts.layout_job(job));
                ui.painter()
                    .with_clip_rect(rect.intersect(ui.clip_rect()))
                    .galley(
                        rect.left_center() - Vec2::new(0., galley.size().y / 2.),
                        galley,
                        Color32::WHITE,
                    );
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        true,
                        page.selected == Some(i),
                        text.as_str(),
                    )
                });
                if response.clicked() {
                    page.selected = Some(i);
                    page.detail = 0;
                }
                if response.double_clicked() {
                    ui.ctx().copy_text(clipboard(&row.value));
                }
                response.on_hover_text(name);
            }
        });
}

impl eframe::App for Inspector {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
        {
            self.open(path);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::O)) {
            self.choose();
        }
        egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(27, 36, 49))
                    .inner_margin(16),
            )
            .show(ctx, |ui| self.toolbar(ui));
        self.work(ctx);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(17, 24, 34))
                    .inner_margin(18),
            )
            .show(ctx, |ui| {
                if self.path.is_none() {
                    ui.add_space(ui.available_height() * 0.32);
                    ui.vertical_centered(|ui| {
                        ui.heading("Drop an APK or DEX here");
                        ui.colored_label(
                            MUTED,
                            "Browse classes, search strings and trace method calls locally.",
                        );
                        ui.add_space(14.);
                        if ui.button("Choose a file…").clicked() {
                            self.choose();
                        }
                    });
                } else {
                    results(ui, self.tab, &mut self.pages[self.tab as usize]);
                }
            });
    }
}

fn system_fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    let Some(root) = std::env::var_os("WINDIR") else {
        return fonts;
    };
    let dir = PathBuf::from(root).join("Fonts");
    for name in ["arial.ttf", "msyh.ttc", "malgun.ttf"] {
        if let Ok(bytes) = std::fs::read(dir.join(name)) {
            fonts
                .font_data
                .insert(name.into(), egui::FontData::from_owned(bytes).into());
            for family in fonts.families.values_mut() {
                family.push(name.into());
            }
        }
    }
    fonts
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1060., 680.])
            .with_min_inner_size([660., 400.]),
        ..Default::default()
    };
    eframe::run_native(
        "dexpeek",
        options,
        Box::new(|cc| {
            let mut style = egui::Style {
                visuals: egui::Visuals::dark(),
                ..Default::default()
            };
            style.spacing.button_padding = Vec2::new(10., 6.);
            style.spacing.item_spacing = Vec2::new(8., 4.);
            style.visuals.selection.bg_fill = Color32::from_rgb(28, 96, 94);
            style.visuals.override_text_color = Some(Color32::from_rgb(225, 233, 241));
            cc.egui_ctx.set_style(style);
            cc.egui_ctx.set_fonts(system_fonts());
            let mut app = Inspector::default();
            if let Some(path) = std::env::args_os().nth(1) {
                app.open(path.into());
            }
            Ok(Box::new(app))
        }),
    )
}

#[test]
fn interrupted_pair_is_error() {
    let mut app = Inspector::default();
    app.open("a.dex".into());
    app.tab = Tab::Compare;
    app.new_file = Some("b.apk".into());
    let (tx, rx) = mpsc::channel();
    drop(tx);
    app.worker = Some((app.generation, Tab::Compare, rx));
    app.work(&egui::Context::default());
    assert!(app.pages[4].data.as_ref().unwrap().error.is_some());
}

#[test]
fn stale_pair_ignored() {
    let mut app = Inspector::default();
    app.open("a.apk".into());
    app.new_file = Some("b.apk".into());
    let id = app.generation;
    app.swap();
    app.accept(id, Tab::Compare, Results::default());
    assert_eq!(app.path, Some("b.apk".into()));
    assert!(app.pages[4].data.is_none());
}

#[test]
fn descriptor_spans_round_trip() {
    let text = "Ldemo/Main;->xinChào(I)V";
    let job = highlight(text, "Chào");
    assert_eq!(job.text, text);
    assert!(job.sections.len() >= 4);
    assert_eq!(
        empty_message(Tab::Classes, ""),
        "No classes in this selection."
    );
    assert_eq!(empty_message(Tab::Classes, "Main"), "No matches.");
}

#[test]
fn unicode_fallback() {
    let fonts = system_fonts();
    assert!(
        fonts.families[&egui::FontFamily::Monospace]
            .iter()
            .any(|f| f == "msyh.ttc")
            || !PathBuf::from(r"C:\Windows\Fonts\msyh.ttc").exists()
    );
}

#[test]
fn clipboard_and_column() {
    assert_eq!(clipboard("a\0b"), "a\\0b");
    assert_eq!(short_name("12345678901234567890.dex").chars().count(), 18);
}

#[test]
fn copy_full_selection() {
    let ctx = egui::Context::default();
    let mut data = Results::default();
    let value = "Xin chào\n".repeat(60);
    data.entries.push("classes.dex".into());
    data.rows.push(dexpeek::Row {
        entry: 0,
        index: 0,
        value: value.clone().into_boxed_str(),
    });
    let mut page = Page {
        selected: Some(0),
        data: Some(data),
        ..Default::default()
    };
    let mut input = egui::RawInput::default();
    input.events.push(egui::Event::Copy);
    let output = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| results(ui, Tab::Strings, &mut page));
    });
    assert!(
        output
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c,egui::OutputCommand::CopyText(s) if s==&value))
    );
}

#[test]
fn stale_results_and_tabs() {
    let mut app = Inspector::default();
    app.pages[1].query = "Main".into();
    app.pages[2].query = "Hello".into();
    app.open("first.apk".into());
    let old = app.generation;
    app.open("second.apk".into());
    app.accept(old, Tab::Overview, Results::default());
    assert!(app.pages[0].data.is_none());
    assert_eq!(app.pages[1].query, "Main");
    assert_eq!(app.pages[2].query, "Hello");
}
