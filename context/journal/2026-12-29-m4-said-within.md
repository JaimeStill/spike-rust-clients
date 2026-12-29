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

## The state's part (branch `m4-said-state`, which goes in with the screens)

- **What was said is asked once the names have answered, also where they failed.** It is kept beside them with the words it was asked by.
  An answer to other words is dropped, and what the words before found stays until the names of the new ones show, marked by its own words.
  Words that are typed, changed and typed again are looked for again: else their old answer had stood beside names that were still read,
  and "No chat was found." was told though something was. Reading the whole change showed it, and no test had.
- **What can't be looked for is told once and is no error:** a service without the route (not asked again until another may have come), a
  search that took too long (a person may try again; the client doesn't by itself), and a word of one character.
- **A chat that is deleted or renamed while an answer is on its way** has that answer read once more. A turn that is added has nothing read
  again, since that would be a search for each.
- **A found turn opens its chat with the turn to go to,** `State::turn_sought`, with a number that is another at each press.
- **An end to every list.** 1,000 turns are kept. A page that brings nothing new ends the list, so a service that goes in circles does too.
  The list's owner had read on by itself without a limit over empty pages, for every list; now one empty page stops it.
- **After the review of 421:** a turn is named by its chat and its number, where the chat alone had named several. The stand-in cuts a passage
  as the service does. Its test claimed a comparison with the service that isn't kept: it is now
  `the_stand_in_finds_what_was_said_the_latest_first_and_cuts_it`. A redirected message was right already, as a service shows one, and has
  a test. 1,000 letters of stars, quotes, brackets and other marks take 0.3 ms at most to clean, by 48 passages run once.

Evidence: the 13 tests of `said` in `mikoshi-state`, by eleven builds with planted faults. One of them hung where the limit on what is kept was
gone; it ends now.

### Owed by the state's part, from its review at 7f60f5d2, to be done with the screens

1. **Must: a search that took too long is repeated with nobody asking.** `Sayings::read_again` does it each time the list comes back, on every
   change of a context while one is chosen, and after missed events: five seconds of the service each time, and the sentence told anew. It
   leaves such a list alone then. Reload and "more" may try.
2. **The state clears `turn_sought` once the chat went there.** Else a screen that is made anew, by another layout, jumps back to that turn
   while an answer streams.
3. **`Found` says that the list was cut at 1,000,** so that no screen copies the number.
4. **`what_happens_to_a_chat_happens_to_what_was_said_in_it` passes by another cause than it names:** it reads again from a store that knows
   already. It asserts before `world.settle` then.
5. **`awaited_said` sends `found.by`,** and not a second copy of what is asked by.
6. **"Until these have answered" in `state/conversations.rs` isn't what the code does.** The code is right.
7. **Where no name is found and the passages failed, a person who listens hears nothing.** The screens' failed row carries it.
8. **A 404 is told again each time a person comes back to the list with words typed.** It is told once for each service: `show` reads again,
   and doesn't ask anew.
