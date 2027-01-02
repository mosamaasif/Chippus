use chippus::app::{AppCommand, AppView};
use chippus::emulator::{QuirksPreset, Screen};

/// UI preferences owned by the rendering backend rather than core application state.
pub struct UiState {
    pub screen_color: [f32; 3],
    pub about_expanded: bool,
}

impl UiState {
    pub fn new(default_tint: [f32; 3]) -> Self {
        Self {
            screen_color: default_tint,
            about_expanded: true,
        }
    }
}

pub fn draw(
    ui: &mut egui::Ui,
    view: &AppView<'_>,
    state: &mut UiState,
    screen_texture: egui::TextureId,
    commands: &mut Vec<AppCommand>,
) {
    // Side and bottom panels must be added before CentralPanel.
    egui::Panel::right("roms")
        .resizable(true)
        .default_size(240.0)
        .min_size(160.0)
        .max_size(420.0)
        .show(ui, |ui| draw_roms(ui, view, commands));

    egui::Panel::right("debugger")
        .resizable(true)
        .default_size(280.0)
        .min_size(220.0)
        .max_size(480.0)
        .show(ui, |ui| draw_debugger(ui, view));

    egui::Panel::bottom("about")
        .resizable(true)
        .default_size(145.0)
        .min_size(85.0)
        .max_size(320.0)
        .show_collapsible(ui, &mut state.about_expanded, |ui| draw_about(ui));

    egui::CentralPanel::default().show(ui, |ui| {
        draw_central(ui, view, state, screen_texture, commands);
    });
}

fn draw_roms(ui: &mut egui::Ui, view: &AppView<'_>, commands: &mut Vec<AppCommand>) {
    ui.heading("ROMs Available");
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("roms_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if view.roms.is_empty() {
                ui.weak("No .ch8 ROMs found.");
                return;
            }

            ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                for rom in view.roms {
                    let is_active = view
                        .active_rom
                        .is_some_and(|active| active.path == rom.path);
                    let label = match &rom.category {
                        Some(category) => format!("{category} / {}", rom.name),
                        None => rom.name.clone(),
                    };
                    if ui.selectable_label(is_active, label).clicked() {
                        commands.push(AppCommand::LoadRom(rom.path.clone()));
                    }
                }
            });
        });
}

fn draw_debugger(ui: &mut egui::Ui, view: &AppView<'_>) {
    let cpu = &view.cpu;

    ui.heading("Current CPU State");
    ui.separator();

    ui.horizontal(|ui| {
        ui.monospace(format!("PC: {:#06X}", cpu.pc));
        ui.add_space(12.0);
        ui.monospace(format!("I: {:#06X}", cpu.i));
    });

    ui.add_space(4.0);
    egui::Grid::new("cpu_registers")
        .striped(true)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for row in 0..4 {
                for col in 0..4 {
                    let idx = row * 4 + col;
                    ui.monospace(format!("V{idx:X}: {:02X}", cpu.v[idx]));
                }
                ui.end_row();
            }
        });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.monospace(format!("Delay Timer: {}", cpu.delay_timer));
        ui.add_space(12.0);
        ui.monospace(format!("Sound Timer: {}", cpu.sound_timer));
    });

    ui.add_space(4.0);
    ui.monospace(format!("Stack (depth: {}):", cpu.stack.len()));
    ui.horizontal_wrapped(|ui| {
        if cpu.stack.is_empty() {
            ui.weak("(empty)");
        } else {
            for value in cpu.stack {
                ui.monospace(format!("{value:04X}"));
            }
        }
    });

    ui.separator();
    ui.heading("Code");
    ui.separator();

    let start = cpu.code_range.start.min(cpu.ram.len());
    let end = cpu.code_range.end.min(cpu.ram.len());
    let pc = cpu.pc as usize;
    let active_color = egui::Color32::from_rgb(0x40, 0xF0, 0x70);

    egui::ScrollArea::vertical()
        .id_salt("code_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if start >= end {
                ui.weak("Select a ROM to view instructions.");
                return;
            }

            for addr in (start..end).step_by(2) {
                let hi = cpu.ram[addr];
                let line = if addr + 1 < end {
                    let lo = cpu.ram[addr + 1];
                    format!("{addr:04X}: {hi:02X}{lo:02X}")
                } else {
                    format!("{addr:04X}: {hi:02X}--")
                };

                if addr == pc {
                    let response = ui.colored_label(
                        active_color,
                        egui::RichText::new(line).monospace().strong(),
                    );
                    response.scroll_to_me(Some(egui::Align::Center));
                } else {
                    ui.monospace(line);
                }
            }
        });
}

