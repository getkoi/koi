import { test } from "node:test";
import assert from "node:assert/strict";
import { listOrders } from "../src/orders.js";

test("the first page holds two of the week's three orders", () => {
  const page = listOrders({ from: "2026-11-02", to: "2026-11-08" });
  assert.deepEqual(page.items.map((o) => o.id), ["A", "B"]);
  assert.equal(page.total, 3);
});

test("the second page holds the third order", () => {
  const page = listOrders({ from: "2026-11-02", to: "2026-11-08", page: 2 });
  assert.deepEqual(page.items.map((o) => o.id), ["C"]);
});
