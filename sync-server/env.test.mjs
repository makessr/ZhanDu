import { test } from "node:test";
import assert from "node:assert/strict";
import { syncEnv } from "./env.mjs";

test("新前缀优先于旧前缀", () => {
  assert.equal(
    syncEnv("PORT", { ZDSHELL_SYNC_PORT: "9000", FINESHELL_SYNC_PORT: "8787" }),
    "9000",
  );
});

test("只有旧前缀时回退旧名", () => {
  assert.equal(syncEnv("PORT", { FINESHELL_SYNC_PORT: "8787" }), "8787");
});

test("两个前缀都没有时返回 undefined", () => {
  assert.equal(syncEnv("HOST", {}), undefined);
});
