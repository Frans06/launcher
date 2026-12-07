import { screen, waitFor, within } from "@testing-library/react"
import { expect, test } from "vitest"

import { ada, bob, fake, placeOf } from "@/test/fake-tauri"
import { openTab } from "@/test/render"

function withNominations() {
  fake.backend.places = [
    placeOf("p-bowl", "Green Bowl"),
    placeOf("p-pizza", "Pizza"),
  ]
  fake.backend.nominations = [
    {
      id: "n-1",
      place_id: "p-bowl",
      place_name: "Green Bowl",
      nominator_id: ada.id,
      nominator_name: ada.name,
    },
    {
      id: "n-2",
      place_id: "p-pizza",
      place_name: "Pizza",
      nominator_id: bob.id,
      nominator_name: bob.name,
    },
  ]
}

function card(title: string): HTMLElement {
  return screen
    .getByText(title, { selector: "[data-slot=card-title]" })
    .closest("[data-slot=card]")!
}

test("open Nominations name the nominator, and only the member's own can be withdrawn", async () => {
  withNominations()
  await openTab("Nominations")

  const bowl = (await screen.findByText("Nominated by you")).closest("li")!
  expect(
    within(bowl).getByRole("button", { name: "Withdraw" })
  ).toBeInTheDocument()
  const pizza = screen.getByText("Nominated by Bob").closest("li")!
  expect(
    within(pizza).queryByRole("button", { name: "Withdraw" })
  ).not.toBeInTheDocument()
})

test("the member can nominate only Places they have not nominated", async () => {
  withNominations()
  await openTab("Nominations")

  await screen.findByText("Nominated by you")
  const nominable = within(card("Nominate a Place")).getAllByRole("listitem")
  expect(nominable.map((item) => item.textContent)).toEqual(["PizzaNominate"])
})

test("nominating adds the Nomination and removes the Place from the nominable list", async () => {
  withNominations()
  const user = await openTab("Nominations")

  await user.click(
    await within(card("Nominate a Place")).findByRole("button", {
      name: "Nominate",
    })
  )

  await waitFor(() =>
    expect(screen.getAllByText("Nominated by you")).toHaveLength(2)
  )
  expect(fake.backend.callsOf("nominate")).toEqual([{ placeId: "p-pizza" }])
  expect(
    screen.getByText("You have nominated every Place.")
  ).toBeInTheDocument()
})

test("withdrawing removes the Nomination", async () => {
  withNominations()
  const user = await openTab("Nominations")

  await user.click(await screen.findByRole("button", { name: "Withdraw" }))

  await waitFor(() =>
    expect(screen.queryByText("Nominated by you")).not.toBeInTheDocument()
  )
  expect(fake.backend.callsOf("withdraw_nomination")).toEqual([
    { nominationId: "n-1" },
  ])
})

test("a refused Nomination shows the message and reloads the lists", async () => {
  withNominations()
  fake.backend.failNext("withdraw_nomination", {
    signed_out: false,
    message: "This Nomination is no longer open.",
  })
  const user = await openTab("Nominations")
  await screen.findByText("Nominated by you")
  fake.backend.nominations = fake.backend.nominations.filter(
    (n) => n.id !== "n-1"
  )

  await user.click(screen.getByRole("button", { name: "Withdraw" }))

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "This Nomination is no longer open."
  )
  await waitFor(() =>
    expect(screen.queryByText("Nominated by you")).not.toBeInTheDocument()
  )
})

test("with no Places the member is told to add one", async () => {
  await openTab("Nominations")

  expect(await screen.findByText("No open Nominations.")).toBeInTheDocument()
  expect(screen.getByText("Add a Place first.")).toBeInTheDocument()
})
