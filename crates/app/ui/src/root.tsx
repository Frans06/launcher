import { useState } from "react"
import { QueryClientProvider } from "@tanstack/react-query"

import App from "@/App"
import { ThemeProvider } from "@/components/theme-provider"
import { createQueryClient } from "@/lib/query"

/** The whole window: providers around the App. `main.tsx` mounts it; tests render it. */
export function Root() {
  const [client] = useState(createQueryClient)
  return (
    <QueryClientProvider client={client}>
      <ThemeProvider>
        <main data-ui-scroll-container>
          <App />
        </main>
      </ThemeProvider>
    </QueryClientProvider>
  )
}
