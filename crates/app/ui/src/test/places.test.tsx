import { act, screen, within } from "@testing-library/react"
import { expect, test } from "vitest"

import { CONFIGURED_MAP, fake, placeOf } from "@/test/fake-tauri"
import { CLICKED } from "@/test/map-stand-in"
import { openTab } from "@/test/render"

function withPlaces() {
  fake.backend.restrictions = [{ id: "r-vegan", name: "Vegan" }]
  fake.backend.places = [
    placeOf("p-bowl", "Green Bowl", {
      walk_minutes: 7,
      services: ["dine_in", "takeaway"],
      served_restriction_ids: ["r-vegan"],
    }),
  ]
}

test("each Place shows its Walk time, Services and served Restrictions", async () => {
  withPlaces()
  await openTab("Places")

  const item = (await screen.findByText("Green Bowl")).closest("li")!
  expect(item).toHaveTextContent("7 min walk · Dine-in, Takeaway")
  expect(within(item).getByText("Vegan")).toBeInTheDocument()
})

test("no Places says so", async () => {
  await openTab("Places")

  expect(await screen.findByText("No Places yet.")).toBeInTheDocument()
})

test("a new Place needs a Service and is added with every field", async () => {
  withPlaces()
  const user = await openTab("Places")
  await user.click(await screen.findByRole("button", { name: "Add Place" }))

  await user.type(screen.getByLabelText("Name"), "Pho Place")
  await user.clear(screen.getByLabelText("Walk time (minutes, one way)"))
  await user.type(screen.getByLabelText("Walk time (minutes, one way)"), "12")
  expect(screen.getByText("Choose at least one Service.")).toBeInTheDocument()
  expect(screen.getByRole("button", { name: "Add Place" })).toBeDisabled()
  await user.click(screen.getByRole("checkbox", { name: "Delivery" }))
  await user.click(screen.getByRole("checkbox", { name: "Vegan" }))
  await user.click(screen.getByRole("button", { name: "Add Place" }))

  expect(await screen.findByText("Pho Place")).toBeInTheDocument()
  expect(fake.backend.callsOf("add_place")).toEqual([
    {
      input: {
        name: "Pho Place",
        walk_minutes: 12,
        services: ["delivery"],
        served_restriction_ids: ["r-vegan"],
        location: null,
      },
    },
  ])
  const names = screen
    .getAllByRole("listitem")
    .map((item) => item.firstChild?.firstChild?.textContent)
  expect(names).toEqual(["Green Bowl", "Pho Place"])
})

test("editing a Place starts from its fields and saves them", async () => {
  withPlaces()
  const user = await openTab("Places")
  await user.click(await screen.findByRole("button", { name: "Edit" }))

  expect(screen.getByText("Edit Green Bowl")).toBeInTheDocument()
  expect(screen.getByRole("checkbox", { name: "Takeaway" })).toBeChecked()
  await user.clear(screen.getByLabelText("Name"))
  await user.type(screen.getByLabelText("Name"), "Green Bowl Café")
  await user.click(screen.getByRole("button", { name: "Save" }))

  expect(await screen.findByText("Green Bowl Café")).toBeInTheDocument()
  expect(fake.backend.callsOf("edit_place")).toMatchObject([
    {
      placeId: "p-bowl",
      input: {
        name: "Green Bowl Café",
        walk_minutes: 7,
        services: ["dine_in", "takeaway"],
        served_restriction_ids: ["r-vegan"],
      },
    },
  ])
})

test("a refused Place keeps the form open with the server's message", async () => {
  withPlaces()
  fake.backend.failNext("add_place", {
    signed_out: false,
    message: "The name is taken.",
  })
  const user = await openTab("Places")
  await user.click(await screen.findByRole("button", { name: "Add Place" }))

  await user.type(screen.getByLabelText("Name"), "Green Bowl")
  await user.click(screen.getByRole("checkbox", { name: "Dine-in" }))
  await user.click(screen.getByRole("button", { name: "Add Place" }))

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "The name is taken."
  )
  expect(screen.getByLabelText("Name")).toHaveValue("Green Bowl")
})

