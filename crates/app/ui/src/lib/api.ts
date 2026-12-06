import { invoke } from "@tauri-apps/api/core"

/** Mirrors `Restriction` from the `api` crate. */
export type Restriction = { id: string; name: string }

/** Mirrors `Service` from the `api` crate. */
export type Service = "dine_in" | "takeaway" | "delivery"

export const SERVICES: { value: Service; label: string }[] = [
  { value: "dine_in", label: "Dine-in" },
  { value: "takeaway", label: "Takeaway" },
  { value: "delivery", label: "Delivery" },
]

/** Mirrors `Place` from the `api` crate. */
export type Place = {
  id: string
  name: string
  walk_minutes: number
  services: Service[]
  served_restriction_ids: string[]
}

/** Mirrors `PlaceInput` from the `api` crate. */
export type PlaceInput = Omit<Place, "id">

/** Mirrors `Nomination` from the `api` crate. */
export type Nomination = {
  id: string
  place_id: string
  place_name: string
  nominator_id: string
  nominator_name: string
}

/** Mirrors `MemberRestrictions` from the `api` crate. */
export type MemberRestrictions = { restriction_ids: string[] }

/** Mirrors `CommandError` from the app's `places` module. */
export type CommandError = { signed_out: boolean; message: string }

/** Longest Walk time a Place may have, in minutes. Mirrors `Place::MAX_WALK_MINUTES`. */
export const MAX_WALK_MINUTES = 120

function asCommandError(error: unknown): CommandError {
  if (typeof error === "object" && error !== null && "message" in error) {
    return error as CommandError
  }
  return { signed_out: false, message: String(error) }
}

/**
 * Calls a Tauri command. Rejects with a `CommandError`; `onSignedOut` runs first when the
 * session is gone.
 */
export async function command<T>(
  name: string,
  args: Record<string, unknown>,
  onSignedOut: () => void
): Promise<T> {
  try {
    return await invoke<T>(name, args)
  } catch (error) {
    const failure = asCommandError(error)
    if (failure.signed_out) onSignedOut()
    throw failure
  }
}

export function errorMessage(error: unknown): string {
  return asCommandError(error).message
}

export function byName<T extends { name: string }>(a: T, b: T): number {
  return a.name.localeCompare(b.name, undefined, { sensitivity: "base" })
}
