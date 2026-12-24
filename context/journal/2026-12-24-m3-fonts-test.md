# 2026-12-24: a test that measured the machine

**Main's run at b5d3113 failed on Windows, by one test of 588,**
`fonts::faces_resolved_on_their_own_thread_are_those_resolved_where_asked`. The program waits two seconds for the
system's faces and then draws in the shipped ones, and says so; the run's log has that line. The test asked for the
system's faces within that time, on a runner that took longer. The test now
waits a minute, by the function that `start` itself calls, and holds what comes back. The other test of `resolving`
holds that the wait isn't given up before its limit and that the shipped faces stand in; how soon after, it no longer
holds, since any bound by the clock can be broken by a machine that stalls. What is said on the standard error names the
limit that was waited, where it always named two seconds.

What the two seconds are worth to a person on a cold Windows machine isn't known: issue 167.

**A rule for the lead** came of the drafts' review, on the evening before: look for a decision before a brief changes how
the program answers a person ([leading](../leading.md), and the row in [factory](../factory.md)).
