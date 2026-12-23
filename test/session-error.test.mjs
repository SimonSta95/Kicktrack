import test from "node:test";
import assert from "node:assert/strict";
import { isSessionExpiredError } from "../src/lib/session-error.ts";

test("only the expired-session code triggers a session check", () => {
  assert.equal(isSessionExpiredError({ code: "SESSION_EXPIRED", message: "x", status: 401 }), true);
  assert.equal(isSessionExpiredError({ code: "KICKBASE_HTTP_ERROR", message: "x", status: 403 }), false);
  assert.equal(isSessionExpiredError(new Error("SESSION_EXPIRED")), false);
  assert.equal(isSessionExpiredError(null), false);
});