fn draw_about(ui: &mut egui::Ui) {
    ui.heading("About Chippus");
    ui.label("A CHIP-8 emulator with a decoupled platform architecture and live CPU debugger.");
    ui.add_space(6.0);

    ui.label("COSMAC VIP keypad mapping:");
    egui::Grid::new("keypad_reference")
        .spacing([18.0, 2.0])
        .show(ui, |ui| {
            ui.monospace("1 2 3 4  ->  1 2 3 C");
            ui.monospace("Q W E R  ->  4 5 6 D");
            ui.end_row();
            ui.monospace("A S D F  ->  7 8 9 E");
            ui.monospace("Z X C V  ->  A 0 B F");
            ui.end_row();
        });
}

fn draw_central(
    ui: &mut egui::Ui,
    view: &AppView<'_>,
    state: &mut UiState,
    screen_texture: egui::TextureId,
    commands: &mut Vec<AppCommand>,
) {
    if let Some(err) = view.last_error {
        egui::Frame::new()
            .fill(egui::Color32::from_rgb(90, 24, 24))
            .inner_margin(8)
            .corner_radius(4)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        egui::Color32::from_rgb(255, 220, 220),
                        format!("Error: {err}"),
                    );
                    if ui.button("Dismiss").clicked() {
                        commands.push(AppCommand::ClearError);
                    }
                });
            });
        ui.add_space(6.0);
    }

    ui.horizontal_wrapped(|ui| {
        if view.paused {
            if ui.button("Start").clicked() {
                commands.push(AppCommand::Resume);
            }
        } else if ui.button("Pause").clicked() {
            commands.push(AppCommand::Pause);
        }

        if ui.button("Step").clicked() {
            commands.push(AppCommand::Step);
        }
        if ui.button("Reset").clicked() {
            commands.push(AppCommand::Reset);
        }

        ui.separator();

        let mut cpu_hz = view.cpu_hz;
        let slider = egui::Slider::new(&mut cpu_hz, 60..=5000)
            .text("CPU Hz")
            .suffix(" Hz");
        if ui.add(slider).changed() {
            commands.push(AppCommand::SetCpuHz(cpu_hz));
        }

        ui.separator();

        let mut selected = view.cpu.quirks.preset();
        let selected_label = match selected {
            Some(QuirksPreset::CosmacVip) => "COSMAC VIP",
            Some(QuirksPreset::SuperChip) => "SUPER-CHIP",
            None => "Custom",
        };
        ui.label("Quirks:");
        egui::ComboBox::from_id_salt("quirks_preset")
            .selected_text(selected_label)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_value(&mut selected, Some(QuirksPreset::CosmacVip), "COSMAC VIP")
                    .clicked()
                {
                    commands.push(AppCommand::SetQuirksPreset(QuirksPreset::CosmacVip));
                }
                if ui
                    .selectable_value(&mut selected, Some(QuirksPreset::SuperChip), "SUPER-CHIP")
                    .clicked()
                {
                    commands.push(AppCommand::SetQuirksPreset(QuirksPreset::SuperChip));
                }
            });

        ui.separator();

        ui.label("Display Color:");
        ui.color_edit_button_rgb(&mut state.screen_color);

        ui.separator();
        ui.toggle_value(&mut state.about_expanded, "About");
    });

    ui.separator();

    let avail = ui.available_size();
    let alloc_size = egui::vec2(avail.x.max(0.0), avail.y.max(0.0));
    let (rect, _) = ui.allocate_exact_size(alloc_size, egui::Sense::hover());

    if alloc_size.x > 0.0 && alloc_size.y > 0.0 {
        let aspect = Screen::WIDTH as f32 / Screen::HEIGHT as f32;
        let (display_w, display_h) = if alloc_size.x / alloc_size.y > aspect {
            (alloc_size.y * aspect, alloc_size.y)
        } else {
            (alloc_size.x, alloc_size.x / aspect)
        };
        let screen_rect =
            egui::Rect::from_center_size(rect.center(), egui::vec2(display_w, display_h));
        let tint = egui::Color32::from(egui::Rgba::from_rgb(
            state.screen_color[0],
            state.screen_color[1],
            state.screen_color[2],
        ));
        egui::Image::new((screen_texture, egui::vec2(display_w, display_h)))
            .tint(tint)
            .paint_at(ui, screen_rect);
    }
}
