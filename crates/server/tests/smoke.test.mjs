// Cloudflare smoke test: builds the Worker, applies D1 migrations to a fresh local D1,
// creates an account with the admin CLI, starts `wrangler dev` and checks the production
// wiring end to end.
// Run from the repo root with `npm run smoke`. Needs Node 22+, cargo and worker-build.

import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { spawn, execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdtempSync, rmSync } from "node:fs";
import { createServer } from "node:net";
import { homedir, tmpdir } from "node:os";
import { delimiter, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const serverDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const wrangler = resolve(serverDir, "../../node_modules/.bin/wrangler");
const persistDir = mkdtempSync(join(tmpdir(), "luncher-smoke-"));
const sessionSecret = randomBytes(32).toString("hex");
// The Wrangler build command runs `worker-build`, which `cargo install` puts in $CARGO_HOME/bin.
const cargoBin = join(process.env.CARGO_HOME ?? join(homedir(), ".cargo"), "bin");
const env = {
  ...process.env,
  PATH: `${cargoBin}${delimiter}${process.env.PATH}`,
  WRANGLER_SEND_METRICS: "false",
  CI: "true",
};

let dev;
let baseUrl;
let adaPassword;

function freePort() {
  return new Promise((resolvePort, reject) => {
    const probe = createServer();
    probe.once("error", reject);
    probe.listen(0, "127.0.0.1", () => {
      const { port } = probe.address();
      probe.close(() => resolvePort(port));
    });
  });
}

function runAdmin(args) {
  return execFileSync(
    "cargo",
    ["run", "--quiet", "--locked", "-p", "luncher-admin", "--", ...args, "--local", "--persist-to", persistDir],
    { cwd: serverDir, env, encoding: "utf8" },
  );
}

function runWrangler(args) {
  return execFileSync(wrangler, args, { cwd: serverDir, env, encoding: "utf8" });
}

async function waitForHealth(url, deadline) {
  let lastError;
  while (Date.now() < deadline) {
    if (dev.exitCode !== null) throw new Error(`wrangler dev exited with ${dev.exitCode}`);
    try {
      return await fetch(url);
    } catch (error) {
      lastError = error;
      await new Promise((r) => setTimeout(r, 500));
    }
  }
  throw new Error(`no health response before the deadline: ${lastError}`);
}

before(async () => {
  runWrangler(["d1", "migrations", "apply", "DB", "--local", "--persist-to", persistDir]);
  const created = runAdmin(["create", "--name", "Ada", "--email", "ada@example.test"]);
  adaPassword = created.match(/^Password: (\S+)$/m)[1];
  const port = await freePort();
  baseUrl = `http://127.0.0.1:${port}`;
  dev = spawn(
    wrangler,
    [
      "dev", "--ip", "127.0.0.1", "--port", String(port), "--persist-to", persistDir,
      "--var", `SESSION_SECRET:${sessionSecret}`,
      "--var", "GOOGLE_MAPS_API_KEY:smoke-maps-key", "--var", "GOOGLE_MAPS_MAP_ID:smoke-map-id",
    ],
    { cwd: serverDir, env, stdio: ["ignore", "inherit", "inherit"], detached: true },
  );
});

after(() => {
  if (dev && dev.exitCode === null) process.kill(-dev.pid, "SIGTERM");
  rmSync(persistDir, { recursive: true, force: true });
});

test("local D1 has the migrated schema", () => {
  const out = runWrangler([
    "d1", "execute", "DB", "--local", "--persist-to", persistDir, "--json",
    "--command", "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'settings'",
  ]);
  const [{ results }] = JSON.parse(out);
  assert.deepEqual(results, [{ name: "settings" }]);
});

test("wrangler dev answers the health route", { timeout: 600_000 }, async () => {
  const response = await waitForHealth(`${baseUrl}/health`, Date.now() + 590_000);
  assert.equal(response.status, 200);
  const body = await response.json();
  assert.equal(body.status, "ok");
  assert.ok(Math.abs(body.server_time_ms - Date.now()) < 60_000, `server time ${body.server_time_ms}`);
});

test("wrangler dev answers an unknown path with 404", { timeout: 600_000 }, async () => {
  await waitForHealth(`${baseUrl}/health`, Date.now() + 590_000);
  const response = await fetch(`${baseUrl}/nope`);
  assert.equal(response.status, 404);
  assert.equal(await response.text(), "");
});

async function signIn(email, password) {
  await waitForHealth(`${baseUrl}/health`, Date.now() + 590_000);
  return fetch(`${baseUrl}/v1/sign-in`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ email, password }),
  });
}

