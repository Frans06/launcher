import { useEffect, useRef, useState } from "react"

import type { GoogleMapProps } from "@/components/google-map"
import type { Location } from "@/lib/api"
import type {
  FoundPlace,
  PlaceSearch,
  PlaceSuggestion,
} from "@/lib/place-search"

/** The point the stand-in's "click the map" button picks. */
export const CLICKED = { lat: 43.6455, lng: -79.3951 }

/** A business the search stand-in finds, and where it is. */
export const BANH_MI: PlaceSuggestion = {
  id: "g-banh-mi",
  main: "Banh Mi Boys",
  secondary: "392 Queen St W, Toronto, ON",
}
export const BANH_MI_SPOT = { lat: 43.6487, lng: -79.3966 }

/** A plain address the search stand-in finds, and where it is. */
export const ADDRESS: PlaceSuggestion = {
  id: "g-address",
  main: "100 Spadina Ave",
  secondary: "Toronto, ON",
}
export const ADDRESS_SPOT = { lat: 43.6471, lng: -79.3953 }

const FOUND: Record<string, FoundPlace> = {
  [BANH_MI.id]: {
    name: "Banh Mi Boys",
    location: BANH_MI_SPOT,
    business: true,
  },
  [ADDRESS.id]: {
    name: "100 Spadina Ave",
    location: ADDRESS_SPOT,
    business: false,
  },
}

/**
 * The PlaceSearch the stand-in map hands its search box. It records each `suggest` call and
 * each ended session. `answer` gives the suggestions for a text (by default BANH_MI and
 * ADDRESS at once); `pickFails` makes `pick` reject.
 */
export const searchStandIn: PlaceSearch & {
  calls: { text: string; near: Location | null }[]
  ended: number
  answer: (text: string) => Promise<PlaceSuggestion[]>
  pickFails: boolean
  reset: () => void
} = {
  calls: [],
  ended: 0,
  answer: async () => [BANH_MI, ADDRESS],
  pickFails: false,
  suggest(text, near) {
    this.calls.push({ text, near })
    return this.answer(text)
  },
  async pick(suggestion) {
    this.ended += 1
    if (this.pickFails) throw new Error("the lookup failed")
    return FOUND[suggestion.id]
  },
  end() {
    this.ended += 1
  },
  reset() {
    this.calls = []
    this.ended = 0
    this.answer = async () => [BANH_MI, ADDRESS]
    this.pickFails = false
  },
}

/** An error as Google's Maps script throws it: its stack names Google's script host. */
export function googleMapsError(): Error {
  const error = new Error(
    "Cannot read properties of undefined (reading 'getRootNode')"
  )
  error.stack = `TypeError: ${error.message}
    at set map (https://maps.googleapis.com/maps-api-v3/api/js/61/1/main.js:1:1)`
  return error
}

/**
 * Stands in for the Google map in tests: renders the search box with `searchStandIn`, and
 * shows the point it panned to, the office, each pin and the picked point as text. It offers
 * buttons that click the map, fail the map load, make the map throw a Google Maps error
 * while it renders, make it throw one when it is removed, and make it throw an error that
 * is not Google's.
 */
export function GoogleMapStandIn({
  office,
  pins,
  picked,
  onPick,
  onError,
  searchBox,
  focus,
}: GoogleMapProps) {
  const [broken, setBroken] = useState<Error | null>(null)
  const breakOnRemoval = useRef(false)
  useEffect(
    () => () => {
      if (breakOnRemoval.current) throw googleMapsError()
    },
    []
  )
  if (broken) throw broken
  return (
    <div aria-label="Map stand-in">
      {searchBox?.(searchStandIn)}
      {focus && (
        <p>
          Panned to {focus.lat}, {focus.lng}
        </p>
      )}
      {office && (
        <p>
          Office at {office.lat}, {office.lng}
        </p>
      )}
      {pins.map((pin) => (
        <p key={pin.place.id}>
          Pin {pin.place.name}
          {pin.flagged ? " (flagged)" : ""} at {pin.location.lat},{" "}
          {pin.location.lng}
        </p>
      ))}
      {picked && (
        <p>
          Picked {picked.lat}, {picked.lng}
        </p>
      )}
      {onPick && (
        <button type="button" onClick={() => onPick(CLICKED)}>
          Click the map
        </button>
      )}
      <button type="button" onClick={onError}>
        Fail the map load
      </button>
      <button type="button" onClick={() => setBroken(googleMapsError())}>
        Break the map
      </button>
      <button type="button" onClick={() => (breakOnRemoval.current = true)}>
        Break the map on removal
      </button>
      <button
        type="button"
        onClick={() => setBroken(new Error("an error that is not Google's"))}
      >
        Throw an app error
      </button>
    </div>
  )
}
