import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { invoke } from "@tauri-apps/api/core"

import { keys } from "@/lib/query"

/** Mirrors `Member` from the `api` crate. */
export type Member = {
  id: string
  name: string
  email: string
}

/** Mirrors `SessionState` returned by the Rust session commands. */
export type SessionState =
  { status: "signed_out" } | { status: "signed_in"; member: Member }

function message(error: unknown): string {
  return typeof error === "string" ? error : String(error)
}

/**
 * The session, restored from the keychain once. `null` until it has been checked; a
 * failed check counts as signed out.
 */
export function useSessionState(): SessionState | null {
  const { data } = useQuery({
    queryKey: keys.session,
    queryFn: async (): Promise<SessionState> => {
      try {
        return await invoke<SessionState>("session_state")
      } catch {
        return { status: "signed_out" }
      }
    },
    staleTime: Infinity,
    refetchOnWindowFocus: false,
  })
  return data ?? null
}

/** Signs in through Rust. A failure rejects with the message for the sign-in screen. */
export function useSignIn() {
  const client = useQueryClient()
  return useMutation({
    mutationFn: async (credentials: { email: string; password: string }) => {
      try {
        return await invoke<SessionState>("sign_in", credentials)
      } catch (error) {
        throw new Error(message(error), { cause: error })
      }
    },
    onSuccess: (state) => client.setQueryData(keys.session, state),
  })
}

/** Signs out through Rust and drops every query of signed-in data. */
export function useSignOut() {
  const client = useQueryClient()
  return useMutation({
    mutationFn: async () => {
      try {
        return await invoke<SessionState>("sign_out")
      } catch (error) {
        throw new Error(message(error), { cause: error })
      }
    },
    onSuccess: (state) => {
      client.setQueryData(keys.session, state)
      client.removeQueries({ queryKey: keys.data })
    },
  })
}
