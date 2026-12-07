import { render, screen } from "@testing-library/react"
import userEvent from "@testing-library/user-event"

import { Root } from "@/root"

/** Renders the signed-in app and opens the tab named `tab`. */
export async function openTab(tab: string) {
  const user = userEvent.setup()
  render(<Root />)
  await user.click(await screen.findByRole("tab", { name: tab }))
  return user
}
