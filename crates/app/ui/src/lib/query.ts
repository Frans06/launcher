import {
  MutationCache,
  QueryCache,
  QueryClient,
  type QueryKey,
} from "@tanstack/react-query"
import { invoke } from "@tauri-apps/api/core"

import type { SessionState } from "@/hooks/use-session"
import type { CommandError } from "@/lib/api"

/** Query keys. Every key of signed-in data starts with `"data"`, so sign-out drops it all. */
export const keys = {
  session: ["session"] as QueryKey,
  serverStatus: ["server-status"] as QueryKey,
  data: ["data"] as QueryKey,
  lunch: ["data", "lunch"] as QueryKey,
  ballots: ["data", "ballot"] as QueryKey,
  ballot: (maxWalkMinutes: number | null): QueryKey => [
    "data",
    "ballot",
    maxWalkMinutes,
  ],
  places: ["data", "places"] as QueryKey,
  restrictions: ["data", "restrictions"] as QueryKey,
  myRestrictions: ["data", "my-restrictions"] as QueryKey,
  nominations: ["data", "nominations"] as QueryKey,
  mapConfig: ["data", "map-config"] as QueryKey,
  mapFailed: ["data", "map-failed"] as QueryKey,
}

function asCommandError(error: unknown): CommandError {
  if (typeof error === "object" && error !== null && "message" in error) {
    return error as CommandError
  }
  return { signed_out: false, message: String(error) }
}

/** Calls the Tauri command `name`. Rejects with a `CommandError`. */
export async function command<T>(
  name: string,
  args: Record<string, unknown> = {}
): Promise<T> {
  try {
    return await invoke<T>(name, args)
  } catch (error) {
    throw asCommandError(error)
  }
}

/** The message of a failed command, for an alert. */
export function errorMessage(error: unknown): string {
  return asCommandError(error).message
}

/** Shows the sign-in screen and drops every query of signed-in data. */
export function signedOut(client: QueryClient) {
  client.setQueryData<SessionState>(keys.session, { status: "signed_out" })
  client.removeQueries({ queryKey: keys.data })
}

/**
 * The app's QueryClient. A query or mutation that fails with `signed_out` signs the member
 * out. Commands are local Tauri calls whose errors are final, so nothing retries.
 */
export function createQueryClient(): QueryClient {
  const onError = (error: unknown) => {
    if (asCommandError(error).signed_out) signedOut(client)
  }
  const client: QueryClient = new QueryClient({
    queryCache: new QueryCache({ onError }),
    mutationCache: new MutationCache({ onError }),
    defaultOptions: {
      queries: { retry: false },
      mutations: { retry: false },
    },
  })
  return client
}
