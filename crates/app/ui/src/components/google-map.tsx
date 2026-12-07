import { useEffect, useMemo, useState, type ReactNode } from "react"
import {
  AdvancedMarker,
  APIProvider,
  InfoWindow,
  Map,
  Pin,
  useMap,
  useMapsLibrary,
  type MapMouseEvent,
} from "@vis.gl/react-google-maps"

import { SERVICES, type Location, type Place } from "@/lib/api"
import type { PlaceSearch, PlaceSuggestion } from "@/lib/place-search"

/** A Place with a location, as a pin; `flagged` gives it the warning colour. */
export type MapPin = { place: Place; location: Location; flagged: boolean }

export type GoogleMapProps = {
  access: { api_key: string; map_id: string }
  office: Location | null
  pins: MapPin[]
  /** The point a Place form has chosen, shown as its own pin. */
  picked?: Location | null
  /** Called with the point a click on the map chooses; without it a click only closes pin details. */
  onPick?: (location: Location) => void
  /** Called when the Maps JavaScript API cannot load. */
  onError: () => void
  /** Renders a search box above the map with a Google Places search; none without it. */
  searchBox?: (search: PlaceSearch) => ReactNode
  /** A point the map pans to each time it changes. */
  focus?: Location | null
}

const OFFICE_COLOUR = "#2563eb"
const PLACE_COLOUR = "#dc2626"
const FLAGGED_COLOUR = "#f59e0b"
const PICKED_COLOUR = "#16a34a"
const ZOOM = 15
/** The whole world, for a map with nothing to centre on. */
const WORLD = { center: { lat: 20, lng: 0 }, zoom: 2 }
/** Suggestions within this distance of the office come first: walking range for lunch. */
const BIAS_RADIUS_METRES = 2000

/**
 * A PlaceSearch over the Places library. It keeps the session token and every prediction of
 * the session, so `pick` can look up the Place of any suggestion the session listed. A pick
 * or `end` starts a new session.
 */
function googlePlaceSearch(places: google.maps.PlacesLibrary): PlaceSearch {
  let token: google.maps.places.AutocompleteSessionToken | null = null
  let predictions: Record<string, google.maps.places.PlacePrediction> = {}
  return {
    async suggest(text, near) {
      token ??= new places.AutocompleteSessionToken()
      const { suggestions } =
        await places.AutocompleteSuggestion.fetchAutocompleteSuggestions({
          input: text,
          sessionToken: token,
          ...(near && {
            locationBias: { center: near, radius: BIAS_RADIUS_METRES },
          }),
        })
      return suggestions.flatMap(({ placePrediction }): PlaceSuggestion[] => {
        if (!placePrediction) return []
        predictions[placePrediction.placeId] = placePrediction
        return [
          {
            id: placePrediction.placeId,
            main: placePrediction.mainText?.text ?? placePrediction.text.text,
            secondary: placePrediction.secondaryText?.text ?? "",
          },
        ]
      })
    },
    async pick(suggestion) {
      const prediction = predictions[suggestion.id]
      token = null
      predictions = {}
      if (!prediction) throw new Error("no such suggestion")
      const place = prediction.toPlace()
      await place.fetchFields({ fields: ["displayName", "location"] })
      if (!place.location) throw new Error("the Place has no location")
      return {
        name: place.displayName ?? suggestion.main,
        location: { lat: place.location.lat(), lng: place.location.lng() },
        business: prediction.types.includes("establishment"),
      }
    },
    end() {
      token = null
      predictions = {}
    },
  }
}

/** Renders `searchBox` with a Google Places search once the Places library has loaded. */
function SearchSlot({
  searchBox,
}: {
  searchBox: (search: PlaceSearch) => ReactNode
}) {
  const places = useMapsLibrary("places")
  const search = useMemo(() => places && googlePlaceSearch(places), [places])
  return search ? searchBox(search) : null
}

/** Pans the map to `focus` each time it changes. */
function PanTo({ focus }: { focus: Location | null | undefined }) {
  const map = useMap()
  useEffect(() => {
    if (map && focus) map.panTo(focus)
  }, [map, focus])
  return null
}

function serviceLabels(place: Place): string {
  return place.services
    .map(
      (service) =>
        SERVICES.find(({ value }) => value === service)?.label ?? service
    )
    .join(", ")
}

/**
 * The Google map with an office pin, a pin per Place and an optional picked point. Clicking
 * a Place pin shows its name, Walk time and Services. It centres on the picked point, else
 * the office. It sends Google the map view, these locations and the text typed in the search
 * box.
 */
export function GoogleMap({
  access,
  office,
  pins,
  picked,
  onPick,
  onError,
  searchBox,
  focus,
}: GoogleMapProps) {
  const [open, setOpen] = useState<MapPin | null>(null)
  const centre = picked ?? office ?? pins[0]?.location ?? null

  const click = (event: MapMouseEvent) => {
    setOpen(null)
    const point = event.detail.latLng
    if (onPick && point) onPick({ lat: point.lat, lng: point.lng })
  }

  return (
    <APIProvider
      apiKey={access.api_key}
      onError={onError}
      solutionChannel=""
      disableUsageAttribution
    >
      {searchBox && <SearchSlot searchBox={searchBox} />}
      <Map
        mapId={access.map_id}
        defaultCenter={centre ?? WORLD.center}
        defaultZoom={centre ? ZOOM : WORLD.zoom}
        gestureHandling="greedy"
        disableDefaultUI
        clickableIcons={false}
        onClick={click}
        className="h-56 w-full overflow-hidden rounded-md"
      >
        <PanTo focus={focus} />
        {office && (
          <AdvancedMarker position={office} title="Office" zIndex={2}>
            <Pin
              background={OFFICE_COLOUR}
              borderColor={OFFICE_COLOUR}
              glyphColor="#ffffff"
              scale={1.2}
            />
          </AdvancedMarker>
        )}
        {pins.map((pin) => (
          <AdvancedMarker
            key={pin.place.id}
            position={pin.location}
            title={pin.place.name}
            onClick={() => setOpen(pin)}
          >
            <Pin
              background={pin.flagged ? FLAGGED_COLOUR : PLACE_COLOUR}
              borderColor={pin.flagged ? FLAGGED_COLOUR : PLACE_COLOUR}
              glyphColor="#ffffff"
            />
          </AdvancedMarker>
        ))}
        {picked && (
          <AdvancedMarker position={picked} title="New location" zIndex={3}>
            <Pin
              background={PICKED_COLOUR}
              borderColor={PICKED_COLOUR}
              glyphColor="#ffffff"
            />
          </AdvancedMarker>
        )}
        {open && (
          <InfoWindow
            position={open.location}
            headerContent={<strong>{open.place.name}</strong>}
            onCloseClick={() => setOpen(null)}
          >
            <span>
              {open.place.walk_minutes} min walk · {serviceLabels(open.place)}
              {open.flagged ? " · not back in time for everyone" : ""}
            </span>
          </InfoWindow>
        )}
      </Map>
    </APIProvider>
  )
}
