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
                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .stick_to_bottom(self.state.auto_scroll)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 6.0);

                        for msg in &self.state.messages {
                            let time_short = if msg.timestamp.len() >= 19 {
                                &msg.timestamp[11..19]
                            } else {
                                &msg.timestamp
                            };

                            ui.horizontal_wrapped(|ui| {
                                // Timestamp
                                ui.label(
                                    RichText::new(format!("[{time_short}] "))
                                        .color(Color32::from_gray(120))
                                        .monospace(),
                                );

                                // Sender
                                if msg.is_self {
                                    ui.label(
                                        RichText::new(format!("{}: ", msg.sender))
                                            .color(Color32::from_rgb(80, 220, 80))
                                            .strong(),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new(format!("{}: ", msg.sender))
                                            .color(Color32::from_rgb(0, 200, 255))
                                            .strong(),
                                    );
                                }

                                // Content
                                if msg.failed {
                                    ui.label(
                                        RichText::new(&msg.content)
                                            .color(Color32::from_rgb(255, 100, 100))
                                            .italics(),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new(&msg.content).color(Color32::from_gray(230)),
                                    );
                                }
                            });
                        }
                    });
            });
    }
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
