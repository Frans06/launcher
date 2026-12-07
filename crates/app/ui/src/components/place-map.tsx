import { useState } from "react"
import { useQuery } from "@tanstack/react-query"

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

function located(pins: PlaceMapPin[]): MapPin[] {
  return pins.flatMap(({ place, flagged }) =>
    place.location ? [{ place, location: place.location, flagged }] : []
  )
}

/**
 * The Google map with the office and every pin that has a location. Says "Map not
 * available." while the server has no Google Maps settings, cannot be reached, or the map
 * fails to load; the rest of the screen does not depend on it.
 */
export function PlaceMap({ pins, picked, onPick }: Props) {
  const config = useMapConfig()
  const [failed, setFailed] = useState(false)

  if (config.isPending) {
    return <p className="text-sm text-muted-foreground">Loading the map…</p>
  }
  const google = config.data?.google
  if (!google || failed) {
    return <p className="text-sm text-muted-foreground">Map not available.</p>
  }
  return (
    <GoogleMap
      access={google}
      office={config.data?.office ?? null}
      pins={located(pins)}
      picked={picked}
      onPick={onPick}
      onError={() => setFailed(true)}
    />
  )
}
