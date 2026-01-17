import { useEffect, useRef, useCallback, useState } from "react";
import { Terminal } from "@xterm/xterm";
import {
  createPtySession,
  writeToPty,
  resizePty,
  killPtySession,
  pollPtyData,
} from "../lib/tauri";
import type { CLIType } from "../types";

interface UsePTYOptions {
  terminal: Terminal | null;
  cliType: CLIType;
  workingDir: string | null;
  bypassMode: boolean;
  llmModel?: string;
  onConnect?: (sessionId: string) => void;
  onDisconnect?: () => void;
}

export function usePTY({
  terminal,
  cliType,
  workingDir,
  bypassMode,
  llmModel,
  onConnect,
  onDisconnect,
}: UsePTYOptions) {
  const sessionIdRef = useRef<string | null>(null);
  const pollingRef = useRef<boolean>(false);
  const [isConnected, setIsConnected] = useState(false);

  // Poll for PTY data - more reliable than events
  const startPolling = useCallback((sessionId: string, term: Terminal) => {
    if (pollingRef.current) return;
    pollingRef.current = true;

    const poll = async () => {
      console.log(`[PTY] Starting poll loop for session ${sessionId}`);
      let pollCount = 0;
      while (pollingRef.current && sessionIdRef.current === sessionId) {
        try {
          const data = await pollPtyData(sessionId);
          pollCount++;
          if (data.length > 0) {
            console.log(`[PTY] Poll #${pollCount}: received ${data.length} bytes`);
            term.write(data);
          }
        } catch (error) {
          console.error("[PTY] Poll error:", error);
          pollingRef.current = false;
          setIsConnected(false);
          onDisconnect?.();
          break;
        }
        // Poll every 16ms (roughly 60fps)
        await new Promise(r => setTimeout(r, 16));
      }
      console.log(`[PTY] Poll loop ended for session ${sessionId}`);
    };

    poll();
  }, [onDisconnect]);

  // Initialize PTY session
  const connect = useCallback(async () => {
    if (!terminal) return;

    try {
      console.log(`Creating PTY session for ${cliType}...`);

      const sessionId = await createPtySession(cliType, workingDir, bypassMode, llmModel);
      sessionIdRef.current = sessionId;
      console.log(`Session created: ${sessionId}, starting data polling...`);

      // Start polling for data
      startPolling(sessionId, terminal);

      setIsConnected(true);
      onConnect?.(sessionId);
      console.log(`PTY session ${sessionId} connected`);
    } catch (error) {
      console.error("Failed to create PTY session:", error);
      setIsConnected(false);
      onDisconnect?.();
    }
  }, [terminal, cliType, workingDir, bypassMode, llmModel, onConnect, onDisconnect, startPolling]);

  // Write to PTY
  const write = useCallback(async (data: string) => {
    if (sessionIdRef.current) {
      const encoder = new TextEncoder();
      await writeToPty(sessionIdRef.current, encoder.encode(data));
    }
  }, []);

  // Resize PTY
  const resize = useCallback(async (cols: number, rows: number) => {
    if (sessionIdRef.current) {
      await resizePty(sessionIdRef.current, cols, rows);
    }
  }, []);

  // Disconnect
  const disconnect = useCallback(async () => {
    // Stop polling
    pollingRef.current = false;

    if (sessionIdRef.current) {
      try {
        await killPtySession(sessionIdRef.current);
      } catch (error) {
        console.error("Failed to kill PTY session:", error);
      }
      sessionIdRef.current = null;
    }

    setIsConnected(false);
  }, []);

  // Cleanup on unmount
  useEffect(() => {
    return () => {
      disconnect();
    };
  }, [disconnect]);

  return { connect, disconnect, write, resize, isConnected };
}
