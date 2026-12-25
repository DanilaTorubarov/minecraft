import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// https://vite.dev/config/
export default defineConfig({
  plugins: [react()],
  build: {
    rolldownOptions: {
      output: {
        // Separate files stay in the browser cache when only the app code changes. All of
        // them load with the page: a window must still open after a new version is deployed.
        codeSplitting: {
          groups: [
            { name: 'vendor', test: /node_modules/, priority: 4 },
            { name: 'minecraft-names', test: /locales\/minecraft(Names|Progress)/, priority: 3 },
            { name: 'locales', test: /src\/lib\/(locales\/|i18n)/, priority: 2 },
            // Lowest priority: a group also takes the shared code its files import.
            { name: 'admin', test: /src\/(pages|components)\/Admin/, priority: 1 },
          ],
        },
      },
    },
  },
})
