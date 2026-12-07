import { act, fireEvent, screen, waitFor, within } from "@testing-library/react"
import { expect, test } from "vitest"

import { clock, todayAt } from "@/lib/api"
import {
  ada,
  bob,
  CONFIGURED_MAP,
  fake,
  lunchOf,
  placeOf,
} from "@/test/fake-tauri"
import { openTab } from "@/test/render"

const ME = { member_id: ada.id, name: ada.name, time_limit_ms: null }
const BOB = { member_id: bob.id, name: bob.name, time_limit_ms: null }

function withBallot() {
  fake.backend.lunch = lunchOf({ attendees: [ME] })
  fake.backend.ballot = [
    {
      place: placeOf("p-bowl", "Green Bowl", { walk_minutes: 5 }),
      source: "nomination",
    },
    {
      place: placeOf("p-diner", "Far Diner", { walk_minutes: 25 }),
      source: "recent_winner",
    },
  ]
}

function candidate(name: string): HTMLElement {
  return screen.getByText(name, { selector: "label" }).closest("li")!
}

test("with no Lunch the member starts one with a Format and a Departure time", async () => {
  const user = await openTab("Lunch")

  expect(
    await screen.findByText("Nobody started today's Lunch yet.")
  ).toBeInTheDocument()
  await user.click(screen.getByRole("radio", { name: "Order in" }))
  fireEvent.change(screen.getByLabelText("Departure time"), {
    target: { value: "13:15" },
  })
  await user.click(screen.getByRole("button", { name: "Start today's Lunch" }))

  expect(fake.backend.callsOf("lunch_command")).toEqual([
    {
      command: {
        type: "start_lunch",
        format: "order_in",
        departure_time_ms: todayAt("13:15"),
      },
    },
  ])
  expect(await screen.findByText(/Order in, leaving at/)).toHaveTextContent(
    "Started by Ada"
  )
})

test("an open Lunch shows who started it, when voting closes, and who is coming", async () => {
  fake.backend.lunch = lunchOf({
    attendees: [{ ...BOB, time_limit_ms: todayAt("13:45") }],
  })
  await openTab("Lunch")

  expect(await screen.findByText(/Eat out, leaving at/)).toHaveTextContent(
    "Started by Bob"
  )
  const closes = fake.backend.lunch.voting_closes_at_ms
  expect(
    screen.getByText(`Voting closes at ${clock(closes)}.`)
  ).toBeInTheDocument()
  expect(screen.getByText("Attendees (1)")).toBeInTheDocument()
  expect(
    screen.getByText(`back by ${clock(todayAt("13:45"))}`)
  ).toBeInTheDocument()
})

