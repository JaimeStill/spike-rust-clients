# 0018: One design, then devices

Settled on 2026-12-28, from Jaime's review of the finished M3 client. It replaces the order of what is left, and ends the
part of [0007](0007-parity-first.md) that has the native client look like the web client.

## What the review found

The core is sound, and the app does what the web client does. But it looks and behaves like nine checkpoints built one after the other. Each was
held against the web client's screen of the same name, and nobody held them against each other. The tree and the lists
are drawn in two styles. Download is a button beneath a PDF, a link above a picture, and a button inside a video's frame. The settings can be used by keys in
the way of Vim, and nothing else can.

## The decision

- **The design is settled before the app goes to more devices.** M4 is now one design for the whole app, M5 the review of the
  whole, M6 devices and installable releases, and M7 the standard ([milestones](../../context/milestones.md)).
- **Parity is of what a person can do, not of how it looks.** Every row of [parity](../../context/parity.md) must still pass, or differ with a reason that
  Jaime accepted. Layout, placement and keys are now ours to design.
- **Several layouts, one structure** (Jaime, the same day): "we don't want our layouts to be so dynamic that they don't have a consistent structure and
  identity. But we should have the ability to establish several well crafted layouts that users can select from to accommodate their preferences."
  - **What the lead proposed, and Jaime concurred with:** a short, closed list, chosen in the settings; a first layout that is good for a person
    who never chooses; nothing built for arranging the parts by hand; and which of the three stay is decided after use
    ([D15](../design-principles.md)).
  - **What is tried first:** one frame that all three are laid over, so that a screen is written once. It is being probed, and nothing is built. If
    it doesn't hold, there are fewer layouts, or Jaime weighs what the others cost.
- **What Mikoshi's service lacks may be built in this project** (Jaime: "Any adjustments that would be beneficial for the Mikoshi service itself
  can be executed as part of this spike"). The work is done in the clone under `.agent/repos/`, on a branch, with the service's own tests, and runs on this project's own Mikoshi.
  Bringing it into Mikoshi's own repository is asked of Jaime each time.
- **The web client is brought into line with the Rust app once that is complete.** So each design choice is written down as it is
  made, in words that hold for both, in [the design principles](../design-principles.md).

## What no layout may change

Jaime wants several well-made layouts of the whole app to choose from in the settings, over one structure. They are a short, closed list: a person
picks one by its name, and drags, docks or arranges nothing. So that the app stays one app, a layout says where the parts stand and nothing else. These are the same in each:

1. **The parts and their order:** navigation, list, content, chat. Tab and a screen reader go through them in that order.
2. **The row,** in every list.
3. **The actions on a thing,** the same ones in the same order. Where there is little room their words become pictures, and none is left out.
4. **Content and Details** of an item, with nothing around the content but its own controls.
5. **Where an approval is decided:** in the chat, at the call, shown whole. Never in a row, a notice or a menu.
6. **The keys,** which belong to the kind of control. F6 goes through the parts that are open.
7. **The header.**
8. **What the app can do.** Every list, action and place can be reached in every layout.
9. **Addresses, and Back.**
10. **Notices, dialogs, settings,** and what a screen reader is told.
11. **The phone,** where all layouts are the same.
12. **Colors, letters and spacing,** which are settings of their own.

## What it costs

- The two clients look different until the web client follows.
- Each layout that stays is checked with every new screen from then on. Bringing the web client into line grows with each of them too, and Jaime weighs
  that when choosing which stay.
- Devices come later, so a surprise there could undo design work. Against that, narrow windows, macOS and Windows stay in every check, and
  typing on a phone, the least known part, gets a day's trial early in M4.
