# Proposal: writes that are safe to send again, on Mikoshi's side

A proposal to Mikoshi, whose clone here is read-only. It was written at step 5 of
[0008](../decisions/0008-foundation-corrections.md), when the client began to carry an `Idempotency-Key` on every JSON
write and an `If-Match` where it holds a version. Mikoshi at `ce3a365` reads neither, so today they do nothing.

## What the server offers today

Read from the clone: the only request headers any route reads are `Content-Disposition` (item create) and
`Last-Event-ID` (events). No record carries a version, and the only `ETag` is on an item's content, a read.

| Write | Route | A second one |
|---|---|---|
| Make a session | `POST /api/contexts/{id}/sessions` | makes a second session |
| Send a message | `POST /api/contexts/{id}/sessions/{s}/messages` | queues and answers it twice; the server mints its id |
| Decide calls | `POST .../sessions/{s}/decisions` | refused, 409: nothing waits |
| Keep a session | `PUT` and `DELETE .../sessions/{s}/saved` | changes nothing |
| Save an answer | `POST .../sessions/{s}/analyses` | saves a second analysis |
| Add a rule | `POST /api/contexts/{id}/rules` | adds a second rule |
| Remove a rule | `DELETE /api/contexts/{id}/rules/{rule}` | refused, 404 |
| Make a context | `POST /api/contexts` | refused, 409, for its name, which the client can't tell from a real clash |
| Rename, move | `PUT /api/contexts/{id}`, `POST .../move` | changes nothing, but the last writer wins: no version |
| Delete a context | `DELETE /api/contexts/{id}?confirm=N` | refused, 404; `confirm` checks a count, not a version |
| Place, withdraw | `PUT` and `DELETE /api/contexts/{id}/items/{item}` | changes nothing |
| Delete an item | `DELETE /api/items/{id}` | refused, 404 |
| Retry an ingest | `POST /api/items/{id}/ingest/retry` | refused, 409 |
| Upload | draft-ietf-httpbis-resumable-upload-16 | each append is conditional on `Upload-Offset`; completion is idempotent on the upload's id; a second create leaves an empty upload that expires |

## What the client does until then

It never sends a write again by itself once any of it may have reached the service, whatever the table says of a
second one (`mikoshi-state`'s `Service::change`): what became of it is read, or said not to be known. A message with no
answer goes back to where it was written, with a notice that it may have arrived, and the session is read again until
it shows the message or a few reads have not (`a_message_with_no_answer_that_arrived_after_all_leaves_the_draft_again`).
A rename or a move reads the context first and compares, which leaves the moment between the read and the write open.

## The proposal

1. **Keep the keys,** after the IETF HTTPAPI draft "The Idempotency-Key HTTP Header Field": for every `POST` above,
   store the key (a Structured Field String, so in quotes), a fingerprint of the request, and the answer, for at least a day, scoped to the caller. A key seen
   again with the same request is answered with the stored answer and does nothing; with another request, 422; while
   the first is still running, 409. A missing key on a route that requires one, 400. For a message, the stored answer
   is the queued message or the answer's opening events up to `message_started`, so that a client that reconnects reads
   the rest from the session.
2. **Or, for a message alone, a client-minted id:** the body carries the message's id, a UUID, under a unique
   constraint on the session's messages. A repeat finds the message and answers as the first did. It is the smaller
   change, and the one that needs no store, but it covers one route; sessions, analyses and rules need the same, each.
3. **Versions on contexts,** RFC 9110's conditional requests: a context read answers an `ETag`, its row's version, and
   a rename, a move and a delete take `If-Match`, refusing with 412 when the context has changed. The client already
   reads an `ETag` (`Client::get_tagged`) and sends an `If-Match` (`Write::expecting`), and tells a 412
   (`Error::is_stale`). That closes the moment between `mikoshi-state`'s read and its write, and nothing more: the
   client still compares what the person saw, a row of a list, with the context as read. For that comparison to give
   way too, a list has to carry each context's version, so the version is better a field of the context, with the
   `ETag` made from it.

What it changes in the client: the convention in `mikoshi-state`'s `Jobs`, that a state must not stop wanting a write in
flight (issue 40), becomes safe by the protocol once the key is kept in the request the state waits on, and the reads
that look for a message with no answer are no longer needed.

The client's half is tested against `native-fixture`'s `ledger`, which keeps keys and versions as proposed here:
`native-http`'s `writes` tests.