test("joining adds the member as You and offers a Time limit", async () => {
  fake.backend.lunch = lunchOf()
  const user = await openTab("Lunch")

  expect(await screen.findByText("Nobody joined yet.")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Join" }))

  expect(await screen.findByText("You")).toBeInTheDocument()
  expect(screen.queryByRole("button", { name: "Join" })).not.toBeInTheDocument()
  expect(screen.getByLabelText("My Time limit (back by)")).toHaveValue("")
  expect(fake.backend.callsOf("lunch_command")).toEqual([
    { command: { type: "join" } },
  ])
})

test("an Attendee saves and clears their Time limit", async () => {
  fake.backend.lunch = lunchOf({ attendees: [ME] })
  const user = await openTab("Lunch")
  const field = await screen.findByLabelText("My Time limit (back by)")

  expect(screen.getByRole("button", { name: "Clear" })).toBeInTheDocument()
  fireEvent.change(field, { target: { value: "13:45" } })
  await user.click(screen.getByRole("button", { name: "Save" }))
  expect(
    await screen.findByText(`back by ${clock(todayAt("13:45"))}`)
  ).toBeInTheDocument()

  fireEvent.change(screen.getByLabelText("My Time limit (back by)"), {
    target: { value: "" },
  })
  await user.click(screen.getByRole("button", { name: "Clear" }))

  await waitFor(() =>
    expect(
      screen.queryByText(`back by ${clock(todayAt("13:45"))}`)
    ).not.toBeInTheDocument()
  )
  expect(fake.backend.callsOf("lunch_command")).toEqual([
    { command: { type: "set_time_limit", time_limit_ms: todayAt("13:45") } },
    { command: { type: "set_time_limit", time_limit_ms: null } },
  ])
})

test("the Format changes until a Vote locks it", async () => {
  fake.backend.lunch = lunchOf()
  const user = await openTab("Lunch")

  await user.click(await screen.findByRole("radio", { name: "Order in" }))
  expect(
    await screen.findByRole("radio", { name: "Order in" })
  ).toHaveAttribute("aria-checked", "true")
  expect(fake.backend.callsOf("lunch_command")).toEqual([
    { command: { type: "set_format", format: "order_in" } },
  ])

  act(() =>
    fake.backend.emit("lunch-event", {
      type: "lunch_changed",
      lunch: lunchOf({ format_locked: true }),
    })
  )
  expect(
    await screen.findByText("Locked: someone already voted.")
  ).toBeInTheDocument()
  expect(screen.getByRole("radio", { name: "Eat out" })).toBeDisabled()
})

test("a refused command shows the message and reloads the Lunch", async () => {
  fake.backend.lunch = lunchOf()
  fake.backend.failNext("lunch_command", {
    signed_out: false,
    message: "Voting for this Lunch closed.",
  })
  const user = await openTab("Lunch")
  await screen.findByText("Nobody joined yet.")
  fake.backend.lunch = lunchOf({
    status: "closed",
    winner: placeOf("p-bowl", "Green Bowl"),
  })

  await user.click(screen.getByRole("button", { name: "Join" }))

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Voting for this Lunch closed."
  )
  expect(await screen.findByText("Green Bowl")).toBeInTheDocument()
})

test("a Lunch event from another member updates the Lunch", async () => {
  fake.backend.lunch = lunchOf()
  await openTab("Lunch")
  await screen.findByText("Nobody joined yet.")

  act(() =>
    fake.backend.emit("lunch-event", {
      type: "lunch_changed",
      lunch: lunchOf({ attendees: [BOB] }),
    })
  )

  expect(await screen.findByText("Bob")).toBeInTheDocument()
  expect(screen.getByText("Attendees (1)")).toBeInTheDocument()
})

test("after a reconnect the Lunch reloads", async () => {
  await openTab("Lunch")
  await screen.findByText("Nobody started today's Lunch yet.")
  fake.backend.lunch = lunchOf({ attendees: [BOB] })

  act(() => fake.backend.emit("lunch-reconnected", "2026-12-05"))

  expect(await screen.findByText("Bob")).toBeInTheDocument()
})

test("a reconnect reload that answers after a newer Lunch event is dropped", async () => {
  fake.backend.lunch = lunchOf()
  await openTab("Lunch")
  await screen.findByText("Nobody joined yet.")
  const release = fake.backend.holdNext("today_lunch")

  act(() => fake.backend.emit("lunch-reconnected", "2026-12-05"))
  act(() =>
    fake.backend.emit("lunch-event", {
      type: "lunch_changed",
      lunch: lunchOf({ attendees: [BOB] }),
    })
  )
  expect(await screen.findByText("Bob")).toBeInTheDocument()
  await act(async () => {
    release()
    await new Promise((resolve) => setTimeout(resolve, 0))
  })

  expect(screen.getByText("Bob")).toBeInTheDocument()
})

