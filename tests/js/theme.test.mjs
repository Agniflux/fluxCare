import assert from "node:assert/strict";
import { test } from "node:test";
import { THEME_KEY, loadPreference, normalizePreference, resolveTheme, savePreference } from "../../src/scripts/theme.js";

function memoryStorage(initial = {}) {
  const data = { ...initial };
  return {
    getItem: (k) => (k in data ? data[k] : null),
    setItem: (k, v) => {
      data[k] = v;
    },
    data,
  };
}

test("normalizePreference accepts only known values", () => {
  assert.equal(normalizePreference("dark"), "dark");
  assert.equal(normalizePreference("light"), "light");
  assert.equal(normalizePreference("system"), "system");
  for (const bad of ["", "Dark", "blue", null, undefined, 3, {}]) assert.equal(normalizePreference(bad), "system");
});

test("resolveTheme follows the OS only for the system preference", () => {
  assert.equal(resolveTheme("system", true), "dark");
  assert.equal(resolveTheme("system", false), "light");
  assert.equal(resolveTheme("light", true), "light");
  assert.equal(resolveTheme("dark", false), "dark");
});

test("preferences round-trip through storage", () => {
  const storage = memoryStorage();
  assert.equal(loadPreference(storage), "system");
  assert.equal(savePreference(storage, "dark"), true);
  assert.equal(storage.data[THEME_KEY], "dark");
  assert.equal(loadPreference(storage), "dark");
});

test("a corrupted stored value is ignored", () => {
  assert.equal(loadPreference(memoryStorage({ [THEME_KEY]: "<script>" })), "system");
});

test("storage failures never throw", () => {
  const broken = {
    getItem: () => {
      throw new Error("blocked");
    },
    setItem: () => {
      throw new Error("blocked");
    },
  };
  assert.equal(loadPreference(broken), "system");
  assert.equal(savePreference(broken, "dark"), false);
  assert.equal(loadPreference(undefined), "system");
});
