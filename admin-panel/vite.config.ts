import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";
export default defineConfig({
  plugins: [tailwindcss()],
  base: "/admin/",
  build: {
    rollupOptions: {
      output: {
        entryFileNames: "app.js",
        assetFileNames: "[name].[hash].[ext]",
      },
    },
  },
});
