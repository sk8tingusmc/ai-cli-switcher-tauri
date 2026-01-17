import { useState, useEffect } from "react";
import { SessionProvider, useSession } from "./contexts/SessionContext";
import { Header } from "./components/Header";
import { Footer } from "./components/Footer";
import { TerminalContainer } from "./components/Terminal";
import { LLMPanel } from "./components/LLMPanel";
import { CommandPalette } from "./components/CommandPalette";
import { CLI_CONFIGS, type CLIType } from "./types";

// CLI order for keyboard shortcuts (Alt+1 through Alt+5)
const CLI_ORDER: CLIType[] = ["claude", "gemini", "codex", "copilot", "llm"];

function AppContent() {
  const { activeCLI, setActiveCLI, sessions, updateSession } = useSession();
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);

  // Get/set selected LLM model
  const selectedModel = sessions.llm?.selectedModel || "";
  const setSelectedModel = (model: string) => {
    updateSession("llm", { selectedModel: model });
  };

  // Global keyboard shortcuts
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      // Ctrl+Shift+P: Command Palette
      if (e.ctrlKey && e.shiftKey && e.key === "P") {
        e.preventDefault();
        setCommandPaletteOpen(true);
        return;
      }

      // Alt+1-5: Switch CLI
      if (e.altKey && e.key >= "1" && e.key <= "5") {
        e.preventDefault();
        const index = parseInt(e.key) - 1;
        const cli = CLI_ORDER[index];
        if (cli) {
          setActiveCLI(cli);
        }
        return;
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [setActiveCLI]);

  // Listen for command palette open event
  useEffect(() => {
    const handleOpenCommandPalette = () => {
      setCommandPaletteOpen(true);
    };
    window.addEventListener("open-command-palette", handleOpenCommandPalette);
    return () =>
      window.removeEventListener("open-command-palette", handleOpenCommandPalette);
  }, []);

  return (
    <div className="flex flex-col h-screen bg-header-bg">
      <Header />

      <main className="flex-1 overflow-hidden">
        {/* CLI terminals */}
        <div className="relative h-full">
          {(Object.keys(CLI_CONFIGS) as CLIType[]).map((cli) => {
            const visible = cli === activeCLI;

            // Use LLMPanel for the LLM tab
            if (cli === "llm") {
              return (
                <div
                  key={cli}
                  className="absolute"
                  style={{
                    top: 0,
                    left: 0,
                    width: "100%",
                    height: "100%",
                    visibility: visible ? "visible" : "hidden",
                    pointerEvents: visible ? "auto" : "none",
                  }}
                >
                  <LLMPanel
                    isVisible={visible}
                    selectedModel={selectedModel}
                    onModelChange={setSelectedModel}
                  />
                </div>
              );
            }

            return (
              <div
                key={cli}
                className="absolute"
                style={{
                  top: 0,
                  left: 0,
                  width: "100%",
                  height: "100%",
                  visibility: visible ? "visible" : "hidden",
                  pointerEvents: visible ? "auto" : "none",
                }}
              >
                <TerminalContainer cliType={cli} isVisible={visible} />
              </div>
            );
          })}
        </div>
      </main>

      <Footer />

      {/* Command Palette */}
      <CommandPalette
        isOpen={commandPaletteOpen}
        onClose={() => setCommandPaletteOpen(false)}
      />
    </div>
  );
}

function App() {
  return (
    <SessionProvider>
      <AppContent />
    </SessionProvider>
  );
}

export default App;
