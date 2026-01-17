import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import type { CLIType, Session } from "../types";

// PTY Commands
export async function createPtySession(
  cliType: CLIType,
  workingDir: string | null,
  bypassMode: boolean,
  llmModel?: string
): Promise<string> {
  return invoke("create_pty_session", {
    cliType,
    workingDir,
    bypassMode,
    llmModel: llmModel || null,
  });
}

export async function writeToPty(
  sessionId: string,
  data: Uint8Array
): Promise<void> {
  return invoke("write_to_pty", {
    sessionId,
    data: Array.from(data),
  });
}

export async function resizePty(
  sessionId: string,
  cols: number,
  rows: number
): Promise<void> {
  return invoke("resize_pty", {
    sessionId,
    cols,
    rows,
  });
}

export async function killPtySession(sessionId: string): Promise<void> {
  return invoke("kill_pty_session", { sessionId });
}

export async function pollPtyData(sessionId: string): Promise<Uint8Array> {
  const data = await invoke<number[]>("poll_pty_data", { sessionId });
  return new Uint8Array(data);
}

// Session Commands
export async function getAllSessions(): Promise<Record<string, Session>> {
  return invoke("get_all_sessions");
}

export async function getSession(cliType: CLIType): Promise<Session | null> {
  return invoke("get_session", { cliType });
}

export async function updateSession(
  cliType: CLIType,
  updates: {
    bypassMode?: boolean;
    workingDir?: string | null;
    theme?: string | null;
  }
): Promise<void> {
  return invoke("update_session", {
    cliType,
    ...updates,
  });
}

export async function setActiveCli(cliType: CLIType): Promise<void> {
  return invoke("set_active_cli", { cliType });
}

export async function toggleTeamMode(
  cliType: CLIType
): Promise<string | null> {
  return invoke("toggle_team_mode", { cliType });
}

export async function toggleBypassMode(cliType: CLIType): Promise<boolean> {
  return invoke("toggle_bypass_mode", { cliType });
}

export async function setTeamModeFile(workingDir: string, enabled: boolean, cliType: CLIType): Promise<void> {
  return invoke("set_team_mode_file", { workingDir, enabled, cliType });
}

export async function detectTeamModeFromFiles(workingDir: string): Promise<string | null> {
  return invoke("detect_team_mode_from_files", { workingDir });
}

// CLI Commands
export async function getCliStatus(): Promise<
  Record<string, { cli: string; installed: boolean; authStatus: string }>
> {
  return invoke("get_cli_status");
}

export async function checkCliAuth(cliType: CLIType): Promise<{
  cli: string;
  installed: boolean;
  authStatus: string;
}> {
  return invoke("check_cli_auth", { cliType });
}

export async function getRecentDirectories(): Promise<string[]> {
  return invoke("get_recent_directories");
}

export async function addRecentDirectory(directory: string): Promise<void> {
  return invoke("add_recent_directory", { directory });
}

// LLM Commands
export interface Message {
  role: string;
  content: string;
  toolCalls?: unknown[];
  toolCallId?: string;
}

export async function chatWithLlm(
  sessionId: string,
  model: string,
  messages: Message[],
  workspaceRoot?: string
): Promise<void> {
  return invoke("chat_with_llm", {
    sessionId,
    model,
    messages,
    workspaceRoot,
  });
}

export async function chatWithTools(
  sessionId: string,
  model: string,
  messages: Message[],
  workspaceRoot: string,
  maxIterations?: number
): Promise<string> {
  return invoke("chat_with_tools", {
    sessionId,
    model,
    messages,
    workspaceRoot,
    maxIterations,
  });
}

export async function listModels(): Promise<
  Array<{
    name: string;
    size: number;
    modifiedAt: string;
    details?: unknown;
  }>
> {
  return invoke("list_models");
}

export async function pullModel(modelName: string): Promise<void> {
  return invoke("pull_model", { modelName });
}

export async function getOllamaStatus(): Promise<{
  running: boolean;
  modelsAvailable: string[];
  version: string | null;
}> {
  return invoke("get_ollama_status");
}

export async function cancelRequest(requestId: string): Promise<void> {
  return invoke("cancel_request", { requestId });
}

// System Commands
export async function selectDirectory(): Promise<string | null> {
  return invoke("select_directory");
}

export async function openLogsDir(): Promise<void> {
  return invoke("open_logs_dir");
}

export async function clearLogs(): Promise<void> {
  return invoke("clear_logs");
}

export async function exportConversation(
  cliType: CLIType,
  content: string
): Promise<string | null> {
  return invoke("export_conversation", { cliType, content });
}

export async function getSystemInfo(): Promise<{
  platform: string;
  arch: string;
  osVersion: string;
  homeDir: string | null;
  configDir: string | null;
  wslAvailable: boolean;
}> {
  return invoke("get_system_info");
}

// Event Listeners
export async function onPtyData(
  sessionId: string,
  callback: (data: Uint8Array) => void
): Promise<UnlistenFn> {
  return listen<number[]>(`pty-data:${sessionId}`, (event) => {
    callback(new Uint8Array(event.payload));
  });
}

export async function onPtyExit(
  cliType: CLIType,
  callback: () => void
): Promise<UnlistenFn> {
  return listen(`pty-exit:${cliType}`, callback);
}

export interface StreamChunk {
  sessionId: string;
  content: string;
  done: boolean;
  toolCalls?: unknown[];
}

export async function onLlmStream(
  callback: (chunk: StreamChunk) => void
): Promise<UnlistenFn> {
  return listen<StreamChunk>("llm-stream", (event) => {
    callback(event.payload);
  });
}

export async function onLlmToolCall(
  callback: (data: { sessionId: string; toolCall: unknown }) => void
): Promise<UnlistenFn> {
  return listen("llm-tool-call", (event) => {
    callback(event.payload as { sessionId: string; toolCall: unknown });
  });
}

export async function onLlmToolResult(
  callback: (data: { sessionId: string; result: unknown }) => void
): Promise<UnlistenFn> {
  return listen("llm-tool-result", (event) => {
    callback(event.payload as { sessionId: string; result: unknown });
  });
}

export async function onPullProgress(
  callback: (data: { model: string; status: string; progress: number }) => void
): Promise<UnlistenFn> {
  return listen("llm-pull-progress", (event) => {
    callback(
      event.payload as { model: string; status: string; progress: number }
    );
  });
}
