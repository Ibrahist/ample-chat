<p align="center">
  <img src="assets/ample-chat-app-icon-light.svg" width="128" height="128" alt="ample-chat app icon"><br>
  <h1 align="center">🔐 ample-chat</h1>
</p>

<p align="center">
  <b>Encrypted, RAM-only desktop and terminal chat.</b><br>
  No disks. No databases. No logs. Zero-knowledge authentication.
</p>

<p align="center">
  🌐 <b>Live Project Website & Web Guide:</b> <a href="https://ibrahist.github.io/ample-chat/"><b>https://ibrahist.github.io/ample-chat/</b></a>
</p>

<p align="center">
  <a href="https://ibrahist.github.io/ample-chat/"><img src="https://img.shields.io/badge/Website-ibrahist.github.io%2Fample--chat-0A7F5C?style=for-the-badge&logo=googlechrome&logoColor=white" alt="Live Website"></a>
  <img src="https://img.shields.io/badge/Rust-100%25%20Safe-orange?style=for-the-badge&logo=rust" alt="Rust">
  <img src="https://img.shields.io/badge/Encryption-AES--256--GCM-red?style=for-the-badge&logo=letsencrypt" alt="AES-256-GCM">
  <img src="https://img.shields.io/badge/Authentication-SRP--6a-blue?style=for-the-badge" alt="SRP-6a">
  <img src="https://img.shields.io/badge/Memory-RAM--Only-purple?style=for-the-badge" alt="RAM Only">
  <img src="https://img.shields.io/badge/GUI-egui%20%2F%20eframe-blueviolet?style=for-the-badge" alt="egui GUI">
  <img src="https://img.shields.io/badge/TUI-ratatui-green?style=for-the-badge" alt="ratatui TUI">
</p>

<p align="center">
  <img src="https://img.shields.io/github/license/Ibrahist/ample-chat?style=flat-square" alt="License">
  <img src="https://img.shields.io/github/stars/Ibrahist/ample-chat?style=flat-square" alt="Stars">
  <img src="https://img.shields.io/github/forks/Ibrahist/ample-chat?style=flat-square" alt="Forks">
  <img src="https://img.shields.io/github/issues/Ibrahist/ample-chat?style=flat-square" alt="Issues">
</p>

<p align="center">
  <sub>
    This project is an independent Rust implementation inspired by the ideas and
    privacy-focused approach of <b>cmd-chat</b>.
  </sub>
</p>

<p align="center">
  💡 Inspired by
  <a href="https://github.com/diorwave/cmd-chat">
    <b>diorwave/cmd-chat</b>
  </a>
</p>

---

