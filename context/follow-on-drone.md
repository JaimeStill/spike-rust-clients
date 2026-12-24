# Follow-on: a ground station for a drone

A project of its own, to begin once this one is complete (Jaime, 2026-12-24). Nothing here is built in this effort. It
is the first real user of three layers that this effort only keeps possible: sensors, geospatial, and 3D.

**Not yet checked.** What is said below of products, protocols and licences is general knowledge, not looked up. Models,
prices and rules are researched when the request for hardware is written, since they change quickly.

## Objective

A native program that shows a vehicle live on a map and in 3D, replays its flights, and sends it commands safely, built
on the crates that Mikoshi's client leaves behind. It answers one question: do those crates serve a second and very
different program, and what do they lack?

It succeeds when the same program, unchanged, follows a simulated vehicle, a recorded flight, and a real one.

## What each layer gets from it

| Layer | What the project makes us build |
|---|---|
| Device | A sensor board without an operating system: events out, commands in, fixed memory, a compact message format |
| Gateway | A small Linux computer near the device: stores and forwards when the link is down, checks identity |
| Geospatial | A map with the track, the planned route and areas not to enter; map data that works offline |
| 3D | Position and attitude over terrain; later a model built from the camera or from lidar |
| Interface | A surface that a program draws itself, which still says what is in it to the keyboard and to a screen reader |
| Services | The history of flights, their queries, and the same signals followed from the sensor to the screen |

## Principles

- **The vehicle is a closed loop.** Its flight controller keeps it in the air and has the last word, with the link down
  or a command late. No code of ours is needed for it to stay safe.
- **Reading comes before commanding,** and a simulator before hardware, at every stage.
- **A person with manual control is present** whenever a real vehicle moves. That person can always take over.
- **A command is safe to send twice,** or says that it isn't. One whose answer was lost is shown as unclear, never as
  done (as approvals and uploads are here).
- **Old data looks old.** A position says when it was measured, and one that has gone stale is never drawn as live.
- **Open interfaces before flight performance** when hardware is chosen.
- **Flight data and video are private** until someone entitled to says otherwise. A public repository holds simulated
  data only.

## Stages

Each ends in something a person can run.

| # | Stage | Needs | Done when |
|--:|---|---|---|
| 0 | **Probe:** receive a simulator's messages in Rust, and draw a surface of our own beside ordinary controls | Nothing | Both work, or we know why not |
| 1 | **Watch** a simulated flight: readings and a map | Nothing | It follows a flight whole, through a link that is cut and comes back |
| 2 | **Replay** a recorded flight, in 3D over terrain | Nothing | Any moment of a flight can be reached and is the same each time |
| 3 | **The bench:** real parts on a desk, without propellers | Bench kit | The same program shows real signals; our sensor board reaches the screen through the gateway |
| 4 | **Watch a real vehicle,** read only | Development drone, a pilot, permission | A whole flight is followed, and nothing was sent to the vehicle |
| 5 | **Command,** in the simulator first, then with a pilot | As 4 | Each command's outcomes, lost answers included, were tried in the simulator before any was sent to a vehicle |
| 6 | **Survey:** a model built from what was recorded | A better camera or lidar | A place is flown, and its model is measured against known distances |

Stages 0 to 2 cost no hardware, and are the demonstration that supports the request for it.

## Hardware

Asked for in steps, each justified by the stage before.

| Part | What to look for | Why |
|---|---|---|
| Flight controller | A board to the Pixhawk standards that runs PX4 or ArduPilot | Open and documented; the simulators run the same software |
| Onboard computer | A small Linux board, such as a Raspberry Pi or an NVIDIA Jetson | The gateway, in our Rust |
| Positioning | GPS with RTK, to centimetres | Maps and models can be trusted |
| Camera | Raw video and timestamps that we can read | Models need both |
| Sensor board | A microcontroller that Rust supports well | The device layer, kept apart from whatever flies the vehicle |
| Depth | Lidar, last | The best data for 3D, but expensive and heavy |

1. **Bench kit:** flight controller, Linux board, GPS, sensor board. No propellers, pilot or airspace.
2. **Development drone** on the same parts, so that the work carries over.
3. **A better camera or lidar,** once the software can use it.

## To find out before asking for hardware

- Rules of the buyer on where drones and their parts are made, which can rule products out.
- Who may fly for work, with what licence, where, and under whose insurance.
- What flight data and video may leave the building, and where they are stored.
- Current models, prices and support; whether each part speaks MAVLink, the autopilots' common message format.
- Licences, by [0003](../docs/decisions/0003-licenses.md): ArduPilot is held to be GPL and PX4 BSD. Either would run as
  a program of its own that we speak to by messages, never as a part of ours. Map data and terrain have terms too.
- How a link is authenticated, since a command to a vehicle must come from someone allowed to send it.

## What must be true of this effort first

- The interface's crates have graduated, and Mikoshi's client runs on them.
- The surface that a program draws itself has a place in the interface's design, though it isn't built.
- The standard (M6) is written, so that the second program tests it.

## First action

When this project closes: research the points above, choose the simulator, and run stage 0.
