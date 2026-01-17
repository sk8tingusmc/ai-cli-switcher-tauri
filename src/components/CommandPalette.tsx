import { useState, useEffect, useRef, useCallback } from "react";
import { useSession } from "../contexts/SessionContext";
import { CLI_CONFIGS, type CLIType } from "../types";

interface Command {
  id: string;
  label: string;
  shortcut?: string;
  category: string;
  action: () => void;
}

interface CommandPaletteProps {
  isOpen: boolean;
  onClose: () => void;
}

export function CommandPalette({ isOpen, onClose }: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const {
    activeCLI,
    setActiveCLI,
    toggleBypassMode,
    toggleTeamMode,
    teamModeSupervisor,
    selectProjectDirectory,
    exportConversation,
    openLogsDir,
    resetSession,
  } = useSession();

  // Build command list
  const commands: Command[] = [
    // CLI switching
    ...(Object.keys(CLI_CONFIGS) as CLIType[]).map((cli, index) => ({
      id: `switch-${cli}`,
      label: `Switch to ${CLI_CONFIGS[cli].name}`,
      shortcut: `Alt+${index + 1}`,
      category: "Navigation",
      action: () => setActiveCLI(cli),
    })),
    // Actions
    {
      id: "toggle-bypass",
      label: "Toggle Bypass Approvals Mode",
      category: "Actions",
      action: () => toggleBypassMode(activeCLI),
    },
    {
      id: "select-directory",
      label: "Select Project Directory",
      category: "Actions",
      action: () => selectProjectDirectory(activeCLI),
    },
    {
      id: "export-conversation",
      label: "Export Current Conversation",
      category: "Actions",
      action: () => exportConversation(activeCLI),
    },
    {
      id: "open-logs",
      label: "Open Session Logs Folder",
      category: "Actions",
      action: () => openLogsDir(),
    },
    {
      id: "restart-cli",
      label: "Restart Current CLI",
      category: "Actions",
      action: () => resetSession(activeCLI),
    },
    {
      id: "toggle-team-mode",
      label:
        teamModeSupervisor === activeCLI
          ? "Disable Team Mode"
          : "Enable Team Mode (CLI Collaboration)",
      category: "Actions",
      action: () => toggleTeamMode(activeCLI),
    },
    // LLM Features
    {
      id: "llm-chat-panel",
      label: "Open LLM Chat (Tool-Calling)",
      category: "LLM",
      action: () => {
        window.dispatchEvent(new CustomEvent("open-llm-panel"));
      },
    },
  ];

  // Filter commands based on query
  const filteredCommands = query
    ? commands.filter(
        (cmd) =>
          cmd.label.toLowerCase().includes(query.toLowerCase()) ||
          cmd.category.toLowerCase().includes(query.toLowerCase())
      )
    : commands;

  // Group by category
  const groupedCommands = filteredCommands.reduce(
    (acc, cmd) => {
      if (!acc[cmd.category]) acc[cmd.category] = [];
      acc[cmd.category].push(cmd);
      return acc;
    },
    {} as Record<string, Command[]>
  );

  // Flatten for keyboard navigation
  const flatCommands = Object.values(groupedCommands).flat();

  // Focus input when opened
  useEffect(() => {
    if (isOpen) {
      setQuery("");
      setSelectedIndex(0);
      setTimeout(() => inputRef.current?.focus(), 50);
    }
  }, [isOpen]);

  // Reset selection when query changes
  useEffect(() => {
    setSelectedIndex(0);
  }, [query]);

  const executeCommand = useCallback(
    (cmd: Command) => {
      onClose();
      cmd.action();
    },
    [onClose]
  );

  // Keyboard navigation
  const handleKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      switch (e.key) {
        case "ArrowDown":
          e.preventDefault();
          setSelectedIndex((i) => Math.min(i + 1, flatCommands.length - 1));
          break;
        case "ArrowUp":
          e.preventDefault();
          setSelectedIndex((i) => Math.max(i - 1, 0));
          break;
        case "Enter":
          e.preventDefault();
          if (flatCommands[selectedIndex]) {
            executeCommand(flatCommands[selectedIndex]);
          }
          break;
        case "Escape":
          e.preventDefault();
          onClose();
          break;
      }
    },
    [flatCommands, selectedIndex, executeCommand, onClose]
  );

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-start justify-center pt-24">
      {/* Backdrop */}
      <div className="absolute inset-0 bg-black/60" onClick={onClose} />

      {/* Palette */}
      <div className="relative w-full max-w-xl bg-gray-900 border border-gray-700 rounded-xl shadow-2xl overflow-hidden">
        {/* Search input */}
        <div className="flex items-center gap-3 px-4 py-3 border-b border-gray-700">
          <svg
            className="w-5 h-5 text-gray-400"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
          >
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z"
            />
          </svg>
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={handleKeyDown}
            placeholder="Type a command..."
            className="flex-1 bg-transparent text-white text-lg placeholder-gray-500 focus:outline-none"
          />
          <kbd className="px-2 py-1 text-xs text-gray-400 bg-gray-800 rounded">
            Esc
          </kbd>
        </div>

        {/* Commands list */}
        <div className="max-h-80 overflow-y-auto py-2">
          {Object.entries(groupedCommands).map(([category, cmds]) => (
            <div key={category}>
              <div className="px-4 py-1 text-xs text-gray-500 uppercase tracking-wider">
                {category}
              </div>
              {cmds.map((cmd) => {
                const idx = flatCommands.indexOf(cmd);
                const isSelected = idx === selectedIndex;
                return (
                  <button
                    key={cmd.id}
                    onClick={() => executeCommand(cmd)}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    className={`w-full px-4 py-2 flex items-center justify-between text-left transition-colors ${
                      isSelected
                        ? "bg-blue-600/30 text-white"
                        : "text-gray-300 hover:bg-gray-800"
                    }`}
                  >
                    <span>{cmd.label}</span>
                    {cmd.shortcut && (
                      <kbd className="px-2 py-0.5 text-xs text-gray-400 bg-gray-800 rounded">
                        {cmd.shortcut}
                      </kbd>
                    )}
                  </button>
                );
              })}
            </div>
          ))}

          {flatCommands.length === 0 && (
            <div className="px-4 py-8 text-center text-gray-500">
              No commands found
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
