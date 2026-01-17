import { useSession } from "../contexts/SessionContext";
import { CLI_CONFIGS, type CLIType } from "../types";

export function Header() {
  const { activeCLI, setActiveCLI, sessions, teamModeSupervisor } = useSession();

  const cliTypes: CLIType[] = ["claude", "gemini", "codex", "copilot", "llm"];

  return (
    <header className="bg-header-bg border-b border-gray-700 px-4 py-2">
      <div className="flex items-center justify-between">
        {/* Logo and Title */}
        <div className="flex items-center gap-3">
          <div className="w-8 h-8 rounded-lg bg-gradient-to-br from-blue-500 to-purple-600 flex items-center justify-center text-white font-bold text-sm">
            AI
          </div>
          <h1 className="text-white font-semibold">CLI Switcher</h1>
          <span className="text-xs text-gray-500 bg-gray-800 px-2 py-0.5 rounded">
            Tauri 2.0
          </span>
        </div>

        {/* CLI Tabs */}
        <div className="flex items-center gap-1">
          {cliTypes.map((cli, index) => {
            const config = CLI_CONFIGS[cli];
            const session = sessions[cli];
            const isActive = activeCLI === cli;
            const isTeamSupervisor = teamModeSupervisor === cli;

            return (
              <button
                key={cli}
                onClick={() => setActiveCLI(cli)}
                className={`
                  relative px-4 py-2 rounded-t-lg transition-all duration-200
                  ${
                    isActive
                      ? "bg-terminal-bg text-white border-t border-l border-r border-gray-700"
                      : "text-gray-400 hover:text-white hover:bg-gray-800"
                  }
                `}
                title={`${config.name} (Alt+${index + 1})`}
              >
                <div className="flex items-center gap-2">
                  <span
                    className="w-2 h-2 rounded-full"
                    style={{
                      backgroundColor: session?.isConnected
                        ? config.color
                        : "#6b7280",
                    }}
                  />
                  <span className="text-sm font-medium">{config.name}</span>
                  {session?.bypassMode && (
                    <span className="text-xs text-yellow-500">⚡</span>
                  )}
                  {isTeamSupervisor && (
                    <span className="text-xs text-blue-400">👑</span>
                  )}
                </div>
              </button>
            );
          })}
        </div>

        {/* Actions */}
        <div className="flex items-center gap-2">
          <button
            onClick={() =>
              window.dispatchEvent(
                new CustomEvent("open-command-palette")
              )
            }
            className="px-3 py-1.5 text-sm text-gray-300 bg-gray-800 hover:bg-gray-700 rounded border border-gray-700 transition-colors"
          >
            <span className="mr-2">⌘</span>
            <span>Ctrl+Shift+P</span>
          </button>
        </div>
      </div>
    </header>
  );
}
