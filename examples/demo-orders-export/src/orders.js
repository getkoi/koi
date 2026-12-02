// Sales orders, as the orders page lists them: filtered by date, then paged.

export const orders = [
  { id: "A", customer: "Lima Farms", placedOn: "2026-11-02", amount: 120.5 },
  { id: "B", customer: "Ota, Sato & Co", placedOn: "2026-11-03", amount: 89.9 },
  { id: "C", customer: "Harbor Tea", placedOn: "2026-11-06", amount: 42 },
  { id: "D", customer: "Lima Farms", placedOn: "2026-11-12", amount: 15.25 },
];

/** One page of the orders placed between `from` and `to` (inclusive, YYYY-MM-DD). */
export function listOrders({ from, to, page = 1, pageSize = 2 }) {
  const inRange = orders.filter((o) => o.placedOn >= from && o.placedOn <= to);
  const start = (page - 1) * pageSize;
  return { items: inRange.slice(start, start + pageSize), total: inRange.length };
}
