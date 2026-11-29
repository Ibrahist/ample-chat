use ample_chat_proto::UserSummary;
use zeroize::{Zeroize, Zeroizing};

use crate::client::{ClientEvent, DisplayMessage};

/// Active screen in the GUI application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Login,
    Chat,
}

/// Pure state for the GUI client, separated from egui rendering.
pub struct GuiState {
    pub screen: Screen,
    pub host: String,
    pub port_str: String,
    pub username: String,
    pub password: Zeroizing<String>,
    pub use_tls: bool,
    pub is_connecting: bool,
    pub error_message: Option<String>,

    pub messages: Vec<DisplayMessage>,
    pub users: Vec<UserSummary>,
    pub input: String,
    pub status: String,
    pub connected: bool,
    pub auto_scroll: bool,
}

impl Default for GuiState {
    fn default() -> Self {
        Self::new()
    }
}

impl GuiState {
    /// Creates a new initial GUI state.
    /// Prefills the password from AMPLE_CHAT_PASSWORD if present.
    pub fn new() -> Self {
        let env_pwd = std::env::var("AMPLE_CHAT_PASSWORD").unwrap_or_default();

        Self {
            screen: Screen::Login,
            host: "127.0.0.1".to_string(),
            port_str: "8000".to_string(),
            username: String::new(),
            password: Zeroizing::new(env_pwd),
            use_tls: false,
            is_connecting: false,
            error_message: None,

            messages: Vec::new(),
            users: Vec::new(),
            input: String::new(),
            status: "Disconnected".to_string(),
            connected: false,
            auto_scroll: true,
        }
    }

    /// Parses the port string into a `u16`.
    pub fn parsed_port(&self) -> Result<u16, String> {
        self.port_str
            .trim()
            .parse::<u16>()
            .map_err(|_| "Port must be a valid number between 1 and 65535".to_string())
    }

    /// Validates login inputs before initiating connection.
    pub fn validate_login_inputs(&self) -> Result<(String, u16, String), String> {
        let host = self.host.trim().to_string();
        if host.is_empty() {
            return Err("Server host cannot be empty".to_string());
        }

        let port = self.parsed_port()?;

        let username = self.username.trim().to_string();
        if username.is_empty() {
            return Err("Username cannot be empty".to_string());
        }

        if self.password.trim().is_empty() {
            return Err("Password cannot be empty".to_string());
        }

        Ok((host, port, username))
    }

    /// Prepares state for a connection attempt.
    pub fn start_connecting(&mut self) {
        self.is_connecting = true;
        self.error_message = None;
        self.status = "Connecting...".to_string();
    }

    /// Called when the connection and authentication succeed.
    pub fn on_connection_success(&mut self) {
        self.is_connecting = false;
        self.screen = Screen::Chat;
        self.connected = true;
        self.status = "Connected".to_string();
        self.error_message = None;
        self.messages.clear();
        self.users.clear();
        self.input.clear();
    }

    /// Called when the connection or authentication fails.
    pub fn on_connection_error(&mut self, err: String) {
        self.is_connecting = false;
        self.screen = Screen::Login;
        self.connected = false;
        self.status = "Disconnected".to_string();
        self.error_message = Some(err);
    }

    /// Disconnects from the current session and clears sensitive data from RAM.
    pub fn disconnect(&mut self) {
        self.screen = Screen::Login;
        self.is_connecting = false;
        self.connected = false;
        self.status = "Disconnected".to_string();
        self.error_message = None;

        // Securely wipe sensitive data from RAM
        self.password.zeroize();
        self.input.zeroize();
        self.input.clear();
        self.messages.clear();
        self.users.clear();
    }

    /// Submits the current input buffer.
    /// Returns `Some(trimmed_text)` if non-empty, and clears the input buffer.
    pub fn submit_input(&mut self) -> Option<String> {
        let trimmed = self.input.trim().to_string();
        if !trimmed.is_empty() {
            self.input.clear();
            Some(trimmed)
        } else {
            None
        }
    }

    /// Handles keyboard input for message editing.
    /// Returns `Some(message_to_send)` when Enter is pressed without Shift.
    pub fn handle_input_key(&mut self, enter_pressed: bool, shift_down: bool) -> Option<String> {
        if enter_pressed {
            if shift_down {
                self.input.push('\n');
                None
            } else {
                self.submit_input()
            }
        } else {
            None
        }
    }

