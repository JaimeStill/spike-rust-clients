# M4: a denial with a ticked box (branch `m4-denied-box`)

The night's walk of decisions failed on main at 45b82c5f: "it was taken for call-5/c1, which nobody decided so", after 72 steps, seed 20261229. **The walk's model was wrong, and the app was not.** Nothing
went out that the person hadn't seen.

**What had happened,** by the 72 steps replayed one by one: the person denied a call and ticked "always" beside that. Somebody moved the sub-agent's context. Then the person approved the other call, which
sent both. What went out was an approval without "always" and a denial with its note. A denial adds no rule. The model compared the rule all the same, on every call whose box was ticked, and the
rule named another place by then.

**It came with one press deciding** (394, be89e252). Until then the box stood only beside an approval, and Deny emptied it. Since then it stands beside both, and the app lets a denial go whatever its box says, which
is right. The model wasn't told.

**What would have hurt a person** is an approval for "always" that goes with a rule for the new place, where the screen had said the old one. It doesn't go: between the read that a press waits for and the
send, `check_ticks` compares each such approval with what the person was told. In the same 72 steps with the box ticked on the approved call, nothing went out.

| Rule | Decided by, in `deciding.rs` |
|---|---|
| A denial goes as it was made, whatever its box would add by then | `a_denial_goes_as_it_was_made_whatever_its_box_would_add_by_then` |
| No approval goes with a rule for a place that the person wasn't told of: ticked on either call, or denied first and turned round, with the new place's rules read or not | `an_approval_for_always_never_goes_with_a_rule_for_a_place_that_nobody_was_told_of` |
| Where the client has heard of the move, the box beside a denial is empty before that can become an approval | `a_box_beside_a_denial_is_emptied_before_that_can_become_an_approval` |

**The mend:** the model compares the rule only where an approval for "always" goes out. It still compares the call itself, its tool and arguments, though only its two ids are sent: that finds another call which took
the same id.

## Evidence

- The first test failed before the mend with the night's own words. The two others passed before it and after: the app needed no change.
- Planted, with the mended model: without `check_ticks` before the send, the second test, an older one and the ordinary long walk fail. With a denied call's box never emptied, the third test alone fails, and nothing
  wrong goes out, since `check_ticks` holds it still.
- The night's seed on the mended model: passed in 86 s, 56,842 sent.
- **On the build of the 28th (e890c87e),** which a person uses: with the box ticked on an approval and the context moved, nothing goes, in four ways, and one that is denied and approved anew goes without "always". A
  denied call with a ticked box can't be made there. The night's seed passes there too; it draws other walks, since the steps on offer were others.

## Left

- Where the client knows the new place's rules already, a denial with a ticked box is held back, though it adds no rule. It is safe and costs a press ([428](https://github.com/JaimeStill/spike-rust-clients/issues/428)).
