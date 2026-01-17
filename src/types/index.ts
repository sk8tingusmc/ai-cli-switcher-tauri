export type CLIType = "claude" | "gemini" | "codex" | "copilot" | "llm";

export interface CLIConfig {
  id: CLIType;
  name: string;
  description: string;
  color: string;
  icon: string;
}

export const CLI_CONFIGS: Record<CLIType, CLIConfig> = {
  claude: {
    id: "claude",
    name: "Claude",
    description: "Anthropic's Claude AI assistant",
    color: "#D97706",
    icon: "C",
  },
  gemini: {
    id: "gemini",
    name: "Gemini",
    description: "Google's Gemini AI",
    color: "#4285F4",
    icon: "G",
  },
  codex: {
    id: "codex",
    name: "Codex",
    description: "OpenAI Codex CLI",
    color: "#10A37F",
    icon: "X",
  },
  copilot: {
    id: "copilot",
    name: "Copilot",
    description: "GitHub Copilot CLI",
    color: "#6E40C9",
    icon: "P",
  },
  llm: {
    id: "llm",
    name: "Local LLM",
    description: "Local LLM with Ollama",
    color: "#F472B6",
    icon: "L",
  },
};

export interface Session {
  id: string;
  cliType: CLIType;
  ptySessionId: string | null;
  isActive: boolean;
  isConnected: boolean;
  bypassMode: boolean;
  workingDir: string | null;
  theme: string | null;
  // For LLM tab - the selected Ollama model
  selectedModel?: string;
}

export interface TerminalTheme {
  background: string;
  foreground: string;
  cursor: string;
  cursorAccent: string;
  selection: string;
  black: string;
  red: string;
  green: string;
  yellow: string;
  blue: string;
  magenta: string;
  cyan: string;
  white: string;
  brightBlack: string;
  brightRed: string;
  brightGreen: string;
  brightYellow: string;
  brightBlue: string;
  brightMagenta: string;
  brightCyan: string;
  brightWhite: string;
}

export const TERMINAL_THEMES: Record<string, TerminalTheme> = {
  claude: {
    background: "#1a1410",
    foreground: "#f5e6d3",
    cursor: "#D97706",
    cursorAccent: "#1a1410",
    selection: "rgba(217, 119, 6, 0.3)",
    black: "#1a1410",
    red: "#ef4444",
    green: "#22c55e",
    yellow: "#D97706",
    blue: "#3b82f6",
    magenta: "#ec4899",
    cyan: "#06b6d4",
    white: "#f5e6d3",
    brightBlack: "#525252",
    brightRed: "#f87171",
    brightGreen: "#4ade80",
    brightYellow: "#F59E0B",
    brightBlue: "#60a5fa",
    brightMagenta: "#f472b6",
    brightCyan: "#22d3ee",
    brightWhite: "#ffffff",
  },
  gemini: {
    background: "#0d1117",
    foreground: "#e6edf3",
    cursor: "#4285F4",
    cursorAccent: "#0d1117",
    selection: "rgba(66, 133, 244, 0.3)",
    black: "#0d1117",
    red: "#ff7b72",
    green: "#7ee787",
    yellow: "#e3b341",
    blue: "#4285F4",
    magenta: "#d2a8ff",
    cyan: "#79c0ff",
    white: "#e6edf3",
    brightBlack: "#6e7681",
    brightRed: "#ffa198",
    brightGreen: "#a5d6a7",
    brightYellow: "#ffd54f",
    brightBlue: "#8AB4F8",
    brightMagenta: "#e0b0ff",
    brightCyan: "#a5d6ff",
    brightWhite: "#ffffff",
  },
  codex: {
    background: "#0a0f14",
    foreground: "#d4d4d4",
    cursor: "#10A37F",
    cursorAccent: "#0a0f14",
    selection: "rgba(16, 163, 127, 0.3)",
    black: "#0a0f14",
    red: "#f44336",
    green: "#10A37F",
    yellow: "#ffeb3b",
    blue: "#2196f3",
    magenta: "#e91e63",
    cyan: "#00bcd4",
    white: "#d4d4d4",
    brightBlack: "#546e7a",
    brightRed: "#ef5350",
    brightGreen: "#34D399",
    brightYellow: "#fff176",
    brightBlue: "#42a5f5",
    brightMagenta: "#f06292",
    brightCyan: "#26c6da",
    brightWhite: "#ffffff",
  },
  copilot: {
    background: "#0d1117",
    foreground: "#c9d1d9",
    cursor: "#6E40C9",
    cursorAccent: "#0d1117",
    selection: "rgba(110, 64, 201, 0.3)",
    black: "#0d1117",
    red: "#ff7b72",
    green: "#7ee787",
    yellow: "#d29922",
    blue: "#58a6ff",
    magenta: "#6E40C9",
    cyan: "#39c5cf",
    white: "#c9d1d9",
    brightBlack: "#484f58",
    brightRed: "#ffa198",
    brightGreen: "#aff5b4",
    brightYellow: "#e3b341",
    brightBlue: "#79c0ff",
    brightMagenta: "#8B5CF6",
    brightCyan: "#56d4dd",
    brightWhite: "#f0f6fc",
  },
  llm: {
    background: "#1a0a1a",
    foreground: "#f5d0e6",
    cursor: "#F472B6",
    cursorAccent: "#1a0a1a",
    selection: "rgba(244, 114, 182, 0.3)",
    black: "#1a0a1a",
    red: "#f87171",
    green: "#4ade80",
    yellow: "#fbbf24",
    blue: "#60a5fa",
    magenta: "#F472B6",
    cyan: "#22d3ee",
    white: "#f5d0e6",
    brightBlack: "#525252",
    brightRed: "#fca5a5",
    brightGreen: "#86efac",
    brightYellow: "#fcd34d",
    brightBlue: "#93c5fd",
    brightMagenta: "#F9A8D4",
    brightCyan: "#67e8f9",
    brightWhite: "#ffffff",
  },
};