    /// Updates state from a received `ClientEvent`.
    pub fn handle_event(&mut self, event: ClientEvent) {
        match event {
            ClientEvent::Connected => {
                self.connected = true;
                self.status = "Connected".to_string();
            }
            ClientEvent::Disconnected(reason) => {
                self.connected = false;
                self.status = format!("Disconnected ({reason})");
            }
            ClientEvent::MessageReceived(msg) => {
                self.messages.push(msg);
            }
            ClientEvent::UserJoined(user) => {
                if !self.users.iter().any(|u| u.user_id == user.user_id) {
                    self.users.push(user);
                }
            }
            ClientEvent::UserLeft(user_id) => {
                self.users.retain(|u| u.user_id != user_id);
            }
            ClientEvent::UserList(users) => {
                self.users = users;
            }
            ClientEvent::Notice(notice) => {
                self.status = notice;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state() {
        let state = GuiState::new();
        assert_eq!(state.screen, Screen::Login);
        assert_eq!(state.host, "127.0.0.1");
        assert_eq!(state.port_str, "8000");
        assert!(!state.connected);
        assert!(!state.is_connecting);
        assert!(state.messages.is_empty());
        assert!(state.users.is_empty());
    }

    #[test]
    fn test_login_validation() {
        let mut state = GuiState::new();
        state.username = "".to_string();
        state.password = Zeroizing::new("".to_string());

        assert!(state.validate_login_inputs().is_err());

        state.username = "alice".to_string();
        assert!(state.validate_login_inputs().is_err());

        state.password = Zeroizing::new("secret42".to_string());
        assert!(state.validate_login_inputs().is_ok());

        state.port_str = "not-a-port".to_string();
        assert!(state.validate_login_inputs().is_err());

        state.port_str = "9000".to_string();
        assert!(state.validate_login_inputs().is_ok());
    }

    #[test]
    fn test_submit_input_trims_and_ignores_empty() {
        let mut state = GuiState::new();

        state.input = "   ".to_string();
        assert_eq!(state.submit_input(), None);
        assert_eq!(state.input, "   ");

        state.input = "  Hello world!  ".to_string();
        let submitted = state.submit_input();
        assert_eq!(submitted, Some("Hello world!".to_string()));
        assert_eq!(state.input, "");
    }

    #[test]
    fn test_handle_input_key_enter_and_shift_enter() {
        let mut state = GuiState::new();

        state.input = "First line".to_string();

        // Shift+Enter inserts newline
        let res = state.handle_input_key(true, true);
        assert_eq!(res, None);
        assert_eq!(state.input, "First line\n");

        // Add more text
        state.input.push_str("Second line");

        // Enter without Shift submits
        let res = state.handle_input_key(true, false);
        assert_eq!(res, Some("First line\nSecond line".to_string()));
        assert_eq!(state.input, "");
    }

    #[test]
    fn test_handle_event_connected_and_disconnected() {
        let mut state = GuiState::new();
        assert!(!state.connected);

        state.handle_event(ClientEvent::Connected);
        assert!(state.connected);
        assert_eq!(state.status, "Connected");

        state.handle_event(ClientEvent::Disconnected(
            "Reconnecting in 2s...".to_string(),
        ));
        assert!(!state.connected);
        assert_eq!(state.status, "Disconnected (Reconnecting in 2s...)");
    }

    #[test]
    fn test_handle_event_users_and_messages() {
        let mut state = GuiState::new();

        // User list
        state.handle_event(ClientEvent::UserList(vec![
            UserSummary {
                user_id: "u1".to_string(),
                username: "alice".to_string(),
            },
            UserSummary {
                user_id: "u2".to_string(),
                username: "bob".to_string(),
            },
        ]));
        assert_eq!(state.users.len(), 2);

        // User joined
        state.handle_event(ClientEvent::UserJoined(UserSummary {
            user_id: "u3".to_string(),
            username: "carol".to_string(),
        }));
        assert_eq!(state.users.len(), 3);

        // User joined duplicate is ignored
        state.handle_event(ClientEvent::UserJoined(UserSummary {
            user_id: "u3".to_string(),
            username: "carol".to_string(),
        }));
        assert_eq!(state.users.len(), 3);

        // User left
        state.handle_event(ClientEvent::UserLeft("u2".to_string()));
        assert_eq!(state.users.len(), 2);
        assert!(!state.users.iter().any(|u| u.user_id == "u2"));

        // Message received
        state.handle_event(ClientEvent::MessageReceived(DisplayMessage {
            id: "msg-1".to_string(),
            sender: "alice".to_string(),
            counter: 0,
            timestamp: "2026-11-29T12:00:00Z".to_string(),
            content: "Hello everyone!".to_string(),
            is_self: false,
            failed: false,
        }));
        assert_eq!(state.messages.len(), 1);
        assert_eq!(state.messages[0].content, "Hello everyone!");

        // Notice
        state.handle_event(ClientEvent::Notice("Encryption error".to_string()));
        assert_eq!(state.status, "Encryption error");
    }

    #[test]
    fn test_disconnect_zeroizes_and_resets() {
        let mut state = GuiState::new();
        state.password = Zeroizing::new("super-secret-password".to_string());
        state.on_connection_success();
        state.input = "Draft message".to_string();
        state.handle_event(ClientEvent::MessageReceived(DisplayMessage {
            id: "1".to_string(),
            sender: "bob".to_string(),
            counter: 1,
            timestamp: "now".to_string(),
            content: "secret chat".to_string(),
            is_self: false,
            failed: false,
        }));

        assert_eq!(state.screen, Screen::Chat);
        assert_eq!(state.messages.len(), 1);

        state.disconnect();

        assert_eq!(state.screen, Screen::Login);
        assert_eq!(state.messages.len(), 0);
        assert_eq!(state.input, "");
        assert_eq!(*state.password, "");
    }

    #[test]
    fn test_utf8_non_ascii_handling() {
        let mut state = GuiState::new();
        state.username = "ユーザー1".to_string();
        state.password = Zeroizing::new("🔑パスワード42".to_string());
        state.input = "Привет мир! 🌍 مرحبا".to_string();

        let submitted = state.submit_input();
        assert_eq!(submitted, Some("Привет мир! 🌍 مرحبا".to_string()));
        assert_eq!(state.input, "");

        state.handle_event(ClientEvent::MessageReceived(DisplayMessage {
            id: "utf8-1".to_string(),
            sender: "ユーザー1".to_string(),
            counter: 0,
            timestamp: "2026-11-29T20:00:00Z".to_string(),
            content: "Café & Crème brûlée — 🚀".to_string(),
            is_self: true,
            failed: false,
        }));

        assert_eq!(state.messages[0].content, "Café & Crème brûlée — 🚀");
        assert_eq!(state.messages[0].sender, "ユーザー1");
    }
}
