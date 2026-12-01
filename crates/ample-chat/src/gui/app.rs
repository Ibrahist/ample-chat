use std::sync::Arc;

use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use tokio::sync::mpsc;

use crate::client::{self, ClientError, ClientEvent, ClientSession, ConnectionHandle};
use crate::gui::state::{GuiState, Screen};

/// Main egui desktop application for ample-chat.
pub struct GuiApp {
    pub state: GuiState,
    rt_handle: tokio::runtime::Handle,
    session: Option<Arc<ClientSession>>,
    outgoing_tx: Option<mpsc::Sender<String>>,
    ws_handle: Option<tokio::task::JoinHandle<()>>,

    connect_result_rx: std::sync::mpsc::Receiver<Result<ConnectionHandle, ClientError>>,
    connect_result_tx: std::sync::mpsc::Sender<Result<ConnectionHandle, ClientError>>,

    event_rx: std::sync::mpsc::Receiver<ClientEvent>,
    event_tx: std::sync::mpsc::Sender<ClientEvent>,

    icon_texture: Option<egui::TextureHandle>,
}

impl Drop for GuiApp {
    fn drop(&mut self) {
        self.clean_disconnect();
    }
}

impl GuiApp {
    /// Creates a new `GuiApp` given a Tokio runtime handle.
    pub fn new(rt_handle: tokio::runtime::Handle) -> Self {
        let (connect_result_tx, connect_result_rx) = std::sync::mpsc::channel();
        let (event_tx, event_rx) = std::sync::mpsc::channel();

        Self {
            state: GuiState::new(),
            rt_handle,
            session: None,
            outgoing_tx: None,
            ws_handle: None,
            connect_result_tx,
            connect_result_rx,
            event_tx,
            event_rx,
            icon_texture: None,
        }
    }

    /// Disconnects cleanly and wipes session keys, password, and message history from RAM.
    pub fn clean_disconnect(&mut self) {
        self.state.disconnect();
        if let Some(handle) = self.ws_handle.take() {
            handle.abort();
        }
        self.outgoing_tx = None;
        self.session = None;
    }

    /// Triggers the background connection and authentication process.
    fn initiate_connect(&mut self, ctx: egui::Context) {
        let (host, port, username) = match self.state.validate_login_inputs() {
            Ok(vals) => vals,
            Err(err) => {
                self.state.error_message = Some(err);
                return;
            }
        };

        self.state.start_connecting();

        let password = self.state.password.clone();
        let use_tls = self.state.use_tls;
        let connect_tx = self.connect_result_tx.clone();

        self.rt_handle.spawn(async move {
            let res = client::connect(&host, port, &username, &password, use_tls).await;
            let _ = connect_tx.send(res);
            ctx.request_repaint();
        });
    }

    /// Sends an outgoing message to the WebSocket background worker.
    fn send_outgoing_message(&mut self, text: String) {
        if let Some(tx) = &self.outgoing_tx {
            let tx = tx.clone();
            self.rt_handle.spawn(async move {
                let _ = tx.send(text).await;
            });
        }
    }

    /// Polls background connection results and incoming WebSocket events.
    fn poll_background_events(&mut self, ctx: &egui::Context) {
        // 1. Check for connection completion
        while let Ok(res) = self.connect_result_rx.try_recv() {
            match res {
                Ok(conn) => {
                    self.session = Some(conn.session);
                    self.outgoing_tx = Some(conn.outgoing_tx);
                    self.ws_handle = Some(conn.ws_handle);
                    self.state.on_connection_success();

                    // Forward incoming WS events from Tokio to GUI thread
                    let mut ws_event_rx = conn.event_rx;
                    let event_tx = self.event_tx.clone();
                    let ctx_clone = ctx.clone();

                    self.rt_handle.spawn(async move {
                        while let Some(event) = ws_event_rx.recv().await {
                            if event_tx.send(event).is_err() {
                                break;
                            }
                            ctx_clone.request_repaint();
                        }
                    });
                }
                Err(e) => {
                    let err_display = match &e {
                        ClientError::ServerError { status, message } => {
                            format!("Authentication rejected by server ({status}): {message}")
                        }
                        ClientError::Auth(msg) => format!("Authentication failed: {msg}"),
                        ClientError::Http(err) => {
                            if err.is_connect() {
                                "Cannot reach server. Verify host address and port.".to_string()
                            } else if err.is_timeout() {
                                "Connection timed out. Server is not responding.".to_string()
                            } else {
                                format!("Connection error: {err}")
                            }
                        }
                        _ => format!("Connection failed: {e}"),
                    };
                    self.state.on_connection_error(err_display);
                }
            }
        }

        // 2. Drain incoming ClientEvents
        while let Ok(event) = self.event_rx.try_recv() {
            self.state.handle_event(event);
        }
    }

