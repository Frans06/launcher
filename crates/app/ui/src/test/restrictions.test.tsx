import { screen, waitFor } from "@testing-library/react"
import { expect, test } from "vitest"

import { fake } from "@/test/fake-tauri"
import { openTab } from "@/test/render"

function withRestrictions() {
  fake.backend.restrictions = [
    { id: "r-halal", name: "Halal" },
    { id: "r-vegan", name: "Vegan" },
  ]
  fake.backend.mine = ["r-vegan"]
}

test("the shared list shows the member's own Restrictions checked", async () => {
  withRestrictions()
  await openTab("My Restrictions")

  expect(await screen.findByRole("checkbox", { name: "Vegan" })).toBeChecked()
  expect(screen.getByRole("checkbox", { name: "Halal" })).not.toBeChecked()
})

test("an empty shared list says so", async () => {
  await openTab("My Restrictions")

  expect(
    await screen.findByText(/The shared list is empty/)
  ).toBeInTheDocument()
})

test("ticking a Restriction saves the member's whole list", async () => {
  withRestrictions()
  const user = await openTab("My Restrictions")

  await user.click(await screen.findByRole("checkbox", { name: "Halal" }))

  await waitFor(() =>
    expect(screen.getByRole("checkbox", { name: "Halal" })).toBeChecked()
  )
  expect(fake.backend.callsOf("set_my_restrictions")).toEqual([
    { restrictionIds: ["r-vegan", "r-halal"] },
  ])
})

test("adding a Restriction puts it in name order and clears the field", async () => {
  withRestrictions()
  const user = await openTab("My Restrictions")
  const field = await screen.findByLabelText("Add to the shared list")

  expect(screen.getByRole("button", { name: "Add" })).toBeDisabled()
  await user.type(field, "Kosher")
  await user.click(screen.getByRole("button", { name: "Add" }))

  await waitFor(() => expect(screen.getAllByRole("listitem")).toHaveLength(3))
  const names = screen.getAllByRole("listitem").map((item) => item.textContent)
  expect(names).toEqual(["Halal", "Kosher", "Vegan"])
  expect(field).toHaveValue("")
  expect(fake.backend.callsOf("add_restriction")).toEqual([{ name: "Kosher" }])
})

test("a refused Restriction shows the server's message", async () => {
  withRestrictions()
  fake.backend.failNext("add_restriction", {
    signed_out: false,
    message: "A Restriction with this name already exists.",
  })
  const user = await openTab("My Restrictions")

  await user.type(
    await screen.findByLabelText("Add to the shared list"),
    "Halal"
  )
  await user.click(screen.getByRole("button", { name: "Add" }))

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "A Restriction with this name already exists."
  )
})
