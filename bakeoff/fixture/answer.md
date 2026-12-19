# Retention of shipment records

The three contracts agree on the **minimum period** but differ on *when it starts*. The short version: keep every record for seven years, counted from the date of delivery.

## What each contract says

1. The carrier agreement counts from the date of delivery.
2. The warehouse agreement counts from the date of invoice, which is usually later.
   - It excludes damaged goods.
   - It includes returns, see `section 4.2`.
3. The customs agreement names no starting date.

| Contract | Period | Starts |
|---|---|---|
| Carrier | 7 years | Delivery |
| Warehouse | 7 years | Invoice |
| Customs | 5 years | Not stated |

> Records shall be retained in a form that permits their reproduction without loss.

A query that finds the affected records:

```sql
SELECT id, delivered_at
FROM shipments
WHERE delivered_at < now() - interval '7 years'
ORDER BY delivered_at; -- the oldest first, with a comment long enough that this line must wrap or scroll
```

The warehouse text also covers accented and non-Latin names, such as Müller, Øresund, 東京倉庫, and Владивосток. See [the carrier agreement](item:carrier) for the full wording.
