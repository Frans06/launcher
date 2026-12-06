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

/** Mirrors `Format` from the `api` crate. */
export type Format = "eat_out" | "order_in"

export const FORMATS: { value: Format; label: string }[] = [
  { value: "eat_out", label: "Eat out" },
  { value: "order_in", label: "Order in" },
]

/** Mirrors `Attendee` from the `api` crate. */
export type Attendee = {
  member_id: string
  name: string
  time_limit_ms: number | null
}

/** Mirrors `Lunch` from the `api` crate. */
export type Lunch = {
  date: string
  format: Format
  departure_time_ms: number
  voting_closes_at_ms: number
  started_by_id: string
  started_by_name: string
  format_locked: boolean
  status: "open" | "closed"
  /** The winning Place once voting closed; `null` while open and for no winner. */
  winner: Place | null
  attendees: Attendee[]
}

/** Mirrors `TodayLunch` from the app's `lunch` module. */
export type TodayLunch = { date: string; lunch: Lunch | null }

/** Mirrors `LunchCommand` from the `api` crate. */
export type LunchCommand =
  | { type: "start_lunch"; format: Format; departure_time_ms: number }
  | { type: "set_format"; format: Format }
  | { type: "join" }
  | { type: "set_time_limit"; time_limit_ms: number | null }
  | { type: "cast_vote"; approved_place_ids: string[] }

/** Mirrors `LunchEvent` from the `api` crate. */
export type LunchEvent =
  | { type: "lunch_started"; lunch: Lunch }
  | { type: "lunch_changed"; lunch: Lunch }
  | { type: "result"; lunch: Lunch }
  | { type: "unknown" }

/** `HH:MM` today, local time, as milliseconds since the Unix epoch. */
export function todayAt(time: string): number {
  const [hours, minutes] = time.split(":").map(Number)
  const date = new Date()
  date.setHours(hours, minutes, 0, 0)
  return date.getTime()
}

/** Milliseconds since the Unix epoch as local `HH:MM`. */
export function clock(millis: number): string {
  return new Date(millis).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  })
}

/** Milliseconds since the Unix epoch as the `HH:MM` value of a time input. */
export function timeInputValue(millis: number): string {
  const date = new Date(millis)
  const pad = (n: number) => String(n).padStart(2, "0")
  return `${pad(date.getHours())}:${pad(date.getMinutes())}`
}

/** Mirrors `Candidate` from the `api` crate. */
export type Candidate = {
  place: Place
  source: "nomination" | "recent_winner"
  flagged_for: { member_id: string; name: string }[]
  approvals: number
}

/** Mirrors `BallotResponse` from the `api` crate. */
export type Ballot = {
  candidates: Candidate[]
  my_approved_place_ids: string[]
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