    fn get_icon_texture(&mut self, ctx: &egui::Context) -> &egui::TextureHandle {
        self.icon_texture.get_or_insert_with(|| {
            let icon_data = eframe::icon_data::from_png_bytes(crate::gui::APP_ICON_PNG)
                .expect("valid app icon");
            let color_image = egui::ColorImage::from_rgba_unmultiplied(
                [icon_data.width as usize, icon_data.height as usize],
                &icon_data.rgba,
            );
            ctx.load_texture("app_icon", color_image, Default::default())
        })
    }

    /// Renders the login screen.
    fn render_login_screen(&mut self, ctx: &egui::Context) {
        let icon_tex = self.get_icon_texture(ctx).clone();

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(30.0);
                ui.add(egui::Image::new(&icon_tex).fit_to_exact_size(Vec2::new(72.0, 72.0)));
                ui.add_space(10.0);
                ui.heading(
                    RichText::new("ample-chat")
                        .size(28.0)
                        .color(Color32::from_rgb(0, 200, 255))
                        .strong(),
                );
                ui.label(
                    RichText::new("Encrypted, RAM-only chat with zero-knowledge SRP-6a")
                        .color(Color32::GRAY)
                        .italics(),
                );
                ui.add_space(20.0);

                let card_stroke = Stroke::new(1.0_f32, Color32::from_gray(60));
                egui::Frame::group(ui.style())
                    .stroke(card_stroke)
                    .inner_margin(egui::Margin::same(24))
                    .show(ui, |ui| {
                        ui.set_max_width(380.0);

                        // Error banner if any
                        if let Some(err) = &self.state.error_message {
                            egui::Frame::new()
                                .fill(Color32::from_rgb(60, 20, 20))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(200, 50, 50)))
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("⚠")
                                                .color(Color32::from_rgb(255, 100, 100))
                                                .strong(),
                                        );
                                        ui.label(
                                            RichText::new(err)
                                                .color(Color32::from_rgb(255, 120, 120)),
                                        );
                                    });
                                });
                            ui.add_space(10.0);
                        }

                        let enabled = !self.state.is_connecting;

                        egui::Grid::new("login_grid")
                            .num_columns(2)
                            .spacing([12.0, 12.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new("Server Host:").strong());
                                ui.add_enabled(
                                    enabled,
                                    egui::TextEdit::singleline(&mut self.state.host)
                                        .hint_text("e.g. 127.0.0.1 or domain")
                                        .desired_width(220.0),
                                );
                                ui.end_row();

                                ui.label(RichText::new("Server Port:").strong());
                                ui.add_enabled(
                                    enabled,
                                    egui::TextEdit::singleline(&mut self.state.port_str)
                                        .hint_text("8000")
                                        .desired_width(220.0),
                                );
                                ui.end_row();

                                ui.label(RichText::new("Username:").strong());
                                ui.add_enabled(
                                    enabled,
                                    egui::TextEdit::singleline(&mut self.state.username)
                                        .hint_text("Your display name")
                                        .desired_width(220.0),
                                );
                                ui.end_row();

                                ui.label(RichText::new("Room Password:").strong());
                                ui.add_enabled(
                                    enabled,
                                    egui::TextEdit::singleline(&mut *self.state.password)
                                        .password(true)
                                        .hint_text("Secret room password")
                                        .desired_width(220.0),
                                );
                                ui.end_row();

                                ui.label("");
                                ui.add_enabled(
                                    enabled,
                                    egui::Checkbox::new(
                                        &mut self.state.use_tls,
                                        "Use TLS (HTTPS / WSS)",
                                    ),
                                );
                                ui.end_row();
                            });

                        ui.add_space(18.0);

                        if self.state.is_connecting {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new(" Authenticating with server...")
                                        .color(Color32::from_rgb(0, 200, 255)),
                                );
                            });
                        } else {
                            let connect_btn = ui.add_sized(
                                [ui.available_width(), 34.0],
                                egui::Button::new(
                                    RichText::new("Connect to Chat")
                                        .size(15.0)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(0, 120, 215)),
                            );

                            let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if connect_btn.clicked() || enter_pressed {
                                self.initiate_connect(ctx.clone());
                            }
                        }
                    });
            });
        });
    }

    /// Renders the chat screen.
    fn render_chat_screen(&mut self, ctx: &egui::Context) {
        let icon_tex = self.get_icon_texture(ctx).clone();

        // 1. Top Header Panel
        egui::TopBottomPanel::top("header_panel")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_gray(30))
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new(&icon_tex).fit_to_exact_size(Vec2::new(20.0, 20.0)));
                    ui.label(
                        RichText::new("ample-chat")
                            .color(Color32::from_rgb(0, 200, 255))
                            .strong()
                            .size(16.0),
                    );
                    ui.separator();

                    if self.state.use_tls {
                        ui.label(
                            RichText::new("🔒 [TLS SECURE]")
                                .color(Color32::from_rgb(80, 220, 80))
                                .strong(),
                        );
                    } else {
                        ui.label(
                            RichText::new("⚠ [PLAINTEXT TRANSPORT]")
                                .color(Color32::from_rgb(255, 180, 0))
                                .strong(),
                        );
                    }

                    ui.separator();
                    ui.label(
                        RichText::new(format!("User: @{}", self.state.username))
                            .color(Color32::from_rgb(220, 220, 220))
                            .strong(),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(
                                RichText::new("Disconnect")
                                    .color(Color32::from_rgb(255, 100, 100))
                                    .strong(),
                            )
                            .clicked()
                        {
                            self.clean_disconnect();
                        }
                    });
                });
            });

        // 2. Bottom Status Bar Panel
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_gray(25))
                    .inner_margin(egui::Margin::symmetric(14, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.state.connected {
                        ui.label(
                            RichText::new("● Connected")
                                .color(Color32::from_rgb(80, 220, 80))
                                .strong(),
                        );
                    } else {
                        ui.label(
                            RichText::new(format!("○ {}", self.state.status))
                                .color(Color32::from_rgb(255, 100, 100))
                                .strong(),
                        );
                    }

                    if !self.state.use_tls {
                        ui.separator();
                        ui.label(
                            RichText::new(
                                "⚠️ Warning: No TLS! Messages are E2E encrypted, but metadata is visible on network.",
                            )
                            .color(Color32::from_rgb(255, 190, 50))
                            .size(11.5),
                        );
                    }
                });
            });

        // 3. Bottom Input Box Panel
        egui::TopBottomPanel::bottom("input_panel")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_gray(32))
                    .inner_margin(egui::Margin::symmetric(14, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Check for keyboard submit (Enter without Shift)
                    let enter_pressed =
                        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));

                    let input_edit = egui::TextEdit::multiline(&mut self.state.input)
                        .hint_text("Type a message... (Enter to send, Shift+Enter for newline)")
                        .desired_rows(2)
                        .desired_width(ui.available_width() - 80.0);

                    let response = ui.add(input_edit);

                    if enter_pressed && response.has_focus() {
                        if let Some(msg_to_send) = self.state.submit_input() {
                            self.send_outgoing_message(msg_to_send);
                        }
                        response.request_focus();
                    }

                    let send_btn = ui.add_sized(
                        [70.0, 36.0],
                        egui::Button::new(RichText::new("Send").strong())
                            .fill(Color32::from_rgb(0, 120, 215)),
                    );

                    if send_btn.clicked() {
                        if let Some(msg_to_send) = self.state.submit_input() {
                            self.send_outgoing_message(msg_to_send);
                        }
                        response.request_focus();
                    }
                });
            });

        // 4. Right Side Online Users Panel
        egui::SidePanel::right("users_panel")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_gray(28))
                    .inner_margin(egui::Margin::symmetric(12, 10)),
            )
            .default_width(170.0)
            .width_range(130.0..=240.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!("Online ({})", self.state.users.len()))
                        .strong()
                        .color(Color32::WHITE)
                        .size(14.0),
                );
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    for user in &self.state.users {
                        let is_self = user.username.eq_ignore_ascii_case(&self.state.username);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("•")
                                    .color(Color32::from_rgb(80, 220, 80))
                                    .strong(),
                            );
                            if is_self {
                                ui.label(
                                    RichText::new(format!("{} (you)", user.username))
                                        .color(Color32::from_rgb(80, 220, 80))
                                        .strong(),
                                );
                            } else {
                                ui.label(RichText::new(&user.username).color(Color32::WHITE));
                            }
                        });
                    }
                });
            });

        // 5. Central Messages Area
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_gray(22))
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ctx, |ui| {
                render_messages_panel(ui, &self.state.messages, self.state.auto_scroll);
            });
    }
}

