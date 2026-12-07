import type { Location } from "@/lib/api"

/** One suggestion for the text typed so far. */
export type PlaceSuggestion = {
  id: string
  /** The Place name, or the street address for an address. */
  main: string
  /** The rest of the address. */
  secondary: string
}

/** The Place a picked suggestion names. `business` is false for a plain address. */
export type FoundPlace = { name: string; location: Location; business: boolean }

/**
 * A search of Google Places by name or address. Calls between the first `suggest` and a
 * `pick` or `end` make one billing session; the next `suggest` starts a new one.
 */
export type PlaceSearch = {
  /** Suggestions for `text`, nearest `near` first when it is given. Rejects when the search fails. */
  suggest(text: string, near: Location | null): Promise<PlaceSuggestion[]>
  /** The Place `suggestion` names. Ends the session. Rejects when the lookup fails. */
  pick(suggestion: PlaceSuggestion): Promise<FoundPlace>
  /** Ends the session without a pick. */
  end(): void
}
