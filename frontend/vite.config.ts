// [LAYER: UI]
import path from "node:path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "./src"),
    },
  },
  build: {
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes("node_modules")) {
            if (id.includes("react-router")) return "vendor-router";
            if (id.includes("lucide-react")) return "vendor-icons";
            if (id.includes("react-dom") || id.includes("/react/")) return "vendor-react";
            return "vendor";
          }
          if (
            id.includes("cms-portal-source") ||
            id.includes("cms-app-source") ||
            id.includes("cms-templates")
          ) {
            return "studio-templates";
          }
        },
      },
    },
  },
  server: {
    port: 5173,
    proxy: {
      "/v1": {
        target: process.env.VITE_GALXAI_API_URL || "http://127.0.0.1:8080",
        changeOrigin: true,
      },
    },
  },
});

