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
| Whether a service can | A test that only reads: this experiment's own was older then and was told so, and the one at d9cb1e7 finds. It is `live::what_was_said_is_found` now |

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

### After the review of the state's part at 7f60f5d2

1. **A search that took too long is left alone** as the list comes back, as contexts change, and after missed events. Reload may try it, and so may "more".
2. **`Command::ShowedTurn(number)` clears `turn_sought`,** once the chat went there. The number of an earlier press clears nothing.
3. **`Found::is_cut` says that the list ended at 1,000.**
4. `what_happens_to_a_chat_happens_to_what_was_said_in_it` asserts before anything is read again, and has a chat that the person deletes here.
5. `awaited_said` sends `found.by`.
6. The page of `state/conversations.rs` says what the code does.
7. **Owed by the screens:** where no name is found and the passages failed, a person who listens hears nothing. The failed row carries it.
8. **A service without the route is told of once,** and not at each return to the list.

Evidence: 13 tests of `said`, five of them failing in one or more of three builds with planted faults.

**One test failed once on this branch, and which one isn't known** (638 of 639, at 09:25; the name wasn't kept). It didn't come back: five whole
runs, two with 32 jobs; 25 repeats of the tests that read a clock; nine of the walks. The search for it found that a walk wasn't the same walk
again by its seed: the open branches of a tree were read in the order of a hash. They are in the order of their ids now
(`tree::the_branches_are_read_in_the_same_order_each_time`), and nobody can say whether that was it. The branch hadn't the walk's mend of that
night either.

### The walk of decisions renames a context

What always adds is said by a context's name, which can change where the call and its place don't. `Theirs::Rename` does that in the ordinary walk. The
rest of what is said can't change without another call or a move: the tool and the target are the call's own. The tools' list, which says
by what key a rule on a tool goes, changes only with the service. The walk fails without `check_ticks`, and where the client
doesn't heed a rename.

**It found that a client which hears no events sends an approval for always under the name from before.** The press reads the calls again, and not what
contexts are called. The rule is the same one by whichever name, on the same context, so the walk excuses exactly that and nothing else.

- **It stays so, and one more read at every press isn't worth it.** The service keeps a rule by its context's id (`chat_rule`), so a rule stays with the
  context that a person was shown, also where its old name was given to another meanwhile.
- **In one window the two names could contradict each other, and that is mended.** While the connection for events was lost, Reload read the tree's names again,
  and not those that a rule is told by. The tree then had the name on another context, and the box beside the call still said it of the one
  before. Reload reads both now (`decisions::what_always_adds_is_said_by_the_name_that_all_is_read_by_again`, seen failing before).

`Contents::look_again` went by a hash's order as the tree had, and so did what is asked for by it. It goes by the digests now
(`signals::contents_are_looked_for_again_in_the_same_order_each_time`, seen failing before).

## The real service has it since 2026-12-29

This experiment's own Mikoshi runs d9cb1e7a. So the live tests take no older service any more:
`live::chats_are_found_by_a_word` and `live::what_was_said_is_found` in `mikoshi-domain` pass, and so does
`live::finding::a_chat_is_found_by_its_name_and_its_contexts` in `mikoshi-state`, for that run beneath the context `isolated`, by a change to
the test that wasn't kept. It left nothing there.
