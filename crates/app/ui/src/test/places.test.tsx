import { screen, within } from "@testing-library/react"
import { expect, test } from "vitest"

import { fake, placeOf } from "@/test/fake-tauri"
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
