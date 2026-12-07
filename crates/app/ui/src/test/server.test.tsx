import { screen } from "@testing-library/react"
import { expect, test } from "vitest"

import { openTab } from "@/test/render"

test("the Server tab shows the server address and that it is reachable", async () => {
  await openTab("Server")

  expect(await screen.findByText("Reachable")).toBeInTheDocument()
  expect(screen.getByText("http://127.0.0.1:8787")).toBeInTheDocument()
})