test("cancel leaves the list unchanged", async () => {
  withPlaces()
  const user = await openTab("Places")
  await user.click(await screen.findByRole("button", { name: "Add Place" }))

  await user.type(screen.getByLabelText("Name"), "Nope")
  await user.click(screen.getByRole("button", { name: "Cancel" }))

  expect(await screen.findByText("Green Bowl")).toBeInTheDocument()
  expect(screen.queryByText("Nope")).not.toBeInTheDocument()
  expect(fake.backend.callsOf("add_place")).toEqual([])
})

test("without a map config the Places screen says the map is not available and still lists", async () => {
  withPlaces()
  await openTab("Places")

  expect(await screen.findByText("Map not available.")).toBeInTheDocument()
  expect(screen.getByText("Green Bowl")).toBeInTheDocument()
  expect(screen.queryByLabelText("Map stand-in")).not.toBeInTheDocument()
})

test("an unreachable map config says the map is not available and still lists", async () => {
  withPlaces()
  fake.backend.failNext("map_config", {
    signed_out: false,
    message: "Cannot reach the server: connection refused",
  })
  await openTab("Places")

  expect(await screen.findByText("Map not available.")).toBeInTheDocument()
  expect(screen.getByText("Green Bowl")).toBeInTheDocument()
})

test("the map shows the office and a pin for each Place with a location", async () => {
  withPlaces()
  fake.backend.mapConfig = CONFIGURED_MAP
  fake.backend.places.push(
    placeOf("p-deli", "Deli", { location: { lat: 43.646, lng: -79.39 } })
  )
  await openTab("Places")

  const map = await screen.findByLabelText("Map stand-in")
  expect(
    within(map).getByText("Office at 43.6448, -79.3965")
  ).toBeInTheDocument()
  expect(
    within(map).getByText("Pin Deli at 43.646, -79.39")
  ).toBeInTheDocument()
  expect(within(map).queryByText(/Green Bowl/)).not.toBeInTheDocument()
  expect(screen.getAllByText("Green Bowl").length).toBeGreaterThan(0)
})

