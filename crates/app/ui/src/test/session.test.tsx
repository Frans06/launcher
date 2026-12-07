import { render, screen } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { expect, test } from "vitest"

import { Root } from "@/root"
import { ADA_PASSWORD, ada, fake } from "@/test/fake-tauri"

test("a stored session opens the app signed in", async () => {
  render(<Root />)

  expect(await screen.findByText(/Signed in as/)).toHaveTextContent(
    "Signed in as Ada"
  )
  expect(screen.getByRole("tab", { name: "Lunch" })).toBeInTheDocument()
})

test("a wrong password shows the error and clears the password", async () => {
  fake.backend.member = null
  const user = userEvent.setup()
  render(<Root />)

  await user.type(await screen.findByLabelText("Email"), ada.email)
  await user.type(screen.getByLabelText("Password"), "wrong")
  await user.click(screen.getByRole("button", { name: "Sign in" }))

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "The email or password is wrong."
  )
  expect(screen.getByLabelText("Password")).toHaveValue("")
  expect(screen.getByLabelText("Email")).toHaveValue(ada.email)
})

test("signing in shows the app, and signing out shows the sign-in form", async () => {
  fake.backend.member = null
  const user = userEvent.setup()
  render(<Root />)

  await user.type(await screen.findByLabelText("Email"), ada.email)
  await user.type(screen.getByLabelText("Password"), ADA_PASSWORD)
  await user.click(screen.getByRole("button", { name: "Sign in" }))
  expect(await screen.findByText(/Signed in as/)).toBeInTheDocument()
  expect(fake.backend.callsOf("sign_in")).toEqual([
    { email: ada.email, password: ADA_PASSWORD },
  ])

  await user.click(screen.getByRole("button", { name: "Sign out" }))
  expect(
    await screen.findByRole("button", { name: "Sign in" })
  ).toBeInTheDocument()
})

test("a command that finds the session gone shows the sign-in form", async () => {
  fake.backend.failNext("today_lunch", {
    signed_out: true,
    message: "Sign in again.",
  })
  render(<Root />)

  expect(
    await screen.findByRole("button", { name: "Sign in" })
  ).toBeInTheDocument()
})
