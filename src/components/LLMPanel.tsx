import { useEffect, useState, useCallback } from "react";
import { listModels, getOllamaStatus, pullModel, onPullProgress } from "../lib/tauri";
import { TerminalContainer } from "./Terminal";

interface Model {
  name: string;
  size: number;
  modifiedAt: string;
}

interface OllamaStatus {
  running: boolean;
  modelsAvailable: string[];
  version: string | null;
}

// Recommended models by VRAM tier
const RECOMMENDED_MODELS = [
  { name: "llama3.2:3b", vram: 4, description: "Fast, good for 4GB+ VRAM" },
  { name: "llama3.2:latest", vram: 8, description: "Balanced, good for 8GB+ VRAM" },
  { name: "qwen2.5-coder:7b", vram: 8, description: "Coding focused, 8GB+ VRAM" },
  { name: "deepseek-coder-v2:16b", vram: 16, description: "Advanced coding, 16GB+ VRAM" },
  { name: "qwen2.5-coder:32b", vram: 24, description: "Best coding, 24GB+ VRAM" },
];

interface LLMPanelProps {
  isVisible: boolean;
  selectedModel: string;
  onModelChange: (model: string) => void;
}

export function LLMPanel({ isVisible, selectedModel, onModelChange }: LLMPanelProps) {
  const [models, setModels] = useState<Model[]>([]);
  const [status, setStatus] = useState<OllamaStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [pulling, setPulling] = useState<string | null>(null);
  const [pullProgress, setPullProgress] = useState(0);
  const [showModelDropdown, setShowModelDropdown] = useState(false);
  const [showInstallDropdown, setShowInstallDropdown] = useState(false);

  // Load Ollama status and models
  const loadData = useCallback(async () => {
    try {
      setLoading(true);
      const [statusResult, modelsResult] = await Promise.all([
        getOllamaStatus(),
        listModels(),
      ]);
      setStatus(statusResult);
      setModels(modelsResult as Model[]);

      // Auto-select first model if none selected
      if (!selectedModel && modelsResult.length > 0) {
        onModelChange((modelsResult[0] as Model).name);
      }
    } catch (error) {
      console.error("Failed to load Ollama data:", error);
    } finally {
      setLoading(false);
    }
  }, [selectedModel, onModelChange]);

  useEffect(() => {
    if (isVisible) {
      loadData();
    }
  }, [isVisible, loadData]);

  // Listen for pull progress
  useEffect(() => {
    let unlisten: (() => void) | null = null;

    onPullProgress((data) => {
      if (data.model === pulling) {
        setPullProgress(data.progress);
        if (data.progress >= 100 || data.status === "success") {
          setPulling(null);
          setPullProgress(0);
          loadData(); // Reload models
        }
      }
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      if (unlisten) unlisten();
    };
  }, [pulling, loadData]);

  const handlePullModel = async (modelName: string) => {
    try {
      setPulling(modelName);
      setPullProgress(0);
      setShowInstallDropdown(false);
      await pullModel(modelName);
    } catch (error) {
      console.error("Failed to pull model:", error);
      setPulling(null);
    }
  };

  const formatSize = (bytes: number) => {
    const gb = bytes / (1024 * 1024 * 1024);
    return `${gb.toFixed(1)} GB`;
  };

  if (!isVisible) return null;

  return (
    <div className="h-full flex flex-col">
      {/* LLM Header */}
      <div className="bg-gray-800 border-b border-gray-700 px-4 py-2 flex items-center justify-between">
        <div className="flex items-center gap-4">
          {/* Ollama Status */}
          <div className="flex items-center gap-2 text-sm">
            <span
              className={`w-2 h-2 rounded-full ${
                status?.running ? "bg-green-500" : "bg-red-500"
              }`}
            />
            <span className="text-gray-400">
              Ollama {status?.running ? "Running" : "Not Running"}
              {status?.version && ` (${status.version})`}
            </span>
          </div>

          {/* Model Selector */}
          <div className="relative">
            <button
              onClick={() => setShowModelDropdown(!showModelDropdown)}
              className="flex items-center gap-2 px-3 py-1.5 bg-gray-700 hover:bg-gray-600 rounded text-sm text-white transition-colors"
              disabled={loading || models.length === 0}
            >
              <svg className="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M9 3v2m6-2v2M9 19v2m6-2v2M5 9H3m2 6H3m18-6h-2m2 6h-2M7 19h10a2 2 0 002-2V7a2 2 0 00-2-2H7a2 2 0 00-2 2v10a2 2 0 002 2zM9 9h6v6H9V9z" />
              </svg>
              {selectedModel || "Select Model"}
              <svg className="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M19 9l-7 7-7-7" />
              </svg>
            </button>

            {showModelDropdown && (
              <>
                <div className="fixed inset-0 z-10" onClick={() => setShowModelDropdown(false)} />
                <div className="absolute top-full left-0 mt-1 w-64 bg-gray-800 border border-gray-700 rounded-lg shadow-lg z-20 py-1 max-h-64 overflow-y-auto">
                  {models.map((model) => (
                    <button
                      key={model.name}
                      onClick={() => {
                        onModelChange(model.name);
                        setShowModelDropdown(false);
                      }}
                      className={`w-full px-3 py-2 text-left hover:bg-gray-700 flex items-center justify-between ${
                        model.name === selectedModel ? "bg-gray-700 text-white" : "text-gray-300"
                      }`}
                    >
                      <span className="text-sm">{model.name}</span>
                      <span className="text-xs text-gray-500">{formatSize(model.size)}</span>
                    </button>
                  ))}
                  {models.length === 0 && (
                    <div className="px-3 py-2 text-sm text-gray-500">No models installed</div>
                  )}
                </div>
              </>
            )}
          </div>

          {/* Install Model Button */}
          <div className="relative">
            <button
              onClick={() => setShowInstallDropdown(!showInstallDropdown)}
              className="flex items-center gap-1 px-3 py-1.5 bg-purple-600 hover:bg-purple-500 rounded text-sm text-white transition-colors"
              disabled={!!pulling}
            >
              {pulling ? (
                <>
                  <svg className="w-4 h-4 animate-spin" fill="none" viewBox="0 0 24 24">
                    <circle className="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" strokeWidth="4" />
                    <path className="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z" />
                  </svg>
                  <span>Installing... {pullProgress.toFixed(0)}%</span>
                </>
              ) : (
                <>
                  <svg className="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                    <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-4l-4 4m0 0l-4-4m4 4V4" />
                  </svg>
                  <span>Install Model</span>
                </>
              )}
            </button>

            {showInstallDropdown && !pulling && (
              <>
                <div className="fixed inset-0 z-10" onClick={() => setShowInstallDropdown(false)} />
                <div className="absolute top-full left-0 mt-1 w-80 bg-gray-800 border border-gray-700 rounded-lg shadow-lg z-20 py-1">
                  <div className="px-3 py-2 text-xs text-gray-500 border-b border-gray-700">
                    Recommended Models
                  </div>
                  {RECOMMENDED_MODELS.map((model) => {
                    const isInstalled = models.some((m) => m.name.startsWith(model.name.split(":")[0]));
                    return (
                      <button
                        key={model.name}
                        onClick={() => handlePullModel(model.name)}
                        disabled={isInstalled}
                        className={`w-full px-3 py-2 text-left hover:bg-gray-700 ${
                          isInstalled ? "opacity-50 cursor-not-allowed" : ""
                        }`}
                      >
                        <div className="flex items-center justify-between">
                          <span className="text-sm text-white">{model.name}</span>
                          <span className="text-xs text-gray-500">{model.vram}GB+ VRAM</span>
                        </div>
                        <div className="text-xs text-gray-500">{model.description}</div>
                        {isInstalled && (
                          <span className="text-xs text-green-500">Installed</span>
                        )}
                      </button>
                    );
                  })}
                </div>
              </>
            )}
          </div>
        </div>

        {/* Refresh Button */}
        <button
          onClick={loadData}
          className="p-1.5 text-gray-400 hover:text-white hover:bg-gray-700 rounded transition-colors"
          title="Refresh"
        >
          <svg className="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
            <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
          </svg>
        </button>
      </div>

      {/* Terminal Area */}
      <div className="flex-1 relative">
        {!status?.running ? (
          <div className="absolute inset-0 flex items-center justify-center bg-gray-900">
            <div className="text-center">
              <svg className="w-16 h-16 mx-auto mb-4 text-gray-600" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={1} d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
              </svg>
              <h3 className="text-lg text-gray-400 mb-2">Ollama Not Running</h3>
              <p className="text-sm text-gray-500 mb-4">Start Ollama to use local LLMs</p>
              <code className="text-xs bg-gray-800 px-3 py-1 rounded text-gray-400">
                ollama serve
              </code>
            </div>
          </div>
        ) : models.length === 0 ? (
          <div className="absolute inset-0 flex items-center justify-center bg-gray-900">
            <div className="text-center">
              <svg className="w-16 h-16 mx-auto mb-4 text-gray-600" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={1} d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-4l-4 4m0 0l-4-4m4 4V4" />
              </svg>
              <h3 className="text-lg text-gray-400 mb-2">No Models Installed</h3>
              <p className="text-sm text-gray-500 mb-4">Install a model to get started</p>
            </div>
          </div>
        ) : (
          <TerminalContainer cliType="llm" isVisible={isVisible} llmModel={selectedModel} />
        )}
      </div>
    </div>
  );
}
