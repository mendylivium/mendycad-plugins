---
name: piping
description: How to run pipes between equipment in an assembly with the Routing plugin - ports, routes, valves, tees, fittings and the cut list. Read it before making or changing piping.
---

# Piping with Routing

Work in an assembly. Lengths are mm, up is +Y.

## Ports

A route starts and ends at **ports**: a place, a direction out of the part, a size and a kind.
`get_state` lists the ports of each component. Kinds: `flange` (a flange is bolted to it) and
`pipe` (a pipe is welded to it). Sizes: `DN15` to `DN200`, or `NPS 1/2` to `NPS 8`. A port of any
other size is an error with **size** "As the port": say which size to use, and tell the user.

- Equipment without ports: open its part and give it some with `set_ports`, for example
  `{"ports": [{"name": "outlet", "at": [0, 250, 0], "direction": [0, 1, 0], "size": "DN50", "kind": "flange"}]}`.
  `at` is the middle of the flange's face, `direction` points out of the part.
- No equipment yet: `plugin_routing_equipment` makes a simple pump or tank with ports.

## A route

`plugin_routing_route` with `points`: the place of the first port, then of the last. Give the
exact coordinates of the ports, so that the route is connected to them. That is all it needs:

- **auto** (on) finds square ways out of each port, round the components between them where there
  is room; **solution** 2, 3, ... takes the next one. Points between the ports lead it elsewhere.
- **least** (50): between two fittings the pipe is at least this long, or there is none and they are
  welded to each other. 0 allows any length.
- With auto off the pipe goes straight from point to point, at any angle up to 150°. Elbows are sold
  in 45° and 90°: the answer warns of others.
- **size** "As the port" takes the size of the port. A port of another size gets a reducer.
- **valves** and **tees** are points on the pipes; the pipe is cut for them. They keep their distance
  from the nearer end of their pipe when the route changes. A tee has a port named
  `branch`: start the next route there. `branch_turn` turns it round the pipe, from up.
- **bolts** (on): a set of bolts, washers and nuts at each joint of two flanges, one component for
  each joint, named by its size and count for the bill of materials.
- **stock** 6000 splits longer pipes; **gap** leaves room for the weld root.

A route follows the components its points are on. Do not move its pipes: change the route, with
`feature: "Route1"` and only the inputs that are to be others.

Read the message it answers with. A line with `Warning:` is something that cannot be bought or
built as it is: change it, or tell the user.

## Fittings

`library_items` puts flanges, valves, tees, reducers, elbows and caps on a port, with the flanges
they need. Then start the next route or fitting at the new open port.

## After it

1. `plugin_routing_check` tells where pipes run into something. Try another `solution`, or a point
   that leads the pipe round.
2. `plugin_routing_cutlist` writes the cut lengths, masses and fittings to a CSV file.
