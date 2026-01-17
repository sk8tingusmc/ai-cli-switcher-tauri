/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        "header-bg": "#1a1a2e",
        "sidebar-bg": "#16213e",
        "terminal-bg": "#0f0f23",
        claude: {
          DEFAULT: "#D97706",
          dark: "#92400E",
          light: "#F59E0B",
        },
        gemini: {
          DEFAULT: "#4285F4",
          dark: "#1A73E8",
          light: "#8AB4F8",
        },
        codex: {
          DEFAULT: "#10A37F",
          dark: "#059669",
          light: "#34D399",
        },
        copilot: {
          DEFAULT: "#6E40C9",
          dark: "#553098",
          light: "#8B5CF6",
        },
        llm: {
          DEFAULT: "#F472B6",
          dark: "#DB2777",
          light: "#F9A8D4",
        },
      },
    },
  },
  plugins: [],
};
