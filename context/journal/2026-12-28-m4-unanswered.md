# A create that gets no answer, in every order

2026-12-28, branch `m4-unanswered`, for the critical base "What a person writes or changes is neither lost nor sent twice", after [the orders](2026-12-28-m4-orders.md).

- **What becomes of the create is one more dimension of `orders`:** it is made, refused with 503, lost before anything was made, or made and never heard of. The next act can be the same
  create again too. 384 meetings, 1.5 seconds. In each, the service is asked for the first create once, and once more only where the person sends one again and may: 56 times,
  half of them the same name.
- **What arrives at the service is counted too,** as contexts of each name at the end. Made and never heard of, and then sent again, it is there once: the service refuses a
  second of the same name beside it. Where it was lost and the person did no more about it, the notice that nobody knows is still there.
- **A connection of the stand-in that fails now fails its test** (`native-fixture::server`). A panic on its thread was printed and changed nothing, so that a check made there held
  nothing, which the first review of this found in `orders`. Over the tests of `native-http`, `native-open`, `mikoshi-domain`, `mikoshi-state` and `mikoshi-app` one turned red:
  `filter a_time_is_shown_and_typed_in_the_persons_own_zone` had searched by "no earlier than", which the stand-in didn't know, so every such search there had broken off unseen.
  It knows that now.
- **Seen to fail:** with a change that is sent again by itself where no answer came, it fails at the first meeting of a lost create.
- **`neither_the_return_nor_a_person_who_tries_again_sends_a_change_again` is gone,** and the 200 ms that it slept. It showed one order of these. What only it had is that the reads failed
  as well and came back; nothing ties a change to that, since a change isn't among what is tried again (`Service::read` alone does that).
- **In use, a look at what became of a change waits a quarter of a second,** as any read for which an event asked. The test sets that to nothing.
- **From issue 76's review:** `a_copy_holds_no_more_than_a_block_of_the_file` copies from a pipe whose end hasn't come, and finds the first 4 MiB written already. Without that limit it fails.
- **`cargo mutants` on `file.rs` once more,** at d81e103d, after issue 76: 113 changes, 6 missed, and those are the ones that [its record](2026-12-28-m4-file-tests.md) names as left.