> **Privacy-first • High-performance • End-to-end encrypted • Zero persistence**  
> 🌐 **Interactive Documentation & Downloads:** [https://ibrahist.github.io/ample-chat/](https://ibrahist.github.io/ample-chat/)

`ample-chat` is a high-performance, memory-only chat application offering both a modern native desktop GUI (`egui`/`eframe`) and a terminal TUI (`ratatui`), written in **100% safe, idiomatic Rust**.

---

## 🖥️ Desktop GUI Screenshots (`v0.2.0`)

The native desktop GUI (`ample-chat-gui`, built with `egui` / `eframe`) is available now in **v0.2.0**.

### Encrypted Chat Room (TLS Secure)
![ample-chat v0.2.0 Desktop GUI - TLS Encrypted Chat](assets/screenshots/gui-chat-tls.jpg)

| Zero-Knowledge SRP-6a Login & TLS Setup | Plaintext Transport Security Warning |
| :---: | :---: |
| ![ample-chat v0.2.0 Desktop GUI - Login Screen](assets/screenshots/gui-login.jpg) | ![ample-chat v0.2.0 Desktop GUI - Plaintext Transport Warning](assets/screenshots/gui-plaintext-warning.jpg) |

---

## 🛰️ Real Topology & Honest Architecture

The original `cmd-chat` claimed to be "peer-to-peer / no central server". In technical reality, it operated as a relayed client-server architecture where one participant acts as host and other participants connect to that host over HTTP and WebSockets.

`ample-chat` embraces an honest architectural model:

```text
┌─────────────┐                         ┌──────────────────────┐                         ┌─────────────┐
│  Client A   │ ──── E2E Ciphertext ──►│  ample-chat Relay    │─── E2E Ciphertext ────►│  Client B   │
│   (Alice)   │ ◄──── E2E Ciphertext ──│  (In-Memory Server)  │◄── E2E Ciphertext ─────│    (Bob)    │
└─────────────┘                         └──────────────────────┘                         └─────────────┘
      │                                           │                                           │
      ▼                                           ▼                                           ▼
 Room Key Derived                         Stores RAM Ciphertext                       Room Key Derived
 Argon2id + HKDF                          CANNOT Decrypt Messages                     Argon2id + HKDF
```

### 👁️ What the Host / Relay Server CAN See

- 🌐 IP addresses and connection timestamps of connected clients.
- 👥 Total count and usernames of currently connected peers.
- 📡 Transport-level metadata (WebSocket frame sizes, transmission frequency).
- 🔐 Raw encrypted ciphertext frames and nonces.

### 🚫 What the Host / Relay Server CANNOT See

- 🔑 **Your password:** Authentication uses SRP-6a (Secure Remote Password). Passwords never cross the network.
- 💬 **Your plaintext messages:** Messages are encrypted end-to-end on clients prior to sending.
- 🔐 **Your room encryption key:** The room key is derived on clients via Argon2id + HKDF using the password; the server never derives or receives it.
- 🗃️ **Historical chat logs:** Nothing is written to disk or database. All state vanishes when the server process ends.

---

## 🌳 How It Works

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│                            🔑 SRP-6a AUTHENTICATION                          │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   CLIENT (Alice)                                    SERVER (Relay)           │
│      │                                                     │                 │
│      │──────────── POST /srp/init {username, A} ──────────►│                 │
│      │             (A = client public ephemeral g^a)       │                 │
│      │                                                     │                 │
│      │◄─────────── {user_id, B, salt, room_salt} ─────────│                 │
│      │             (B = server public ephemeral kv + g^b) │                 │
│      │             (room_salt = random 16 bytes)          │                 │
│      │                                                     │                 │
│      │  [client derives room_key via Argon2id + HKDF]      │                 │
│      │                                                     │                 │
│      │──────────── POST /srp/verify {user_id, M} ─────────►│                 │
│      │             (M = client proof H(A || B || K))       │                 │
│      │                                                     │                 │
│      │◄─────────── {H_AMK, session_key} ──────────────────│                 │
│      │                                                     │                 │
│      │       🤝 Mutual authentication complete             │                 │
│      │                                                     │                 │
├──────────────────────────────────────────────────────────────────────────────┤
│                     🔒 E2E ENCRYPTED WEBSOCKET CHAT                         │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│      │════════════ WebSocket /ws/chat?user_id ═══════════►│                 │
│      │                                                     │                 │
│      │      🔐 Encrypt(Payload, room_key)                  │                 │
│      │────────────────────────────────────────────────────►│                 │
│      │                                                     │                 │
│      │◄──────────── Broadcast raw ciphertext ──────────────│                 │
│      │                                                     │                 │
│      │      🔓 Decrypt(Ciphertext, room_key)               │                 │
│      │                                                     │                 │
│      │      [server holds ONLY ciphertext]                 │                 │
│      │      [keys & plaintext zeroized on disconnect]      │                 │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
```

### 🔑 Key Hierarchy

```text
                         🔑 password
                              │
                 ┌────────────┴────────────┐
                 │                         │
                 ▼                         ▼
             SRP-6a                    Argon2id
          RFC 5054 2048-bit          password + room_salt
                 │                         │
                 ▼                         ▼
          session_key              HKDF-SHA256
       per-client authentication         │
                                           ▼
                                   🔐 room_key
                                           │
                                           ▼
                                  AES-256-GCM
                                   256-bit key
```

### 📦 Encrypted Message Wire Frame

```text
┌─────────────────────────────────────────────────────────────────┐
│                     USER PLAINTEXT MESSAGE                      │
└──────────────────────────────┬──────────────────────────────────┘
                               │
                               ▼
                    ┌──────────────────────┐
                    │  EncryptedPayload    │
                    │                      │
                    │  sender              │
                    │  counter             │
                    │  timestamp_ms        │
                    │  content             │
                    └──────────┬───────────┘
                               │
                               ▼
                        🔐 AES-256-GCM
                               │
                               ▼
┌─────────────────────────────────────────────────────────────────┐
│ Version │       Nonce        │ Ciphertext + Authentication Tag │
│  1 byte │     12 bytes       │              N + 16 bytes       │
└─────────────────────────────────────────────────────────────────┘
                               │
                               ▼
                         Base64 Frame
                               │
                               ▼
                    WebSocket Message
                               │
                               ▼
                       🛰️ Relay Server
                               │
                               ▼
                     Broadcast to Peers
```

---

## 🔒 Security Improvements Over `cmd-chat`

| 🔐 Feature              | 🐍 Original Python `cmd-chat`      | 🦀 Rust `ample-chat`                                     |
| ----------------------- | ---------------------------------- | -------------------------------------------------------- |
| 🖥️ Client Interfaces    | CLI only                           | Desktop GUI (`egui`/`eframe`) & Terminal TUI (`ratatui`) |
| 🔑 Room Key Derivation  | Pure `HKDF(password, room_salt)`   | `Argon2id` + `HKDF-SHA256`                               |
| 🔐 Symmetric Cipher     | Fernet (AES-128-CBC + HMAC-SHA256) | AES-256-GCM                                              |
| 🛡️ Replay & Spoofing    | None                               | Monotonic counter + verified sender                      |
| 🧠 Memory Safety        | Python memory management           | `zeroize` + `secrecy`                                    |
| 🚫 Unsafe Code          | Dynamic Python runtime             | `#![forbid(unsafe_code)]`                                |
| ⏱️ Constant-time Checks | Standard equality                  | `subtle` constant-time verification                      |
| 🔑 Credential Hygiene   | CLI password exposure              | Environment variable / hidden stdin                      |
| 🚦 Abuse Controls       | Unlimited throughput               | Token-bucket rate limiting                               |
| 🔒 Transport Warnings   | Silent plaintext operation         | Loud runtime warnings without TLS                        |

---

## 📦 Complete Platform Guide: Install & Run

> 💡 **Visual Web Guide:** You can also browse the interactive, copy-ready installation guide and download assets directly on our official website: [https://ibrahist.github.io/ample-chat/](https://ibrahist.github.io/ample-chat/).

`ample-chat` provides two distinct binaries:
1. **`ample-chat`**: The core binary containing the in-memory **Relay Server** (`serve`) and the keyboard-driven **Terminal TUI Client** (`connect`).
2. **`ample-chat-gui`**: The native, hardware-accelerated **Desktop GUI Client** with embedded application iconography and zero-persistence RAM security.

---

### 🪟 Windows (10 / 11 / Windows Server)

#### Option 1: Pre-built Release Binary (Fastest)

1. Download **[`ample-chat-0.2.0-x86_64-pc-windows-msvc.zip`](https://github.com/Ibrahist/ample-chat-gui/releases/download/v0.2.0/ample-chat-0.2.0-x86_64-pc-windows-msvc.zip)** from GitHub Releases.
2. Extract the archive in PowerShell or File Explorer:
   ```powershell
   Expand-Archive -Path .\ample-chat-0.2.0-x86_64-pc-windows-msvc.zip -DestinationPath .\ample-chat
   cd .\ample-chat\ample-chat-0.2.0-x86_64-pc-windows-msvc
   ```
3. **Run the Desktop GUI:**
   - Double-click `ample-chat-gui.exe` in File Explorer (displays the native green chat bubble app icon).
   - Or launch from PowerShell / Command Prompt:
     ```powershell
     .\ample-chat-gui.exe
     ```
   > [!NOTE]
   > If Windows SmartScreen appears ("Windows protected your PC"), click **More info** → **Run anyway**. This prompt occurs for unsigned open-source binaries.

4. **Host a Chat Room (Relay Server):**
   ```powershell
   .\ample-chat.exe serve 0.0.0.0 8000
   ```
   Enter your room password when prompted.

5. **Connect via Terminal TUI:**
   ```powershell
   .\ample-chat.exe connect 127.0.0.1 8000 alice
   ```

#### Option 2: Build From Source with Cargo

Requires the [Rust toolchain](https://rustup.rs/) (MSVC build tools):
```powershell
# Clone the repository
git clone https://github.com/Ibrahist/ample-chat-gui.git
cd ample-chat-gui

# Run the Desktop GUI
cargo run --release --features gui --bin ample-chat-gui

# Host a room
cargo run --release --bin ample-chat -- serve 0.0.0.0 8000

# Connect via Terminal TUI
cargo run --release --bin ample-chat -- connect 127.0.0.1 8000 alice
```

---

### 🍎 macOS (Apple Silicon M1–M4 & Intel x86_64)

#### Option 1: Pre-built Release Binary

1. Download the archive matching your Mac's CPU architecture:
   - **Apple Silicon (M1/M2/M3/M4):** [`ample-chat-0.2.0-aarch64-apple-darwin.tar.gz`](https://github.com/Ibrahist/ample-chat-gui/releases/download/v0.2.0/ample-chat-0.2.0-aarch64-apple-darwin.tar.gz)
   - **Intel x86_64:** [`ample-chat-0.2.0-x86_64-apple-darwin.tar.gz`](https://github.com/Ibrahist/ample-chat-gui/releases/download/v0.2.0/ample-chat-0.2.0-x86_64-apple-darwin.tar.gz)

2. Extract and clear the macOS Gatekeeper quarantine flag:
   ```bash
   # Extract the archive
   tar -xzf ample-chat-0.2.0-*-apple-darwin.tar.gz
   cd ample-chat-0.2.0-*-apple-darwin

   # Clear Gatekeeper quarantine attribute
   xattr -d com.apple.quarantine ample-chat*
   chmod +x ample-chat*
   ```

3. **Run the Desktop GUI Client:**
   ```bash
   ./ample-chat-gui
   ```

4. **Host a Chat Room (Relay Server):**
   ```bash
   ./ample-chat serve 0.0.0.0 8000
   ```

5. **Connect via Terminal TUI:**
   ```bash
   ./ample-chat connect 127.0.0.1 8000 alice
   ```

6. *(Optional)* Install system-wide:
   ```bash
   sudo cp ample-chat ample-chat-gui /usr/local/bin/
   ```

#### Option 2: Build From Source on macOS

```bash
git clone https://github.com/Ibrahist/ample-chat-gui.git
cd ample-chat-gui

# Build all binaries
cargo build --release --all-features

# Run the GUI
./target/release/ample-chat-gui
```

---

### 🐧 Linux (Ubuntu, Debian, Fedora, Arch, Alpine, etc.)

`ample-chat` provides statically linked **Musl** binaries that run on virtually any Linux distribution without glibc version conflicts.

#### Option 1: Pre-built Static Musl Binary

1. Download the archive for your architecture:
   - **x86_64:** [`ample-chat-0.2.0-x86_64-unknown-linux-musl.tar.gz`](https://github.com/Ibrahist/ample-chat-gui/releases/download/v0.2.0/ample-chat-0.2.0-x86_64-unknown-linux-musl.tar.gz)
   - **ARM64 (aarch64):** [`ample-chat-0.2.0-aarch64-unknown-linux-musl.tar.gz`](https://github.com/Ibrahist/ample-chat-gui/releases/download/v0.2.0/ample-chat-0.2.0-aarch64-unknown-linux-musl.tar.gz)

2. Extract and make executable:
   ```bash
   tar -xzf ample-chat-0.2.0-x86_64-unknown-linux-musl.tar.gz
   cd ample-chat-0.2.0-x86_64-unknown-linux-musl
   chmod +x ample-chat*
   ```

3. **Host a Chat Room:**
   ```bash
   ./ample-chat serve 0.0.0.0 8000
   ```

4. **Connect via Terminal TUI Client:**
   ```bash
   ./ample-chat connect 127.0.0.1 8000 alice
   ```

5. *(Optional)* Install to system path:
   ```bash
   sudo cp ample-chat /usr/local/bin/
   ```

#### Option 2: Build GUI from Source on Linux (Wayland / X11)

To compile the native Desktop GUI on Linux, ensure the graphical windowing dependencies are installed:

- **Ubuntu / Debian:**
  ```bash
  sudo apt-get update
  sudo apt-get install -y libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
    libxinerama-dev libgl1-mesa-dev libwayland-dev libxkbcommon-dev
  ```
- **Fedora / RHEL:**
  ```bash
  sudo dnf install -y libX11-devel libXcursor-devel libXrandr-devel libXi-devel \
    libXinerama-devel mesa-libGL-devel wayland-devel libxkbcommon-devel
  ```
- **Arch Linux:**
  ```bash
  sudo pacman -S --needed libx11 libxcursor libxrandr libxi libxinerama mesa wayland libxkbcommon
  ```

Then build and run:
```bash
git clone https://github.com/Ibrahist/ample-chat-gui.git
cd ample-chat-gui
cargo run --release --features gui --bin ample-chat-gui
```

#### Option 3: Docker Container (Relay Server)

Run the ephemeral relay server inside an isolated container:
```bash
docker run -it --rm \
  -p 8000:8000 \
  -e AMPLE_CHAT_PASSWORD="my-super-secret-room-password" \
  ghcr.io/ample-chat/ample-chat:latest
```

---

### 🔒 Step-by-Step Usage Guide

#### 1️⃣ Step 1: Start the Relay Server

The relay broker coordinates SRP authentication and routes encrypted WebSocket frames between peers. It never receives plaintext and never writes to disk.

- **Interactive Password Prompt (Recommended):**
  ```bash
  ample-chat serve 0.0.0.0 8000
  ```
- **Automated Password via Environment Variable:**
  ```bash
  # Linux & macOS
  export AMPLE_CHAT_PASSWORD="my-secure-room-password"
  ample-chat serve 0.0.0.0 8000

  # Windows (PowerShell)
  $env:AMPLE_CHAT_PASSWORD="my-secure-room-password"
  .\ample-chat.exe serve 0.0.0.0 8000
  ```

- **Production Setup with TLS Encryption:**
  Generate self-signed development certificates or use Let's Encrypt:
  ```bash
  openssl req -x509 -newkey rsa:4096 -keyout key.pem -out cert.pem -days 365 -nodes -subj "/CN=localhost"

  # Start server with TLS certificates
  ample-chat serve 0.0.0.0 8443 --cert cert.pem --key key.pem
  ```

---

#### 2️⃣ Step 2: Connect Clients

##### Desktop GUI Client (`ample-chat-gui`)
1. Launch `ample-chat-gui` (or `ample-chat-gui.exe`).
2. Fill in the connection card:
   - **Server Host:** `127.0.0.1` (or your relay server's IP / domain)
   - **Server Port:** `8000` (or `8443` for TLS)
   - **Username:** Your display name (e.g. `alice`)
   - **Room Password:** The shared passphrase (masked input)
   - **Use TLS:** Check if the server is running TLS
3. Click **Connect to Room**.
4. Enjoy real-time encrypted chat with auto-scroll, member roster, and instant memory wipe upon disconnect.

##### Terminal TUI Client (`ample-chat connect`)
Connect directly from your terminal:
```bash
# Standard plaintext connection (LAN / Local)
ample-chat connect 127.0.0.1 8000 alice

# Secure TLS transport connection
ample-chat connect mychat.example.com 8443 alice --tls
```

---

### 🎮 Interface Controls & Shortcuts

#### 🖥️ Desktop GUI Client (`ample-chat-gui`)

| Control | Action |
| :--- | :--- |
| `Enter` (or click `Send`) | 💬 Broadcast encrypted message |
| `Shift + Enter` | ↵ Insert a newline in message text box |
| `Disconnect` button | 🧹 Disconnect and immediately zeroize credentials, keys & messages from RAM |
| Close Window (`✕`) | 🚪 Clean exit: drops session, terminates WebSocket, wipes all secrets |
| `Use TLS` toggle | 🔒 Toggle HTTPS/WSS transport with loud visual plaintext warnings |

#### 💻 Terminal TUI Client (`ample-chat connect`)

| Key | Action |
| :--- | :--- |
| `Enter` | 💬 Send message |
| `Esc` | 🚪 Quit application immediately |
| `Ctrl + C` | 🧹 Clean termination with instant memory wipe |

---

### 🎛️ Cargo Feature Flags

When compiling from source, you can selectively compile only the frontends you need:

| Feature Flag | Default | Binaries Enabled | Dependencies Included |
| :--- | :---: | :--- | :--- |
| `tui` | **Yes** | `ample-chat` (TUI + Server) | `ratatui`, `crossterm` |
| `gui` | No | `ample-chat-gui` (Desktop GUI) | `eframe`, `egui` (persistence disabled) |

```bash
# Terminal-only build (minimal dependencies)
cargo build --release

# Desktop GUI-only build
cargo build --release --no-default-features --features gui --bin ample-chat-gui

# Full workspace build (Server, TUI, and GUI)
cargo build --release --all-features
```

---

## 🛡️ Threat Model & Limitations

### 🌐 1. Host Metadata Visibility

The host running `ample-chat serve` sees client IP addresses, message sizes, and traffic patterns.

If anonymity is required, connect through **Tor or a trusted VPN**.

### 💻 2. Endpoint Compromise

If an attacker compromises your local terminal or has physical access to your machine while `ample-chat` is running, they can inspect memory or keystrokes.

### 🔑 3. Password Entropy

Because room keys are derived from the shared room password using Argon2id, use a strong passphrase with high entropy.

### 🔒 4. Transport Security (TLS)

When running without `--tls`, eavesdroppers on the local network (e.g. public Wi-Fi) can observe ciphertext and SRP public ephemerals.

**Always use TLS in untrusted network environments.**

---

## 🛡️ CI/CD & Branch Protection

Before merging into `main`, GitHub repository branch protection rules must require the following status checks:

| ✅ Check                         | 🔧 Workflow    |
| -------------------------------- | -------------- |
| Test — `ubuntu-latest`           | `ci.yml`       |
| Test — `macos-latest`            | `ci.yml`       |
| Test — `windows-latest`          | `ci.yml`       |
| MSRV Check — Rust 1.75           | `ci.yml`       |
| Cargo Audit — RustSec            | `security.yml` |
| Cargo Deny                       | `security.yml` |
| Unsafe Code Audit — Cargo Geiger | `security.yml` |

---

## 📊 Security Stack

```text
                    🛡️ ample-chat
                         │
        ┌────────────────┼────────────────┐
        │                │                │
        ▼                ▼                ▼
     🔐 Auth          🔑 Keys          💬 Chat
        │                │                │
      SRP-6a          Argon2id        AES-256-GCM
        │                │                │
        ▼                ▼                ▼
   Zero-Knowledge    HKDF-SHA256     E2E Encryption
        │                │                │
        └────────────────┼────────────────┘
                         │
                         ▼
                    🧠 RAM ONLY
                         │
                         ▼
                  🗑️ ZERO PERSISTENCE
```
---

## 📜 License & Credits

`ample-chat` is licensed under the **MIT License**.

This project is an independent Rust implementation inspired by and based on the ideas of [`cmd-chat`](https://github.com/diorwave/cmd-chat) by **diorwave**, originally licensed under the MIT License.

---

<p align="center">
  🔐 <b>Privacy-first communication.</b><br>
  ⚡ <b>Fast. Secure. Memory-only.</b><br>
  🦀 <b>Built with Rust.</b>
</p>

<p align="center">
  🌐 <a href="https://ibrahist.github.io/ample-chat/"><b>Visit Project Website & Interactive Documentation</b></a>
</p>

<p align="center">
  <sub>ample-chat — encrypted desktop and terminal communication without persistent storage.</sub>
</p>