/** One session for Ada, shared by the tests, so they stay under the sign-in rate limit. */
let adaSessionPromise;
function adaSession() {
  adaSessionPromise ??= signIn("ada@example.test", adaPassword).then((response) => response.json());
  return adaSessionPromise;
}

test("an account the admin CLI created signs in and reads /v1/me", { timeout: 600_000 }, async () => {
  const signIn200 = await signIn("Ada@Example.test", adaPassword);
  assert.equal(signIn200.status, 200);
  const session = await signIn200.json();
  assert.deepEqual(session.member, { id: session.member.id, name: "Ada", email: "ada@example.test" });

  const me = await fetch(`${baseUrl}/v1/me`, { headers: { authorization: `Bearer ${session.token}` } });
  assert.equal(me.status, 200);
  assert.deepEqual(await me.json(), session.member);
});

test("a wrong password and a missing token are refused", { timeout: 600_000 }, async () => {
  const wrong = await signIn("ada@example.test", "not the password");
  assert.equal(wrong.status, 401);
  assert.equal((await wrong.json()).code, "invalid_credentials");

  const me = await fetch(`${baseUrl}/v1/me`);
  assert.equal(me.status, 401);
  assert.equal((await me.json()).code, "unauthorized");
});

test("sign-in attempts over the limit answer 429", { timeout: 600_000 }, async () => {
  for (let attempt = 1; attempt <= 5; attempt++) {
    assert.equal((await signIn("nobody@example.test", "guess")).status, 401, `attempt ${attempt}`);
  }
  const limited = await signIn("nobody@example.test", "guess");
  assert.equal(limited.status, 429);
  assert.equal((await limited.json()).code, "rate_limited");
});

test("a removed account can no longer use its session", { timeout: 600_000 }, async () => {
  runAdmin(["create", "--name", "Bob", "--email", "bob@example.test"]);
  const reset = runAdmin(["reset-password", "--email", "bob@example.test"]);
  const password = reset.match(/^Password: (\S+)$/m)[1];
  const signedIn = await signIn("bob@example.test", password);
  assert.equal(signedIn.status, 200);
  const session = await signedIn.json();
  const headers = { authorization: `Bearer ${session.token}` };
  assert.equal((await fetch(`${baseUrl}/v1/me`, { headers })).status, 200);

  runAdmin(["remove", "--email", "bob@example.test"]);

  const me = await fetch(`${baseUrl}/v1/me`, { headers });
  assert.equal(me.status, 401);
  assert.equal((await me.json()).code, "unauthorized");
});

