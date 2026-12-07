import App from "@/App"
import { ThemeProvider } from "@/components/theme-provider"

/** The app with its providers. `main.tsx` mounts it; tests render it. */
export function Root() {
  return (
    <ThemeProvider>
      <main data-ui-scroll-container>
        <App />
      </main>
    </ThemeProvider>
  )
}
