import { useState } from "react"

import type { GoogleMapProps } from "@/components/google-map"

/** The point the stand-in's "click the map" button picks. */
export const CLICKED = { lat: 43.6455, lng: -79.3951 }

/**
 * Stands in for the Google map in tests: shows the office, each pin and the picked point
 * as text, and offers buttons that click the map, fail the map load, and make the map
 * throw while it renders, as Google's script does after it rejects a key.
 */
export function GoogleMapStandIn({
  office,
  pins,
  picked,
  onPick,
  onError,
}: GoogleMapProps) {
  const [broken, setBroken] = useState(false)
  if (broken) throw new Error("the map threw while rendering")
  return (
    <div aria-label="Map stand-in">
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
      <button type="button" onClick={() => setBroken(true)}>
        Break the map
      </button>
    </div>
  )
}