test("Restrictions and Places, with their locations, persist in D1", { timeout: 600_000 }, async () => {
  const session = await adaSession();
  const call = (method, path, body) =>
    fetch(`${baseUrl}${path}`, {
      method,
      headers: { authorization: `Bearer ${session.token}`, "content-type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });

  const halal = await call("POST", "/v1/restrictions", { name: "Halal" });
  assert.equal(halal.status, 201);
  const restriction = await halal.json();
  const duplicate = await call("POST", "/v1/restrictions", { name: " HALAL " });
  assert.equal(duplicate.status, 409);
  assert.deepEqual(await (await call("GET", "/v1/restrictions")).json(), [restriction]);

  const mine = `/v1/members/${session.member.id}/restrictions`;
  const ids = { restriction_ids: [restriction.id] };
  assert.deepEqual(await (await call("PUT", mine, ids)).json(), ids);
  assert.deepEqual(await (await call("PUT", mine, ids)).json(), ids);
  assert.deepEqual(await (await call("GET", mine)).json(), ids);

  const input = {
    name: "Green Bowl", walk_minutes: 7, services: ["dine_in", "takeaway"], served_restriction_ids: [restriction.id],
    location: { lat: 43.6455, lng: -79.3951 },
  };
  const created = await call("POST", "/v1/places", input);
  assert.equal(created.status, 201);
  const place = await created.json();
  assert.deepEqual(place, { id: place.id, ...input });
  assert.deepEqual(await (await call("GET", "/v1/places")).json(), [{ id: place.id, ...input }]);
  const outOfRange = await call("POST", "/v1/places", { ...input, location: { lat: 91, lng: 0 } });
  assert.equal(outOfRange.status, 400);

  const { location: _, ...withoutLocation } = input;
  const edit = { ...withoutLocation, walk_minutes: 4, services: ["delivery"], served_restriction_ids: [] };
  const edited = await call("PUT", `/v1/places/${place.id}`, edit);
  assert.equal(edited.status, 200);
  assert.deepEqual(await (await call("GET", "/v1/places")).json(), [{ id: place.id, ...edit }]);
});

test("map-config gives a member the Worker's Google Maps settings and the office location, 19 Charlotte St until the admin changes it", { timeout: 600_000 }, async () => {
  const session = await adaSession();

  const refused = await fetch(`${baseUrl}/v1/map-config`);
  assert.equal(refused.status, 401);
  const response = await fetch(`${baseUrl}/v1/map-config`, { headers: { authorization: `Bearer ${session.token}` } });
  assert.equal(response.status, 200);
  assert.deepEqual(await response.json(), {
    google: { api_key: "smoke-maps-key", map_id: "smoke-map-id" },
    office: { lat: 43.6465784, lng: -79.3938846 },
  });

  const office = async () =>
    (await (await fetch(`${baseUrl}/v1/map-config`, { headers: { authorization: `Bearer ${session.token}` } })).json()).office;
  runAdmin(["set-office", "--lat", "43.6448", "--lng", "-79.3965"]);
  assert.deepEqual(await office(), { lat: 43.6448, lng: -79.3965 });
  runAdmin(["clear-office"]);
  assert.equal(await office(), null);
});

test("Nominations persist in D1 and only open ones are listed", { timeout: 600_000 }, async () => {
  const session = await adaSession();
  const call = (method, path, body) =>
    fetch(`${baseUrl}${path}`, {
      method,
      headers: { authorization: `Bearer ${session.token}`, "content-type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  const input = { name: "Deli", walk_minutes: 3, services: ["takeaway"], served_restriction_ids: [] };
  const place = await (await call("POST", "/v1/places", input)).json();

  const created = await call("POST", "/v1/nominations", { place_id: place.id });
  assert.equal(created.status, 201);
  const nomination = await created.json();
  assert.deepEqual(nomination, {
    id: nomination.id, place_id: place.id, place_name: "Deli",
    nominator_id: session.member.id, nominator_name: "Ada",
  });
  assert.equal((await call("POST", "/v1/nominations", { place_id: place.id })).status, 409);
  assert.deepEqual(await (await call("GET", "/v1/nominations")).json(), [nomination]);

  const withdrawn = await call("DELETE", `/v1/nominations/${nomination.id}`);
  assert.equal(withdrawn.status, 204);
  assert.deepEqual(await (await call("GET", "/v1/nominations")).json(), []);
  assert.equal((await call("POST", "/v1/nominations", { place_id: place.id })).status, 201);
});

test("starting a Lunch runs in its Durable Object and reaches a connected app", { timeout: 600_000 }, async () => {
  const session = await adaSession();
  const headers = { authorization: `Bearer ${session.token}`, "content-type": "application/json" };
  const date = "2026-12-05";
  const lunchUrl = `${baseUrl}/v1/lunches/${date}`;

  assert.deepEqual(await (await fetch(lunchUrl, { headers })).json(), { lunch: null });
  assert.equal((await fetch(`${baseUrl}/v1/lunches/garbage/events`, { headers })).status, 400);

  const refused = new WebSocket(`${lunchUrl.replace("http", "ws")}/events`);
  await new Promise((resolveRefused, reject) => {
    refused.addEventListener("error", resolveRefused, { once: true });
    refused.addEventListener("open", () => reject(new Error("opened without a token")), { once: true });
  });

  const socket = new WebSocket(`${lunchUrl.replace("http", "ws")}/events`, { headers });
  await new Promise((resolveOpen, reject) => {
    socket.addEventListener("open", resolveOpen, { once: true });
    socket.addEventListener("error", reject, { once: true });
  });
  const event = new Promise((resolveEvent) =>
    socket.addEventListener("message", (message) => resolveEvent(JSON.parse(message.data)), { once: true }),
  );

  const departure = Date.now() + 90 * 60_000;
  const started = await fetch(`${lunchUrl}/commands`, {
    method: "POST",
    headers,
    body: JSON.stringify({ type: "start_lunch", format: "eat_out", departure_time_ms: departure }),
  });
  assert.equal(started.status, 200);
  const { lunch } = await started.json();
  assert.equal(lunch.started_by_name, "Ada");
  assert.deepEqual(await event, { type: "lunch_started", lunch });
  socket.close();

  const again = await fetch(`${lunchUrl}/commands`, {
    method: "POST",
    headers,
    body: JSON.stringify({ type: "start_lunch", format: "order_in", departure_time_ms: departure }),
  });
  assert.equal(again.status, 409);

  const joined = await fetch(`${lunchUrl}/commands`, { method: "POST", headers, body: '{"type":"join"}' });
  assert.deepEqual((await joined.json()).lunch.attendees, [
    { member_id: session.member.id, name: "Ada", time_limit_ms: null },
  ]);
  assert.deepEqual((await (await fetch(lunchUrl, { headers })).json()).lunch.attendees.length, 1);
});

test("the ballot lists eligible Nominations and filters by Walk time", { timeout: 600_000 }, async () => {
  const session = await adaSession();
  const headers = { authorization: `Bearer ${session.token}`, "content-type": "application/json" };
  const post = (path, body) => fetch(`${baseUrl}${path}`, { method: "POST", headers, body: JSON.stringify(body) });
  // Ada joined today's Lunch and keeps her Restrictions, so the Place must serve them all.
  const restrictions = await (await fetch(`${baseUrl}/v1/restrictions`, { headers })).json();
  const served_restriction_ids = restrictions.map((r) => r.id);
  const input = { name: "Corner Bistro", walk_minutes: 12, services: ["dine_in"], served_restriction_ids };
  const place = await (await post("/v1/places", input)).json();
  assert.equal((await post("/v1/nominations", { place_id: place.id })).status, 201);

  const ballotUrl = `${baseUrl}/v1/lunches/2026-12-05/ballot`;
  const ballot = await (await fetch(ballotUrl, { headers })).json();
  assert.deepEqual(ballot.candidates.map((c) => [c.place.name, c.source]), [["Corner Bistro", "nomination"]]);
  const near = await (await fetch(`${ballotUrl}?max_walk_minutes=10`, { headers })).json();
  assert.deepEqual(near, { candidates: [], my_approved_place_ids: [] });
  assert.equal((await fetch(`${baseUrl}/v1/lunches/2026-12-06/ballot`, { headers })).status, 404);
});

test("concurrent Votes all count and a connected app hears of each", { timeout: 600_000 }, async () => {
  const others = ["Bob", "Cy", "Di", "Ed", "Flo", "Gus", "Hal"].map((name) => {
    const created = runAdmin(["create", "--name", name, "--email", `${name.toLowerCase()}@example.test`]);
    return { email: `${name.toLowerCase()}@example.test`, password: created.match(/^Password: (\S+)$/m)[1] };
  });
  const sessions = [await adaSession()];
  for (const { email, password } of others) sessions.push(await (await signIn(email, password)).json());
  const headersOf = (session) => ({ authorization: `Bearer ${session.token}`, "content-type": "application/json" });
  const lunchUrl = `${baseUrl}/v1/lunches/2026-12-05`;
  const ballotOf = async (session) => (await fetch(`${lunchUrl}/ballot`, { headers: headersOf(session) })).json();
  const [candidate] = (await ballotOf(sessions[0])).candidates;

  const socket = new WebSocket(`${lunchUrl.replace("http", "ws")}/events`, { headers: headersOf(sessions[0]) });
  await new Promise((resolveOpen, reject) => {
    socket.addEventListener("open", resolveOpen, { once: true });
    socket.addEventListener("error", reject, { once: true });
  });
  const events = [];
  socket.addEventListener("message", (message) => events.push(JSON.parse(message.data)));

  const vote = (session) =>
    fetch(`${lunchUrl}/commands`, {
      method: "POST",
      headers: headersOf(session),
      body: JSON.stringify({ type: "cast_vote", approved_place_ids: [candidate.place.id] }),
    });
  const answers = await Promise.all(sessions.map(vote));
  assert.deepEqual(answers.map((answer) => answer.status), sessions.map(() => 200));

  const seenByLast = await ballotOf(sessions.at(-1));
  assert.equal(seenByLast.candidates[0].approvals, sessions.length);
  assert.deepEqual(seenByLast.my_approved_place_ids, [candidate.place.id]);
  const lunch = (await (await fetch(lunchUrl, { headers: headersOf(sessions[0]) })).json()).lunch;
  assert.equal(lunch.format_locked, true);
  assert.equal(lunch.attendees.length, sessions.length);

  const deadline = Date.now() + 10_000;
  while (events.length < sessions.length && Date.now() < deadline) await new Promise((r) => setTimeout(r, 100));
  socket.close();
  assert.deepEqual(events.map((e) => e.type), sessions.map(() => "lunch_changed"));
});

test("the voting alarm closes the Lunch and sends the Result", { timeout: 600_000 }, async () => {
  const session = await adaSession();
  const headers = { authorization: `Bearer ${session.token}`, "content-type": "application/json" };
  const lunchUrl = `${baseUrl}/v1/lunches/2026-12-07`;
  const post = (body) => fetch(`${lunchUrl}/commands`, { method: "POST", headers, body: JSON.stringify(body) });

  const socket = new WebSocket(`${lunchUrl.replace("http", "ws")}/events`, { headers });
  await new Promise((resolveOpen, reject) => {
    socket.addEventListener("open", resolveOpen, { once: true });
    socket.addEventListener("error", reject, { once: true });
  });
  const result = new Promise((resolveResult) =>
    socket.addEventListener("message", (message) => {
      const event = JSON.parse(message.data);
      if (event.type === "result") resolveResult(event);
    }),
  );

  // Voting closes 10 minutes before the Departure time: this alarm fires in about 3 s.
  const departure = Date.now() + 10 * 60_000 + 3_000;
  const started = await post({ type: "start_lunch", format: "eat_out", departure_time_ms: departure });
  assert.equal(started.status, 200);
  assert.equal((await started.json()).lunch.voting_closes_at_ms, departure - 10 * 60_000);
  const [candidate] = (await (await fetch(`${lunchUrl}/ballot`, { headers })).json()).candidates;
  assert.equal((await post({ type: "cast_vote", approved_place_ids: [candidate.place.id] })).status, 200);

  const timeout = new Promise((_, reject) => setTimeout(() => reject(new Error("no Result event")), 30_000));
  const event = await Promise.race([result, timeout]);
  socket.close();
  assert.equal(event.lunch.status, "closed");
  assert.equal(event.lunch.winner.id, candidate.place.id);

  assert.equal((await post({ type: "cast_vote", approved_place_ids: [] })).status, 409);
  const nominations = await (await fetch(`${baseUrl}/v1/nominations`, { headers })).json();
  assert.ok(!nominations.some((n) => n.place_id === candidate.place.id), "the winner's Nomination closed");
  const visits = JSON.parse(runWrangler([
    "d1", "execute", "DB", "--local", "--persist-to", persistDir, "--json",
    "--command", "SELECT place_id, date FROM visit",
  ]))[0].results;
  assert.deepEqual(visits, [{ place_id: candidate.place.id, date: "2026-12-07" }]);
});

test("sign-in attempts for many emails from one client answer 429 over the client limit", { timeout: 600_000 }, async () => {
  let attempts = 0;
  let response;
  do {
    attempts += 1;
    response = await signIn(`guess-${attempts}@example.test`, "guess");
  } while (response.status === 401 && attempts <= 20);
  assert.equal(response.status, 429, `after ${attempts} attempts`);
  assert.equal((await response.json()).code, "rate_limited");
});