fn format_short_time(timestamp: &str) -> &str {
    if timestamp.len() >= 19 {
        &timestamp[11..19]
    } else {
        timestamp
    }
}

/// Renders the scrollable chat transcript with WhatsApp-style left/right alignment:
/// outgoing messages (`is_self`) on the right, incoming messages on the left.
fn render_messages_panel(
    ui: &mut egui::Ui,
    messages: &[crate::client::DisplayMessage],
    auto_scroll: bool,
) -> Vec<(bool, egui::Rect)> {
    let mut rendered_rects = Vec::with_capacity(messages.len());

    egui::ScrollArea::vertical()
        .auto_shrink([false; 2])
        .stick_to_bottom(auto_scroll)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 8.0);

            if messages.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("No messages yet. Say hello below!")
                            .color(Color32::from_gray(130))
                            .italics(),
                    );
                });
                return;
            }

            for msg in messages {
                let rect = render_message_bubble(ui, msg);
                rendered_rects.push((msg.is_self, rect));
            }
        });

    rendered_rects
}

/// Renders a single chat message bubble aligned right for self and left for others.
fn render_message_bubble(ui: &mut egui::Ui, msg: &crate::client::DisplayMessage) -> egui::Rect {
    let time_short = format_short_time(&msg.timestamp);
    let avail_width = ui.available_width().max(80.0);
    let max_bubble_width = (avail_width * 0.72).clamp(160.0_f32.min(avail_width), avail_width);
    let inner_pad_x: i8 = 12;
    let inner_pad_y: i8 = 8;
    let max_content_width = (max_bubble_width - f32::from(inner_pad_x) * 2.0 - 2.0).max(40.0);

    let (corner_radius, sender_label) = if msg.is_self {
        (
            egui::CornerRadius {
                nw: 12,
                ne: 4,
                sw: 12,
                se: 12,
            },
            format!("{} (you)", msg.sender),
        )
    } else {
        (
            egui::CornerRadius {
                nw: 4,
                ne: 12,
                sw: 12,
                se: 12,
            },
            msg.sender.clone(),
        )
    };

    let (fill, stroke, sender_color) = if msg.failed {
        (
            Color32::from_rgb(72, 26, 26),
            Stroke::new(1.0_f32, Color32::from_rgb(185, 70, 70)),
            Color32::from_rgb(255, 130, 130),
        )
    } else if msg.is_self {
        (
            Color32::from_rgb(21, 66, 49),
            Stroke::new(1.0_f32, Color32::from_rgb(46, 128, 92)),
            Color32::from_rgb(110, 230, 155),
        )
    } else {
        (
            Color32::from_rgb(38, 44, 54),
            Stroke::new(1.0_f32, Color32::from_rgb(64, 74, 90)),
            Color32::from_rgb(80, 210, 255),
        )
    };

    let mut header_job = egui::text::LayoutJob::default();
    header_job.append(
        &sender_label,
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::proportional(12.5),
            color: sender_color,
            ..Default::default()
        },
    );
    header_job.append(
        &format!("  [{time_short}]"),
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::monospace(10.5),
            color: Color32::from_gray(155),
            ..Default::default()
        },
    );

    let header_galley = egui::WidgetText::from(header_job).into_galley(
        ui,
        Some(egui::TextWrapMode::Wrap),
        max_content_width,
        egui::TextStyle::Body,
    );

    let body_rich = if msg.failed {
        RichText::new(&msg.content)
            .color(Color32::from_rgb(255, 150, 150))
            .italics()
    } else {
        RichText::new(&msg.content).color(Color32::from_gray(240))
    };

    let body_galley = egui::WidgetText::from(body_rich).into_galley(
        ui,
        Some(egui::TextWrapMode::Wrap),
        max_content_width,
        egui::TextStyle::Body,
    );

    let bubble_inner_width = header_galley
        .size()
        .x
        .max(body_galley.size().x)
        .min(max_content_width);
    let bubble_outer_width =
        (bubble_inner_width + f32::from(inner_pad_x) * 2.0 + 2.0).min(avail_width);

    let mut bubble_rect = egui::Rect::NOTHING;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if msg.is_self {
            let left_gap = (avail_width - bubble_outer_width).max(0.0);
            if left_gap > 0.0 {
                ui.add_space(left_gap);
            }
        }

        let frame_resp = egui::Frame::new()
            .fill(fill)
            .stroke(stroke)
            .corner_radius(corner_radius)
            .inner_margin(egui::Margin::symmetric(inner_pad_x, inner_pad_y))
            .show(ui, |ui| {
                ui.set_width(bubble_inner_width);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 3.0);
                    ui.add(egui::Label::new(header_galley).selectable(true));
                    ui.add(egui::Label::new(body_galley).selectable(true));
                });
            });

        bubble_rect = frame_resp.response.rect;
    });

    bubble_rect
}