test("a map that fails to load says the map is not available and the list still works", async () => {
  withPlaces()
  fake.backend.mapConfig = CONFIGURED_MAP
  const user = await openTab("Places")

  await user.click(
    await screen.findByRole("button", { name: "Fail the map load" })
  )

  expect(screen.getByText("Map not available.")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Edit" }))
  expect(screen.getByText("Edit Green Bowl")).toBeInTheDocument()
})

const DELI_SPOT = { lat: 43.646, lng: -79.39 }

function withLocatedDeli() {
  withPlaces()
  fake.backend.mapConfig = CONFIGURED_MAP
  fake.backend.places = [placeOf("p-deli", "Deli", { location: DELI_SPOT })]
}

test("clicking the map sets a new Place's location", async () => {
  withPlaces()
  fake.backend.mapConfig = CONFIGURED_MAP
  const user = await openTab("Places")
  await user.click(await screen.findByRole("button", { name: "Add Place" }))
  expect(
    screen.getByText("No location yet. Click the map to set it.")
  ).toBeInTheDocument()

  await user.type(screen.getByLabelText("Name"), "Pho Place")
  await user.click(screen.getByRole("checkbox", { name: "Delivery" }))
  await user.click(screen.getByRole("button", { name: "Click the map" }))
  expect(screen.getByText("Picked 43.6455, -79.3951")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Add Place" }))

  await screen.findByText("Pho Place")
  expect(fake.backend.callsOf("add_place")).toMatchObject([
    { input: { name: "Pho Place", location: CLICKED } },
  ])
})

test("editing a Place keeps its location", async () => {
  withLocatedDeli()
  const user = await openTab("Places")
  await user.click(await screen.findByRole("button", { name: "Edit" }))

  expect(screen.getByText("Picked 43.646, -79.39")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Save" }))

  await screen.findByRole("button", { name: "Add Place" })
  expect(fake.backend.callsOf("edit_place")).toMatchObject([
    { placeId: "p-deli", input: { location: DELI_SPOT } },
  ])
})

test("editing a Place moves its location with a click on the map", async () => {
  withLocatedDeli()
  const user = await openTab("Places")
  await user.click(await screen.findByRole("button", { name: "Edit" }))

  await user.click(screen.getByRole("button", { name: "Click the map" }))
  await user.click(screen.getByRole("button", { name: "Save" }))

  await screen.findByRole("button", { name: "Add Place" })
  expect(fake.backend.callsOf("edit_place")).toMatchObject([
    { input: { location: CLICKED } },
  ])
})

test("editing a Place clears its location", async () => {
  withLocatedDeli()
  const user = await openTab("Places")
  await user.click(await screen.findByRole("button", { name: "Edit" }))

  await user.click(screen.getByRole("button", { name: "Clear location" }))
  expect(screen.queryByText(/Picked/)).not.toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Save" }))

  await screen.findByRole("button", { name: "Add Place" })
  expect(fake.backend.callsOf("edit_place")).toMatchObject([
    { input: { location: null } },
  ])
})

test("without a map the Place form still saves and keeps the location", async () => {
  withLocatedDeli()
  fake.backend.mapConfig = { google: null, office: null }
  const user = await openTab("Places")
  await user.click(await screen.findByRole("button", { name: "Edit" }))

  expect(screen.getAllByText("Map not available.").length).toBeGreaterThan(0)
  await user.click(screen.getByRole("button", { name: "Save" }))

  await screen.findByRole("button", { name: "Add Place" })
  expect(fake.backend.callsOf("edit_place")).toMatchObject([
    { input: { location: DELI_SPOT } },
  ])
})

test("while the map config loads the map says so, not that it is unavailable", async () => {
  withPlaces()
  fake.backend.mapConfig = CONFIGURED_MAP
  const release = fake.backend.holdNext("map_config")
  await openTab("Places")

  expect(await screen.findByText("Loading the map…")).toBeInTheDocument()
  expect(screen.queryByText("Map not available.")).not.toBeInTheDocument()
  release()
  expect(await screen.findByLabelText("Map stand-in")).toBeInTheDocument()
})

test("a map that throws says the map is not available and the screen keeps working", async () => {
  withPlaces()
  fake.backend.mapConfig = CONFIGURED_MAP
  const user = await openTab("Places")

  await user.click(await screen.findByRole("button", { name: "Break the map" }))

  expect(screen.getByText("Map not available.")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Edit" }))
  expect(screen.getByText("Edit Green Bowl")).toBeInTheDocument()
})

test("once the map failed it stays unavailable on every later screen", async () => {
  withPlaces()
  fake.backend.mapConfig = CONFIGURED_MAP
  const user = await openTab("Places")

  await user.click(
    await screen.findByRole("button", { name: "Fail the map load" })
  )
  await user.click(screen.getByRole("button", { name: "Edit" }))

  expect(screen.getByText("Map not available.")).toBeInTheDocument()
  expect(screen.queryByLabelText("Map stand-in")).not.toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Cancel" }))
  expect(await screen.findByText("Map not available.")).toBeInTheDocument()
  expect(screen.queryByLabelText("Map stand-in")).not.toBeInTheDocument()
})

test("a key Google refuses makes the map unavailable", async () => {
  withPlaces()
  fake.backend.mapConfig = CONFIGURED_MAP
  await openTab("Places")
  await screen.findByLabelText("Map stand-in")

  act(() => {
    ;(window as { gm_authFailure?: () => void }).gm_authFailure?.()
  })

  expect(await screen.findByText("Map not available.")).toBeInTheDocument()
  expect(screen.queryByLabelText("Map stand-in")).not.toBeInTheDocument()
})

test("a map that throws while it is removed does not blank the window", async () => {
  withPlaces()
  fake.backend.mapConfig = CONFIGURED_MAP
  const user = await openTab("Places")
  await user.click(
    await screen.findByRole("button", { name: "Break the map on removal" })
  )

  act(() => {
    ;(window as { gm_authFailure?: () => void }).gm_authFailure?.()
  })

  expect(await screen.findByText("Map not available.")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Edit" }))
  expect(screen.getByText("Edit Green Bowl")).toBeInTheDocument()
})

test("an error that is not Google's is not taken for a map failure", async () => {
  withPlaces()
  fake.backend.mapConfig = CONFIGURED_MAP
  const user = await openTab("Places")
  const button = await screen.findByRole("button", {
    name: "Throw an app error",
  })

  await expect(user.click(button)).rejects.toThrow(
    "an error that is not Google's"
  )
  expect(screen.queryByText("Map not available.")).not.toBeInTheDocument()
})
