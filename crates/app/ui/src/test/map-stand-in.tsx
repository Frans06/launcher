import { useEffect, useRef, useState } from "react"

import type { GoogleMapProps } from "@/components/google-map"

/** The point the stand-in's "click the map" button picks. */
export const CLICKED = { lat: 43.6455, lng: -79.3951 }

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
 * Stands in for the Google map in tests: shows the office, each pin and the picked point
 * as text, and offers buttons that click the map, fail the map load, make the map throw
 * a Google Maps error while it renders, make it throw one when it is removed, and make it
 * throw an error that is not Google's.
 */
export function GoogleMapStandIn({
  office,
  pins,
  picked,
  onPick,
  onError,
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
