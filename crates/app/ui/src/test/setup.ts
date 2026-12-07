import "@testing-library/jest-dom/vitest"
import { cleanup } from "@testing-library/react"
import { afterEach, beforeEach, vi } from "vitest"

import { FakeBackend, fake } from "@/test/fake-tauri"
import { searchStandIn } from "@/test/map-stand-in"

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (name: string, args?: Record<string, unknown>) =>
    fake.backend.invoke(name, args),
}))

vi.mock("@tauri-apps/api/event", () => ({
  listen: (event: string, handler: (event: { payload: unknown }) => void) =>
    fake.backend.listen(event, handler),
}))

vi.mock("@/components/google-map", async () => {
  const { GoogleMapStandIn } = await import("@/test/map-stand-in")
  return { GoogleMap: GoogleMapStandIn }
})

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    isVisible: async () => true,
    onFocusChanged: async () => () => {},
  }),
}))

Object.defineProperty(window, "matchMedia", {
  writable: true,
  value: (query: string) => ({
    matches: false,
    media: query,
    onchange: null,
    addEventListener: () => {},
    removeEventListener: () => {},
    addListener: () => {},
    removeListener: () => {},
    dispatchEvent: () => false,
  }),
})

beforeEach(() => {
  fake.backend = new FakeBackend()
  searchStandIn.reset()
  localStorage.clear()
})

afterEach(() => {
  cleanup()
})
