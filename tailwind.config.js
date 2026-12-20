/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  darkMode: "class",
  theme: {
    extend: {
      colors: {
        obsidian: {
          lowest: "#110E08",
          base: "#16130D",
          low: "#1F1B15",
          DEFAULT: "#231F19",
          high: "#2E2923",
          highest: "#39342D",
        },
        gold: {
          DEFAULT: "#F2C36B",
          container: "#D4A853",
          muted: "#DCC399",
          outline: "#4E4637",
        },
        ink: {
          DEFAULT: "#EAE1D7",
          muted: "#D2C5B2",
          dim: "#9B8F7E",
        },
      },
      fontFamily: {
        serif: ['"Libre Baskerville"', "Georgia", "serif"],
        sans: ['"PT Sans"', "system-ui", "sans-serif"],
        mono: ['"Source Code Pro"', "monospace"],
      },
    },
  },
  plugins: [],
};
