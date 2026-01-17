import { useEffect, useRef, useState, useCallback } from "react";
import { Terminal as XTerminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { SearchAddon } from "@xterm/addon-search";
import "@xterm/xterm/css/xterm.css";

import { usePTY } from "../hooks/usePTY";
import { useSession } from "../contexts/SessionContext";
import { CLI_CONFIGS, TERMINAL_THEMES, type CLIType } from "../types";

interface TerminalProps {
  cliType: CLIType;
  isVisible: boolean;
  llmModel?: string;
}

export function Terminal({ cliType, isVisible, llmModel }: TerminalProps) {
  const terminalRef = useRef<HTMLDivElement>(null);
  const [terminal, setTerminal] = useState<XTerminal | null>(null);
  const fitAddonRef = useRef<FitAddon | null>(null);
  const { sessions, updateSession } = useSession();

  // Track previous values to detect changes
  const prevSettingsRef = useRef<{
    workingDir: string | null;
    bypassMode: boolean;
    llmModel: string | undefined;
  } | null>(null);

  const session = sessions[cliType];
  const config = CLI_CONFIGS[cliType];

  const handleConnect = useCallback(
    (sessionId: string) => {
      updateSession(cliType, {
        ptySessionId: sessionId,
        isConnected: true,
      });
    },
    [cliType, updateSession]
  );

  const handleDisconnect = useCallback(() => {
    updateSession(cliType, {
      ptySessionId: null,
      isConnected: false,
    });
  }, [cliType, updateSession]);

  const { connect, disconnect, write, resize, isConnected } = usePTY({
    terminal,
    cliType,
    workingDir: session?.workingDir ?? null,
    bypassMode: session?.bypassMode ?? false,
    llmModel: cliType === "llm" ? llmModel : undefined,
    onConnect: handleConnect,
    onDisconnect: handleDisconnect,
  });

  // Initialize terminal
  useEffect(() => {
    if (!terminalRef.current) return;

    const theme = TERMINAL_THEMES[cliType];

    const term = new XTerminal({
      cursorBlink: true,
      fontSize: 14,
      fontFamily: 'Menlo, Monaco, "Courier New", monospace',
      theme,
      allowTransparency: true,
      scrollback: 10000,
    });

    const fitAddon = new FitAddon();
    const searchAddon = new SearchAddon();
    const webLinksAddon = new WebLinksAddon();

    term.loadAddon(fitAddon);
    term.loadAddon(searchAddon);
    term.loadAddon(webLinksAddon);

    term.open(terminalRef.current);
    fitAddon.fit();

    fitAddonRef.current = fitAddon;
    setTerminal(term);

    // Handle terminal input
    term.onData((data) => {
      write(data);
    });

    // Handle resize
    const resizeObserver = new ResizeObserver(() => {
      if (isVisible) {
        fitAddon.fit();
        resize(term.cols, term.rows);
      }
    });
    resizeObserver.observe(terminalRef.current);

    return () => {
      resizeObserver.disconnect();
      term.dispose();
    };
  }, [cliType]);

  // Connect to PTY when terminal is ready and visible
  useEffect(() => {
    if (terminal && isVisible && !isConnected) {
      // Clear terminal before connecting
      terminal.clear();
      connect();
    }
  }, [terminal, isVisible, isConnected, connect]);

  // Detect settings changes and reconnect
  useEffect(() => {
    if (!terminal || !isVisible) return;

    const currentSettings = {
      workingDir: session?.workingDir ?? null,
      bypassMode: session?.bypassMode ?? false,
      llmModel: llmModel,
    };

    // Skip on first render
    if (prevSettingsRef.current === null) {
      prevSettingsRef.current = currentSettings;
      return;
    }

    // Check if settings changed
    const settingsChanged =
      prevSettingsRef.current.workingDir !== currentSettings.workingDir ||
      prevSettingsRef.current.bypassMode !== currentSettings.bypassMode ||
      (cliType === "llm" && prevSettingsRef.current.llmModel !== currentSettings.llmModel);

    if (settingsChanged && isConnected) {
      console.log(`[Terminal] Settings changed for ${cliType}, reconnecting...`);
      prevSettingsRef.current = currentSettings;

      // Disconnect, clear, and reconnect
      disconnect().then(() => {
        terminal.clear();
        terminal.writeln(`\r\n\x1b[33m--- Restarting ${config.name} with new settings ---\x1b[0m\r\n`);
        // Small delay before reconnecting
        setTimeout(() => {
          connect();
        }, 500);
      });
    }
  }, [session?.workingDir, session?.bypassMode, llmModel, terminal, isVisible, isConnected, disconnect, connect, cliType, config.name]);

  // Watch for external reset (session.isConnected set to false by resetSession)
  useEffect(() => {
    // If session says disconnected but we think we're connected, reconnect
    if (terminal && isVisible && session && !session.isConnected && isConnected) {
      console.log(`[Terminal] External reset detected for ${cliType}`);
      disconnect().then(() => {
        terminal.clear();
        terminal.writeln(`\r\n\x1b[33m--- Restarting ${config.name} ---\x1b[0m\r\n`);
        setTimeout(() => {
          connect();
        }, 500);
      });
    }
  }, [session?.isConnected]);

  // Fit terminal when visibility changes
  useEffect(() => {
    if (isVisible && fitAddonRef.current && terminal) {
      setTimeout(() => {
        fitAddonRef.current?.fit();
        resize(terminal.cols, terminal.rows);
        terminal.focus();
      }, 100);
    }
  }, [isVisible, terminal, resize]);

  return (
    <div
      className="h-full w-full"
      style={{
        backgroundColor: TERMINAL_THEMES[cliType].background,
      }}
    >
      <div ref={terminalRef} className="h-full w-full" />

      {/* Loading overlay */}
      {!isConnected && (
        <div className="absolute inset-0 flex items-center justify-center bg-black/50">
          <div className="text-center">
            <div
              className="w-8 h-8 border-2 border-t-transparent rounded-full animate-spin mx-auto mb-2"
              style={{ borderColor: config.color }}
            />
            <p className="text-gray-300">Connecting to {config.name}...</p>
          </div>
        </div>
      )}
    </div>
  );
}

export function TerminalContainer({
  cliType,
  isVisible,
  llmModel,
}: {
  cliType: CLIType;
  isVisible: boolean;
  llmModel?: string;
}) {
  return (
    <div className="h-full w-full relative">
      <Terminal cliType={cliType} isVisible={isVisible} llmModel={llmModel} />
    </div>
  );
}
