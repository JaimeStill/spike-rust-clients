# 2026-12-24: a test that measured the machine

**Main's run at b5d3113 failed on Windows, by one test of 588,**
`fonts::faces_resolved_on_their_own_thread_are_those_resolved_where_asked`. The program waits two seconds for the
system's faces and then draws in the shipped ones, and says so; the run's log has that line. The test asked for the
system's faces within that time, on a runner that took longer. Both tests of `native-catalog`'s `resolving` now hold what
comes back, with a minute's room, and not how fast it came. With the faces dropped on their way, the first one fails.

What the two seconds are worth to a person on a slow machine wasn't looked at: there the first start may be drawn in the
shipped faces, as the program's own words say.

**A rule for the lead** came of the drafts' review: look for a decision before a brief changes how the program answers a
person ([leading](../leading.md)).
