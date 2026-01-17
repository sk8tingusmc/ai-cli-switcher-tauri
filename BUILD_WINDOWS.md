# Building AI CLI Switcher (Tauri 2.0) on Windows

## Prerequisites

1. **Rust** - Install from https://rustup.rs/
   ```powershell
   winget install Rustlang.Rustup
   ```

2. **Node.js** - Install from https://nodejs.org/ (v18+)

3. **Visual Studio Build Tools** - Required for Windows compilation
   ```powershell
   winget install Microsoft.VisualStudio.2022.BuildTools
   ```
   Then run the Visual Studio Installer and select "Desktop development with C++"

4. **WebView2** - Usually pre-installed on Windows 11, otherwise:
   ```powershell
   winget install Microsoft.EdgeWebView2Runtime
   ```

## Building

1. Open PowerShell or Command Prompt

2. Navigate to the project:
   ```powershell
   cd C:\Users\Blake\dev\typescript\ai-cli-switcher-tauri
   ```

3. Install npm dependencies (if not already done):
   ```powershell
   npm install
   ```

4. Build and run in development mode:
   ```powershell
   npm run tauri:dev
   ```

5. Or build for production:
   ```powershell
   npm run tauri:build
   ```

## Troubleshooting

### "Rust is not installed"
Run `rustup --version` to verify Rust is installed. If not, download from https://rustup.rs/

### "MSVC not found"
Install Visual Studio Build Tools with "Desktop development with C++" workload.

### WebView2 issues
Ensure Microsoft Edge WebView2 Runtime is installed.

## Project Structure

- `src/` - React TypeScript frontend
- `src-tauri/` - Rust backend
- `src-tauri/src/` - Rust source code
  - `pty/` - Terminal emulation
  - `commands/` - Tauri IPC commands
  - `services/` - Ollama integration
  - `security/` - Path sandboxing
  - `tools/` - LLM tool execution

## Features

- Multi-CLI support (Claude, Gemini, Codex, Copilot, Local LLM)
- xterm.js terminal emulation with portable-pty
- Ollama integration with tool calling
- Secure file access sandboxing
- ~5MB binary (vs ~120MB Electron)