test("a closed Lunch shows the Result and no ballot", async () => {
  withBallot()
  fake.backend.lunch = lunchOf({
    status: "closed",
    attendees: [ME],
    winner: placeOf("p-bowl", "Green Bowl"),
  })
  await openTab("Lunch")

  const result = await screen.findByRole("status")
  expect(result).toHaveTextContent("ResultGreen Bowl")
  expect(screen.getByText("Closed")).toBeInTheDocument()
  expect(screen.queryByText("Ballot")).not.toBeInTheDocument()
  expect(screen.queryByRole("button", { name: "Join" })).not.toBeInTheDocument()
})

test("a closed Lunch with no winner says so", async () => {
  fake.backend.lunch = lunchOf({ status: "closed" })
  await openTab("Lunch")

  expect(await screen.findByRole("status")).toHaveTextContent(
    "No winner: no Place got an approval."
  )
})

test("the ballot shows each Candidate with its source and approvals", async () => {
  withBallot()
  fake.backend.votes.set(bob.id, ["p-bowl"])
  await openTab("Lunch")

  await screen.findByText("Green Bowl", { selector: "label" })
  expect(candidate("Green Bowl")).toHaveTextContent("1 approval")
  expect(candidate("Green Bowl")).toHaveTextContent("5 min walk · Dine-in")
  expect(candidate("Far Diner")).toHaveTextContent("Recent winner")
  expect(candidate("Far Diner")).toHaveTextContent("0 approvals")
  expect(
    within(candidate("Green Bowl")).getByRole("checkbox")
  ).not.toBeChecked()
})

test("ticking Candidates sends the whole Vote each time", async () => {
  withBallot()
  const user = await openTab("Lunch")

  await user.click(
    await screen.findByRole("checkbox", { name: "Approve Green Bowl" })
  )
  await waitFor(() =>
    expect(
      screen.getByRole("checkbox", { name: "Approve Green Bowl" })
    ).toBeEnabled()
  )
  await user.click(screen.getByRole("checkbox", { name: "Approve Far Diner" }))

  await waitFor(() =>
    expect(candidate("Far Diner")).toHaveTextContent("1 approval")
  )
  expect(fake.backend.callsOf("lunch_command")).toEqual([
    { command: { type: "cast_vote", approved_place_ids: ["p-bowl"] } },
    {
      command: { type: "cast_vote", approved_place_ids: ["p-bowl", "p-diner"] },
    },
  ])
  expect(
    screen.getByRole("checkbox", { name: "Approve Green Bowl" })
  ).toBeChecked()
})

test("a ticked Candidate shows as approved while the Vote is on its way", async () => {
  withBallot()
  const release = fake.backend.holdNext("lunch_command")
  const user = await openTab("Lunch")

  await user.click(
    await screen.findByRole("checkbox", { name: "Approve Green Bowl" })
  )

  await waitFor(() =>
    expect(
      screen.getByRole("checkbox", { name: "Approve Green Bowl" })
    ).toBeChecked()
  )
  expect(
    screen.getByRole("checkbox", { name: "Approve Far Diner" })
  ).toHaveAttribute("aria-disabled", "true")
  await act(async () => release())
})

test("unticking a Candidate removes it from the Vote", async () => {
  withBallot()
  fake.backend.votes.set(ada.id, ["p-bowl", "p-diner"])
  const user = await openTab("Lunch")

  await user.click(
    await screen.findByRole("checkbox", { name: "Approve Green Bowl" })
  )

  await waitFor(() =>
    expect(candidate("Green Bowl")).toHaveTextContent("0 approvals")
  )
  expect(fake.backend.callsOf("lunch_command")).toEqual([
    { command: { type: "cast_vote", approved_place_ids: ["p-diner"] } },
  ])
})

test("a member who has not joined is told that voting makes them an Attendee", async () => {
  withBallot()
  fake.backend.lunch = lunchOf()
  await openTab("Lunch")

  expect(
    await screen.findByText(/Voting makes you an Attendee/)
  ).toBeInTheDocument()
})

