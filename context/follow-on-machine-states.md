# Follow-on: machine states

A project of its own, for after this one (Jaime, 2026-12-28). Nothing here is built in this effort. The spike looks at the idea in general. If it
graduates, it is used to build the configurations of real machines.

## Objective, in Jaime's words

"The ability to define different machine states that we can load between for different purposes. These machine states would include the
necessary packages, services, containers, directory data, etc. required for the server to run that particular configuration." Moving from one to
another happens over SSH "without the connection dropping", and without joining the private network again. "The core OS and its core configuration
would remain intact and separate from this layer. It would also be able to survive reboots in the event that any of the configuration details
[…] requires it."

What follows was worked out with Jaime in conversation. The approaches were looked up once, on the same day, and none has been tried.

## The parts

| Part | What it is |
|---|---|
| Base | The operating system, network, private network, SSH, accounts and drives. No state may touch it, and that is what keeps the connection |
| State | A declaration kept in Git: packages, services, containers, settings, and a folder for its data. It is written, not captured from a running machine, so it can be reviewed and built again |
| Switch | It runs on the machine itself and not in the SSH session. It leaves one state, enters the other and checks its health. Where that fails, or nobody confirms in time, it goes back by itself |
| Library | A store on another machine, from which states are copied |

## What the spike must find out

**Which layers a state may change, and which must never move.** The first guess:

| Never touched | Always the state's own | To be settled |
|---|---|---|
| Firmware, disk layout, the bootloader itself, network identity, SSH, accounts | Its packages, services, containers, settings and data | The kernel and its options, GPU drivers, firewall rules and routes, the container runtime |

**Five configurations, chosen for the boundary that each tests** and not for being needed first:

| Configuration | What it needs | What it tests |
|---|---|---|
| Inference server | The GPU, a high limit on its memory, large model files | Driver settings that are read only at boot, and data too large to copy at each switch |
| Build machine | Compilers, caches, many cores, no GPU | Packages on the host, and caches that outlast a switch |
| Kubernetes node | Its own network, firewall rules and container runtime | Whether a state can change the network without cutting off the person who switches |
| Host for virtual machines | The GPU handed to a guest | Two states that need different drivers for one device |
| Empty | The base alone | What each state leaves behind |

**How it is tried:**

- Every switch in both directions, with an SSH session open throughout. Then with a restart halfway, with a state that fails to start, and with the
  library turned off.
- After each, back to the empty state, and a comparison with a machine that never switched. A difference is a leak.
- In virtual machines first. What needs a GPU comes last, on real hardware.

## Storage

**A state runs from local disk. The library makes it portable, and nothing that runs or boots depends on the library.**

| Kind of data | Examples | Where it lives |
|---|---|---|
| Can be fetched again | Images, packages, models | In the library, with a local copy while a state needs it |
| Can't be replaced | Databases, what a state's own work made | Local, with a verified copy in the library when the state is left |
| Cache | Build output | Local alone, within a limit, and safe to delete |

- A state that isn't in use stays on its machine, so that going back to it is quick. When space runs short, what can be fetched again goes first, the
  longest unused before the rest. What can't be replaced is never removed without a person.
- The library keeps one copy of what several states share. A container registry and Nix's binary cache each do this for their own kind.
- The library is no backup.

## Approaches to compare

| Approach | What it gives | What to look at |
|---|---|---|
| NixOS | One configuration holds named variants, called [specialisations](https://wiki.nixos.org/wiki/Specialisation). They can be switched while running, and each has its entry in the boot menu | The running kernel stays until a restart into the variant. It replaces the operating system. For NVIDIA's DGX Spark there is a [community module](https://github.com/graham33/nixos-dgx-spark), which nobody here has tried |
| Nix on Ubuntu, by [system-manager](https://github.com/numtide/system-manager) | Declares services and files in `/etc`, and keeps the system that is there. 1.0 came out in January 2026 | Whether it can go back to the state before: one search didn't say |
| systemd on the system that is there | [Extensions](https://man.archlinux.org/man/systemd-sysext.8.en) lay files over `/usr` and `/etc`, and take them away again | Its manual says that extensions aren't suited to carry services, and points to portable services for those. While one is in place, `/usr` or `/etc` is read-only unless told otherwise. Switching and going back would be ours to write |
| [bootc](https://docs.redhat.com/en/documentation/red_hat_enterprise_linux/10/html/using_image_mode_for_rhel_to_build_deploy_and_manage_operating_systems/performing-soft-reboots-to-rhel-bootc-images) | The whole system is a container image. `/etc` and `/var` are kept through a switch, and a soft reboot restarts all but the kernel | It replaces the operating system, and each switch restarts at least everything that runs, so an SSH session wouldn't last |

For going back when the connection is lost, [deploy-rs](https://github.com/serokell/deploy-rs) has a "magic rollback" for NixOS, to be read before
one is designed.

If NixOS does most of it well, the best result may be little code of our own: good configurations, and a safe way to switch between them.

## Build little

Each stage is useful by itself, and the work may stop at any of them:

1. Containers, services and data.
2. Packages and settings of the host.
3. The kernel and what is set at boot, with an entry that is used once, so that a failed start goes back at the next one.

## Beside the other follow-ons

[Compute for tasks](follow-on-compute.md) decides where a task runs. This decides what a machine is ready for.

## To settle

- Who tells the rest of a system that a machine no longer serves what it served, such as a gateway in front of a model. That belongs to the switch,
  before the old state ends.
- Whether a switch is only ever a person's act, or may be asked for by a program.
- Which machines may never switch, such as the one that holds the library.
