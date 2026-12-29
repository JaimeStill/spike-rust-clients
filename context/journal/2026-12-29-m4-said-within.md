# M4: What was said in the chats, the client's call (D31, branch `m4-said-within`)

The service's half is in [another file](2026-12-29-m4-said.md). This is the client's, as far as nobody meets it: the call, what it
finds, and the stand-in for the service. The state's part goes in together with the screens.

- **`Sessions::said`** asks by the same words and context as the list of chats does. Words of one character alone aren't sent. A service
  without the route is known by its 404 (`Lack::FindSaid`), and a search that it ended for its length by a 504 (`took_too_long`).
- **A passage is cleaned once, as it is read.** What makes one line of an answer's beginning did it already for whole Markdown, and both use
  that now. A passage needs more: it is one line, so a heading's marks stand in its middle, and the service's cut can leave half of a pair
  of stars, of a link, or of what is cited. Halves are left out only on a side where it was cut: a person's own stars stay.
- **A word can be found that the passage no longer shows,** as one in the address of a link. Then nothing in it is marked.

## Evidence

| What | How it was seen |
|---|---|
| The call and the cleaning | `chat::what_was_said_is_looked_for_by_words_and_a_context`, `a_passage_reads_as_what_was_said_does`, `the_words_that_were_looked_for_are_marked_where_they_stand` and `the_stand_in_finds_what_was_said_as_the_service_does` in `mikoshi-domain`, by eight builds with planted faults |
| The real service at d9cb1e7, started apart, with chats made up for it | A test that wasn't kept: a word in a long answer, in Japanese, in a context and beneath it, and 23 turns over three pages, each once |
| Whether a service can | `live::what_was_said_is_found_or_the_service_is_known_to_be_older`, which only reads: this experiment's own is older and is told so, and the one at d9cb1e7 finds |
