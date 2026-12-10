import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

// Port 1440 keeps the dev server clear of the sibling apps (1420, 1430).
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1440,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**", "**/target/**"] },
  },
  test: { environment: "node", include: ["src/**/*.test.ts"] },
});