test("the Walk time filter hides far Candidates and explains a bad value", async () => {
  withBallot()
  const user = await openTab("Lunch")
  await screen.findByText("Far Diner", { selector: "label" })

  await user.type(screen.getByLabelText("Max walk (min)"), "10")
  await waitFor(() =>
    expect(screen.queryByText("Far Diner")).not.toBeInTheDocument()
  )
  expect(fake.backend.callsOf("today_ballot").at(-1)).toEqual({
    maxWalkMinutes: 10,
  })

  await user.clear(screen.getByLabelText("Max walk (min)"))
  await user.type(screen.getByLabelText("Max walk (min)"), "1")
  await waitFor(() =>
    expect(
      screen.getByText("No Candidates within that Walk time.")
    ).toBeInTheDocument()
  )
})

test("an empty ballot explains why", async () => {
  fake.backend.lunch = lunchOf({ attendees: [ME] })
  await openTab("Lunch")

  expect(
    await screen.findByText(/No Candidates\. Nominate a Place/)
  ).toBeInTheDocument()
})

function withMappedBallot() {
  fake.backend.mapConfig = CONFIGURED_MAP
  fake.backend.lunch = lunchOf({ attendees: [ME] })
  fake.backend.ballot = [
    {
      place: placeOf("p-bowl", "Green Bowl", {
        walk_minutes: 5,
        location: { lat: 43.645, lng: -79.395 },
      }),
      source: "nomination",
    },
    {
      place: placeOf("p-diner", "Far Diner", {
        walk_minutes: 25,
        location: { lat: 43.66, lng: -79.41 },
      }),
      source: "nomination",
      flagged_for: [{ member_id: ada.id, name: ada.name }],
    },
    {
      place: placeOf("p-cart", "Hot Dog Cart", { walk_minutes: 2 }),
      source: "nomination",
    },
  ]
}

test("the map shows the office and today's Candidates, flagged ones marked", async () => {
  withMappedBallot()
  const user = await openTab("Lunch")
  await screen.findByText("Green Bowl", { selector: "label" })

  await user.click(screen.getByRole("button", { name: "Show map" }))

  const map = screen.getByLabelText("Map stand-in")
  expect(
    within(map).getByText("Office at 43.6448, -79.3965")
  ).toBeInTheDocument()
  expect(
    within(map).getByText("Pin Green Bowl at 43.645, -79.395")
  ).toBeInTheDocument()
  expect(
    within(map).getByText("Pin Far Diner (flagged) at 43.66, -79.41")
  ).toBeInTheDocument()
  expect(within(map).queryByText(/Hot Dog Cart/)).not.toBeInTheDocument()
  expect(candidate("Hot Dog Cart")).toBeInTheDocument()
})

test("the Walk time filter also hides pins on the map", async () => {
  withMappedBallot()
  const user = await openTab("Lunch")
  await screen.findByText("Green Bowl", { selector: "label" })
  await user.click(screen.getByRole("button", { name: "Show map" }))

  await user.type(screen.getByLabelText("Max walk (min)"), "10")

  const map = screen.getByLabelText("Map stand-in")
  await waitFor(() =>
    expect(within(map).queryByText(/Far Diner/)).not.toBeInTheDocument()
  )
  expect(within(map).getByText(/Pin Green Bowl/)).toBeInTheDocument()
})

test("without a map the Lunch tab says so and voting still works", async () => {
  withMappedBallot()
  fake.backend.mapConfig = { google: null, office: null }
  const user = await openTab("Lunch")
  await screen.findByText("Green Bowl", { selector: "label" })

  await user.click(screen.getByRole("button", { name: "Show map" }))
  expect(screen.getByText("Map not available.")).toBeInTheDocument()
  await user.click(screen.getByRole("checkbox", { name: "Approve Green Bowl" }))

  await waitFor(() =>
    expect(fake.backend.callsOf("lunch_command")).toEqual([
      { command: { type: "cast_vote", approved_place_ids: ["p-bowl"] } },
    ])
  )
})
