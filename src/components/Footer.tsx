import { useState } from "react";
import { useSession } from "../contexts/SessionContext";
import { CLI_CONFIGS } from "../types";

export function Footer() {
  const {
    activeCLI,
    sessions,
    teamModeSupervisor,
    toggleBypassMode,
    toggleTeamMode,
    selectProjectDirectory,
    resetSession,
    exportConversation,
    openLogsDir,
  } = useSession();

  const [showMoreMenu, setShowMoreMenu] = useState(false);

  const session = sessions[activeCLI];
  const config = CLI_CONFIGS[activeCLI];

  // Don't show bypass/team mode for LLM tab
  const showCLIControls = activeCLI !== "llm";

  const handleReset = async () => {
    await resetSession(activeCLI);
    // The Terminal component will auto-reconnect when it sees isConnected=false
  };

  return (
    <footer className="bg-header-bg border-t border-gray-700 px-4 py-2">
      <div className="flex items-center justify-between">
        {/* Left side - Controls */}
        <div className="flex items-center gap-3">
          {/* Reset Button */}
          <button
            onClick={handleReset}
            className="px-2 py-1 text-xs bg-gray-700 hover:bg-gray-600 text-gray-300 rounded transition-colors flex items-center gap-1"
            title="Restart CLI session"
          >
            <svg className="w-3 h-3" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
            </svg>
            Reset
          </button>

          {/* Directory Selector */}
          <button
            onClick={() => selectProjectDirectory(activeCLI)}
            className="px-2 py-1 text-xs bg-gray-700 hover:bg-gray-600 text-gray-300 rounded transition-colors flex items-center gap-1"
            title="Select project directory"
          >
            <svg className="w-3 h-3" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z" />
            </svg>
            {session?.workingDir ? session.workingDir.split(/[/\\]/).pop() : "Directory"}
          </button>

          {/* Bypass Mode Toggle - only for CLI tabs */}
          {showCLIControls && (
            <label className="flex items-center gap-1.5 text-xs text-gray-400 cursor-pointer">
              <input
                type="checkbox"
                checked={session?.bypassMode || false}
                onChange={() => toggleBypassMode(activeCLI)}
                className="w-3 h-3 rounded border-gray-600 bg-gray-700 text-yellow-500 focus:ring-yellow-500 focus:ring-offset-0"
              />
              <span className={session?.bypassMode ? "text-yellow-500" : ""}>
                Bypass Approvals
              </span>
            </label>
          )}

          {/* Team Mode Toggle - only for CLI tabs */}
          {showCLIControls && (
            <label className="flex items-center gap-1.5 text-xs text-gray-400 cursor-pointer">
              <input
                type="checkbox"
                checked={teamModeSupervisor === activeCLI}
                onChange={() => toggleTeamMode(activeCLI)}
                className="w-3 h-3 rounded border-gray-600 bg-gray-700 text-blue-500 focus:ring-blue-500 focus:ring-offset-0"
              />
              <span className={teamModeSupervisor === activeCLI ? "text-blue-400" : ""}>
                Team Mode {teamModeSupervisor === activeCLI && "(Supervisor)"}
              </span>
            </label>
          )}
        </div>

        {/* Right side - Status & More */}
        <div className="flex items-center gap-3">
          {/* Connection Status */}
          <span className="flex items-center gap-1.5 text-xs text-gray-400">
            <span
              className="w-2 h-2 rounded-full"
              style={{
                backgroundColor: session?.isConnected ? config.color : "#6b7280",
              }}
            />
            {session?.isConnected ? "Connected" : "Disconnected"}
          </span>

          {/* More Options Menu */}
          <div className="relative">
            <button
              onClick={() => setShowMoreMenu(!showMoreMenu)}
              className="p-1 text-gray-400 hover:text-white rounded hover:bg-gray-700 transition-colors"
              title="More options"
            >
              <svg className="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">
                <circle cx="12" cy="6" r="2" />
                <circle cx="12" cy="12" r="2" />
                <circle cx="12" cy="18" r="2" />
              </svg>
            </button>

            {showMoreMenu && (
              <>
                <div
                  className="fixed inset-0 z-10"
                  onClick={() => setShowMoreMenu(false)}
                />
                <div className="absolute right-0 bottom-full mb-1 w-48 bg-gray-800 border border-gray-700 rounded-lg shadow-lg z-20 py-1">
                  <button
                    onClick={() => {
                      exportConversation(activeCLI);
                      setShowMoreMenu(false);
                    }}
                    className="w-full px-3 py-1.5 text-xs text-left text-gray-300 hover:bg-gray-700 flex items-center gap-2"
                  >
                    <svg className="w-3 h-3" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                      <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-8l-4-4m0 0L8 8m4-4v12" />
                    </svg>
                    Export Conversation
                  </button>
                  <button
                    onClick={() => {
                      openLogsDir();
                      setShowMoreMenu(false);
                    }}
                    className="w-full px-3 py-1.5 text-xs text-left text-gray-300 hover:bg-gray-700 flex items-center gap-2"
                  >
                    <svg className="w-3 h-3" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                      <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z" />
                    </svg>
                    Open Logs Folder
                  </button>
                </div>
              </>
            )}
          </div>
        </div>
      </div>
    </footer>
  );
}
