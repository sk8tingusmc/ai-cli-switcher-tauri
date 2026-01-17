import React, {
  createContext,
  useContext,
  useState,
  useCallback,
  useEffect,
} from "react";
import {
  getAllSessions,
  setActiveCli,
  toggleBypassMode as tauriToggleBypassMode,
  toggleTeamMode as tauriToggleTeamMode,
  selectDirectory,
  addRecentDirectory,
  openLogsDir,
  exportConversation,
  killPtySession,
  setTeamModeFile,
} from "../lib/tauri";
import type { CLIType, Session } from "../types";

interface SessionContextType {
  sessions: Record<string, Session>;
  activeCLI: CLIType;
  setActiveCLI: (cli: CLIType) => void;
  teamModeSupervisor: CLIType | null;
  toggleBypassMode: (cli: CLIType) => Promise<void>;
  toggleTeamMode: (cli: CLIType) => Promise<void>;
  selectProjectDirectory: (cli: CLIType) => Promise<string | null>;
  exportConversation: (cli: CLIType) => Promise<void>;
  openLogsDir: () => Promise<void>;
  resetSession: (cli: CLIType) => Promise<void>;
  updateSession: (cli: CLIType, updates: Partial<Session>) => void;
}

const SessionContext = createContext<SessionContextType | null>(null);

export function SessionProvider({ children }: { children: React.ReactNode }) {
  const [sessions, setSessions] = useState<Record<string, Session>>({});
  const [activeCLI, setActiveCLIState] = useState<CLIType>("claude");
  const [teamModeSupervisor, setTeamModeSupervisor] = useState<CLIType | null>(
    null
  );

  // Load sessions on mount
  useEffect(() => {
    const loadSessions = async () => {
      try {
        const loadedSessions = await getAllSessions();
        setSessions(loadedSessions);
      } catch (error) {
        console.error("Failed to load sessions:", error);
      }
    };
    loadSessions();
  }, []);

  const setActiveCLI = useCallback(async (cli: CLIType) => {
    try {
      await setActiveCli(cli);
      setActiveCLIState(cli);
    } catch (error) {
      console.error("Failed to set active CLI:", error);
    }
  }, []);

  const resetSession = useCallback(async (cli: CLIType) => {
    try {
      const session = sessions[cli];
      if (session?.ptySessionId) {
        await killPtySession(session.ptySessionId);
      }
      setSessions((prev) => ({
        ...prev,
        [cli]: {
          ...prev[cli],
          ptySessionId: null,
          isConnected: false,
        },
      }));
    } catch (error) {
      console.error("Failed to reset session:", error);
    }
  }, [sessions]);

  const toggleBypassMode = useCallback(async (cli: CLIType) => {
    try {
      const newValue = await tauriToggleBypassMode(cli);
      setSessions((prev) => ({
        ...prev,
        [cli]: {
          ...prev[cli],
          bypassMode: newValue,
        },
      }));
      await resetSession(cli); // Restart to apply new bypass flag
    } catch (error) {
      console.error("Failed to toggle bypass mode:", error);
    }
  }, [resetSession]);

  const toggleTeamMode = useCallback(async (cli: CLIType) => {
    try {
      const session = sessions[cli];
      if (!session?.workingDir) {
        console.warn("No working directory set for Team Mode");
        return;
      }
      const supervisor = await tauriToggleTeamMode(cli);
      setTeamModeSupervisor(supervisor as CLIType | null);
      await resetSession(cli); // Restart to pick up instruction file changes
    } catch (error) {
      console.error("Failed to toggle team mode:", error);
    }
  }, [sessions, resetSession]);

  const selectProjectDirectory = useCallback(async (cli: CLIType) => {
    try {
      const dir = await selectDirectory();
      if (!dir) return null;

      // If this CLI was supervisor, disable Team Mode first
      if (teamModeSupervisor === cli) {
        const oldDir = sessions[cli]?.workingDir;
        if (oldDir) {
          await setTeamModeFile(oldDir, false, cli); // Clean up old file
        }
        setTeamModeSupervisor(null);
      }

      await addRecentDirectory(dir);
      setSessions((prev) => ({
        ...prev,
        [cli]: {
          ...prev[cli],
          workingDir: dir,
        },
      }));
      await resetSession(cli); // Restart session in new directory
      return dir;
    } catch (error) {
      console.error("Failed to select directory:", error);
      return null;
    }
  }, [sessions, teamModeSupervisor, resetSession]);

  const handleExportConversation = useCallback(async (cli: CLIType) => {
    try {
      // For now, export a placeholder - in real app would get actual content
      await exportConversation(cli, `# ${cli} Conversation Export\n\nExported at ${new Date().toISOString()}`);
    } catch (error) {
      console.error("Failed to export conversation:", error);
    }
  }, []);

  const handleOpenLogsDir = useCallback(async () => {
    try {
      await openLogsDir();
    } catch (error) {
      console.error("Failed to open logs directory:", error);
    }
  }, []);

  const updateSession = useCallback(
    (cli: CLIType, updates: Partial<Session>) => {
      setSessions((prev) => ({
        ...prev,
        [cli]: {
          ...prev[cli],
          ...updates,
        },
      }));
    },
    []
  );

  return (
    <SessionContext.Provider
      value={{
        sessions,
        activeCLI,
        setActiveCLI,
        teamModeSupervisor,
        toggleBypassMode,
        toggleTeamMode,
        selectProjectDirectory,
        exportConversation: handleExportConversation,
        openLogsDir: handleOpenLogsDir,
        resetSession,
        updateSession,
      }}
    >
      {children}
    </SessionContext.Provider>
  );
}

export function useSession() {
  const context = useContext(SessionContext);
  if (!context) {
    throw new Error("useSession must be used within a SessionProvider");
  }
  return context;
}
