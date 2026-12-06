import { useCallback, useEffect, useState } from "react"
import { invoke } from "@tauri-apps/api/core"

/** Mirrors `Member` from the `api` crate. */
export type Member = {
  id: string
  name: string
  email: string
}

/** Mirrors `SessionState` returned by the Rust session commands. */
export type SessionState =
  { status: "signed_out" } | { status: "signed_in"; member: Member }

export type Session = {
  /** `null` until the stored session has been checked. */
  state: SessionState | null
  /** Resolves to an error message for the sign-in screen, or `null` once signed in. */
  signIn: (email: string, password: string) => Promise<string | null>
  /** Resolves to an error message, or `null` once signed out. */
  signOut: () => Promise<string | null>
  /** Shows the sign-in screen after a command found the session gone. */
  signedOut: () => void
}

function message(error: unknown): string {
  return typeof error === "string" ? error : String(error)
}

/** Restores the session from the keychain once, and signs in and out through Rust. */
export function useSession(): Session {
  const [state, setState] = useState<SessionState | null>(null)

  useEffect(() => {
    let active = true
    invoke<SessionState>("session_state")
      .then((restored) => {
        if (active) setState(restored)
      })
      .catch(() => {
        if (active) setState({ status: "signed_out" })
      })
    return () => {
      active = false
    }
  }, [])

  const signIn = useCallback(async (email: string, password: string) => {
    try {
      setState(await invoke<SessionState>("sign_in", { email, password }))
      return null
    } catch (error) {
      return message(error)
    }
  }, [])

  const signOut = useCallback(async () => {
    try {
      setState(await invoke<SessionState>("sign_out"))
      return null
    } catch (error) {
      return message(error)
    }
  }, [])

  const signedOut = useCallback(() => setState({ status: "signed_out" }), [])

  return { state, signIn, signOut, signedOut }
}
