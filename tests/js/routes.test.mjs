import assert from "node:assert/strict";
import { test } from "node:test";
import { DEFAULT_ROUTE, ROUTES, findRoute, hashForRoute, routeIdFromHash } from "../../src/scripts/routes.js";

test("route ids are unique", () => {
  const ids = ROUTES.map((r) => r.id);
  assert.equal(new Set(ids).size, ids.length);
});

test("every unavailable route documents its phase and release", () => {
  for (const route of ROUTES.filter((r) => !r.available)) {
    assert.ok(Number.isInteger(route.phase), `${route.id} phase`);
    assert.match(route.release, /^\d+\.\d+\.\d+$/, `${route.id} release`);
    assert.ok(route.summary.length > 0, `${route.id} summary`);
  }
});

test("module labels use the official spelling", () => {
  const labels = ROUTES.map((r) => r.label);
  for (const expected of ["CareClean", "CarePrivacy", "CareStartup", "CareUninstall", "CareStorage", "CareMonitor", "CareRepair"]) {
    assert.ok(labels.includes(expected), expected);
  }
});

test("known hashes resolve to their route", () => {
  assert.equal(routeIdFromHash("#/clean"), "clean");
  assert.equal(routeIdFromHash("#/settings/"), "settings");
});

test("unknown, empty or malicious hashes fall back to the default", () => {
  for (const hash of ["", "#", "#/", "#/nope", "#/../etc", "#/clean?x=1", "#/<script>", undefined, null, 42]) {
    assert.equal(routeIdFromHash(hash), DEFAULT_ROUTE, String(hash));
  }
});

test("hashForRoute round-trips and rejects unknown ids", () => {
  for (const route of ROUTES) assert.equal(routeIdFromHash(hashForRoute(route.id)), route.id);
  assert.equal(hashForRoute("bogus"), `#/${DEFAULT_ROUTE}`);
  assert.equal(findRoute("bogus"), null);
});