impl eframe::App for GuiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Clean disconnect on close request
        if ctx.input(|i| i.viewport().close_requested()) {
            self.clean_disconnect();
        }

        self.poll_background_events(ctx);

        match self.state.screen {
            Screen::Login => self.render_login_screen(ctx),
            Screen::Chat => self.render_chat_screen(ctx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::DisplayMessage;

    fn sample_msg(id: &str, sender: &str, content: &str, is_self: bool) -> DisplayMessage {
        DisplayMessage {
            id: id.to_string(),
            sender: sender.to_string(),
            counter: 0,
            timestamp: "2026-12-01T14:32:05Z".to_string(),
            content: content.to_string(),
            is_self,
            failed: false,
        }
    }

    #[test]
    fn test_gui_bubbles_align_left_for_peer_and_right_for_self() {
        let ctx = egui::Context::default();
        let messages = vec![
            sample_msg("1", "bob", "Hey there!", false),
            sample_msg("2", "alice", "Hello Bob!", true),
        ];

        let mut raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(720.0, 480.0),
            )),
            ..Default::default()
        };
        raw_input.focused = true;

        let mut rects = Vec::new();
        let _ = ctx.run(raw_input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                rects = render_messages_panel(ui, &messages, true);
            });
        });

        assert_eq!(rects.len(), 2);
        let (peer_is_self, peer_rect) = rects[0];
        let (self_is_self, self_rect) = rects[1];

        assert!(!peer_is_self);
        assert!(self_is_self);

        // Peer message sits on the left half; self message sits on the right half
        assert!(
            peer_rect.min.x < 40.0,
            "expected peer bubble near left edge, got {peer_rect:?}"
        );
        assert!(
            peer_rect.max.x < 400.0,
            "expected peer bubble to stay compact on left, got {peer_rect:?}"
        );
        assert!(
            self_rect.min.x > peer_rect.max.x,
            "expected self bubble ({self_rect:?}) to start strictly to the right of peer bubble ({peer_rect:?})"
        );
        assert!(
            self_rect.max.x > 650.0,
            "expected self bubble near right edge, got {self_rect:?}"
        );
    }

    #[test]
    fn test_gui_long_messages_wrap_within_bubble_width() {
        let ctx = egui::Context::default();
        let long_text = "This is a much longer encrypted chat message designed to verify word wrapping inside both left and right chat bubbles cleanly without spanning across the full panel.";
        let messages = vec![
            sample_msg("1", "bob", long_text, false),
            sample_msg("2", "alice", long_text, true),
        ];

        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(800.0, 500.0),
            )),
            ..Default::default()
        };

        let mut rects = Vec::new();
        let _ = ctx.run(raw_input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                rects = render_messages_panel(ui, &messages, true);
            });
        });

        assert_eq!(rects.len(), 2);
        let peer_rect = rects[0].1;
        let self_rect = rects[1].1;

        assert!(peer_rect.width() <= 600.0);
        assert!(self_rect.width() <= 600.0);
        assert!(self_rect.min.x > 180.0);
        assert!(peer_rect.min.x < self_rect.min.x);
    }
}
