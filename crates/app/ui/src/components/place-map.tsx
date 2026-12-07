import { Component, useEffect, useState, type ReactNode } from "react"
import { useQuery, useQueryClient } from "@tanstack/react-query"

import { GoogleMap, type MapPin } from "@/components/google-map"
import { PlaceSearchBox } from "@/components/place-search"
import type { Location, MapConfig, Place } from "@/lib/api"
import type { FoundPlace } from "@/lib/place-search"
import { command, keys } from "@/lib/query"

/** A Place to pin when it has a location; `flagged` gives it the warning colour. */
export type PlaceMapPin = { place: Place; flagged: boolean }

type Props = {
  pins: PlaceMapPin[]
  /** The point a Place form has chosen. */
  picked?: Location | null
  /** Called with the point a click on the map chooses. */
  onPick?: (location: Location) => void
  /**
   * Called with the Place a search finds. With it, a search box sits above the map, and the
   * map pans to each Place found.
   */
  onFound?: (found: FoundPlace) => void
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

/** Whether `error` came from Google's Maps JavaScript API, which loads from maps.googleapis.com. */
function fromGoogleMaps(error: unknown): boolean {
  return (
    error instanceof Error &&
    /https:\/\/maps\.googleapis\.com\//.test(error.stack ?? "")
  )
}

class MapErrorBoundary extends Component<
  { onMapError: () => void; children: ReactNode },
  { error: unknown }
> {
  state = { error: null as unknown }

  static getDerivedStateFromError(error: unknown) {
    return { error }
  }

  componentDidCatch() {
    this.props.onMapError()
    this.setState({ error: null })
  }

  render() {
    const { error } = this.state
    if (error === null) return this.props.children
    if (fromGoogleMaps(error)) return null
    throw error
  }
}

/**
 * Keeps an error that Google's Maps script throws below it from blanking the window:
 * records the map as failed and mounts `children` again, so every PlaceMap says "Map not
 * available.". Google's script can throw while React mounts or removes a map, so this must
 * stay mounted while maps come and go: put it around all screens that show a PlaceMap.
 * Any other error goes on to the boundary above.
 */
export function MapGuard({ children }: { children: ReactNode }) {
  const [, fail] = useMapFailure()
  return <MapErrorBoundary onMapError={fail}>{children}</MapErrorBoundary>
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
 * the rest of the session once the map failed to load, Google refused the key, or Google's
 * script threw; the search box shows only when the map does. Render it only inside a
 * MapGuard.
 */
export function PlaceMap({ pins, picked, onPick, onFound }: Props) {
  const config = useMapConfig()
  const [failed, fail] = useMapFailure()
  const [focus, setFocus] = useState<Location | null>(null)
  const google = config.data?.google
  const office = config.data?.office ?? null
  useAuthFailure(fail, Boolean(google) && !failed)

  if (config.isPending) {
    return <p className="text-sm text-muted-foreground">Loading the map…</p>
  }
  if (!google || failed) return UNAVAILABLE
  return (
    <GoogleMap
      access={google}
      office={office}
      pins={located(pins)}
      picked={picked}
      onPick={onPick}
      onError={fail}
      focus={focus}
      searchBox={
        onFound &&
        ((search) => (
          <PlaceSearchBox
            search={search}
            near={office}
            onFound={(found) => {
              setFocus(found.location)
              onFound(found)
            }}
          />
        ))
      }
    />
  )
}
