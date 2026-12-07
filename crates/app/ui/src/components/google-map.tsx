import { useState } from "react"
import {
  AdvancedMarker,
  APIProvider,
  InfoWindow,
  Map,
  Pin,
  type MapMouseEvent,
} from "@vis.gl/react-google-maps"

import { SERVICES, type Location, type Place } from "@/lib/api"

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
}

const OFFICE_COLOUR = "#2563eb"
const PLACE_COLOUR = "#dc2626"
const FLAGGED_COLOUR = "#f59e0b"
const PICKED_COLOUR = "#16a34a"
const ZOOM = 15
/** The whole world, for a map with nothing to centre on. */
const WORLD = { center: { lat: 20, lng: 0 }, zoom: 2 }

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
 * a Place pin shows its name, Walk time and Services. It sends Google only the map view and
 * these locations.
 */
export function GoogleMap({
  access,
  office,
  pins,
  picked,
  onPick,
  onError,
}: GoogleMapProps) {
  const [open, setOpen] = useState<MapPin | null>(null)
  const centre = office ?? picked ?? pins[0]?.location ?? null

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
