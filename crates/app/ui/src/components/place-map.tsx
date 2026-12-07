import { Component, useEffect, type ReactNode } from "react"
import { useQuery, useQueryClient } from "@tanstack/react-query"

import { GoogleMap, type MapPin } from "@/components/google-map"
import type { Location, MapConfig, Place } from "@/lib/api"
import { command, keys } from "@/lib/query"

/** A Place to pin when it has a location; `flagged` gives it the warning colour. */
export type PlaceMapPin = { place: Place; flagged: boolean }

type Props = {
  pins: PlaceMapPin[]
  /** The point a Place form has chosen. */
  picked?: Location | null
  /** Called with the point a click on the map chooses. */
  onPick?: (location: Location) => void
}

/** The server's map settings. They change only when an admin changes the Worker. */
export function useMapConfig() {
  return useQuery({
    queryKey: keys.mapConfig,
    queryFn: () => command<MapConfig>("map_config"),
    staleTime: Infinity,
  })
}

/**
 * Whether the Google map failed in this signed-in session, and a function that records a
 * failure. A failed map is not mounted again until sign-out drops the record, because
 * Google's script throws on every later mount once it rejected the key.
 */
function useMapFailure(): [boolean, () => void] {
  const client = useQueryClient()
  const failed = useQuery({
    queryKey: keys.mapFailed,
    queryFn: () => false,
    initialData: false,
    staleTime: Infinity,
    gcTime: Infinity,
  }).data
  return [failed, () => client.setQueryData(keys.mapFailed, true)]
}

type GoogleWindow = Window & { gm_authFailure?: () => void }

/** Calls `onFail` when Google refuses the key; Google reports that through `gm_authFailure`. */
function useAuthFailure(onFail: () => void, active: boolean) {
  useEffect(() => {
    if (!active) return
    const google = window as GoogleWindow
    const handler = () => onFail()
    google.gm_authFailure = handler
    return () => {
      if (google.gm_authFailure === handler) delete google.gm_authFailure
    }
  }, [onFail, active])
}

/**
 * Renders nothing once a child throws while rendering, and calls `onError`; the caller
 * then shows its own fallback.
 */
class MapBoundary extends Component<
  { onError: () => void; children: ReactNode },
  { failed: boolean }
> {
  state = { failed: false }

  static getDerivedStateFromError() {
    return { failed: true }
  }

  componentDidCatch() {
    this.props.onError()
  }

  render() {
    return this.state.failed ? null : this.props.children
  }
}

function located(pins: PlaceMapPin[]): MapPin[] {
  return pins.flatMap(({ place, flagged }) =>
    place.location ? [{ place, location: place.location, flagged }] : []
  )
}

const UNAVAILABLE = (
  <p className="text-sm text-muted-foreground">Map not available.</p>
)

/**
 * The Google map with the office and every pin that has a location. Says "Map not
 * available." while the server has no Google Maps settings or cannot be reached, and for
 * the rest of the session once the map failed to load, Google refused the key, or the map
 * threw; the rest of the screen does not depend on it.
 */
export function PlaceMap({ pins, picked, onPick }: Props) {
  const config = useMapConfig()
  const [failed, fail] = useMapFailure()
  const google = config.data?.google
  useAuthFailure(fail, Boolean(google) && !failed)

  if (config.isPending) {
    return <p className="text-sm text-muted-foreground">Loading the map…</p>
  }
  if (!google || failed) return UNAVAILABLE
  return (
    <MapBoundary onError={fail}>
      <GoogleMap
        access={google}
        office={config.data?.office ?? null}
        pins={located(pins)}
        picked={picked}
        onPick={onPick}
        onError={fail}
      />
    </MapBoundary>
  )
}
