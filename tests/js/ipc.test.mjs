import assert from "node:assert/strict";
import { test } from "node:test";
import { call, normalizeError } from "../../src/scripts/ipc.js";

test("normalizeError keeps structured backend errors", () => {
  assert.deepEqual(normalizeError({ code: "invalid_input", message: "bad" }), { code: "invalid_input", message: "bad" });
});

test("normalizeError handles strings, Errors and junk", () => {
  assert.deepEqual(normalizeError("boom"), { code: "unknown", message: "boom" });
  assert.deepEqual(normalizeError(new Error("oops")), { code: "unknown", message: "oops" });
  for (const junk of [null, undefined, 5, {}, "", { code: 1 }]) {
    assert.equal(normalizeError(junk).message, "Something went wrong.");
  }
});

test("call rejects with code 'unavailable' outside the desktop shell", async () => {
  await assert.rejects(() => call("get_app_info", {}, {}), { code: "unavailable" });
});

test("call returns the backend value", async () => {
  const fake = { __TAURI__: { core: { invoke: async (cmd, args) => ({ cmd, args }) } } };
  assert.deepEqual(await call("get_app_info", { a: 1 }, fake), { cmd: "get_app_info", args: { a: 1 } });
});

test("call normalizes backend failures", async () => {
  const fake = {
    __TAURI__: {
      core: {
        invoke: async () => {
          throw { code: "internal", message: "nope" };
        },
      },
    },
  };
  await assert.rejects(() => call("x", {}, fake), { code: "internal", message: "nope" });
});
