---
name: piping
description: How to run steel or glued PVC pipes between equipment in an assembly with the Routing plugin - ports, routes, valves, tees, fittings and the cut list. Read it before making or changing piping.
---

# Piping with Routing

Work in an assembly. Lengths are mm, up is +Y.

## Ports

A route starts and ends at **ports**: a place, a direction out of the part, a size and a kind.
`get_state` lists the ports of each component. Kinds: `flange` (a flange is bolted to it), `pipe`
(a pipe is welded or glued to it) and `socket` (a plastic pipe goes into it: the place of the port is
where the pipe stops inside). Sizes: `DN15` to `DN200`, or `NPS 1/2` to `NPS 8`; for plastic pipe its
outside diameter, `d16` to `d160`. The `depth` of a `flange` port is how thick that flange is, for the
length of its bolts; without it, it is as thick as flanges of its size are. A port of any
other size is an error with **size** "As the port": say which size to use, and tell the user.

- Equipment without ports: open its part and give each place a **Connection Point** (Mendy CAD 0.23 or
  later), which follows the part: `add_feature` with `{"Extra": {"ConnectPoint": {"at": {"Face": [x, y, z]}}}}`, a
  point on the flat face of a flange or in the cylinder of a socket, or `{"Edge": [x, y, z]}` on the round edge of a
  nozzle. The kind, size and depth are proposed from the model: check them in `get_state`. `"both": true`
  gives the other end of a valve one, too. The user has it under Reference Geometry.
- Or type them with `set_ports`, for example
  `{"ports": [{"name": "outlet", "at": [0, 250, 0], "direction": [0, 1, 0], "size": "DN50", "kind": "flange"}]}`.
  `at` is the middle of the flange's face, `direction` points out of the part.
- No equipment yet: `plugin_routing_equipment` makes a simple pump or tank with ports.

## A route

`plugin_routing_route` with `points`: the place of the first port, then of the last. Give the
exact coordinates of the ports, so that the route is connected to them. A point on a face of a part
that has ports takes the free port of it that gives the shortest way with the fewest elbows; the
answer says which, and it stays that one. A port another route goes to is not free. That is all it
needs:

- **auto** (on) finds square ways out of each port, round the components between them where there
  is room; **solution** 2, 3, ... takes the next one. Points between the ports lead it elsewhere.
- **least** (50): between two fittings the pipe is at least this long, or there is none and they are
  welded to each other. 0 allows any length.
- With auto off the pipe goes straight from point to point, at any angle up to 150°. Elbows are sold
  in 45° and 90°: the answer warns of others.
- **slope** (0, in %) is for drains. Give points as if the pipe were level; it falls by this much from
  start to end. An open end goes down with it. An end on a port stays: an upright leg takes up the fall,
  or the answer tells how much lower the port has to be. Glued elbows allow up to 3 % at a drop.
- **size** "As the port" takes the size of the port. A port of another size gets a reducer.
- **valves** and **tees** are points on the pipes; the pipe is cut for them. They keep their distance
  from the nearer end of their pipe when the route changes. A tee has a port named
  `branch`: start the next route there. `branch_turn` turns it round the pipe, from up.
  `branch_turns` gives each tee its own, in the order of `tees`: "0, 90, -45".
- A valve or a tee of the library (`library_items` with its item and `at` on the middle of a pipe) goes
  into the route of that pipe, as a point more of **valves** or **tees**. It keeps its own type, in the
  size of the pipe. Deleting the component closes the pipe again.
- **flanged** are points on the pipes where they have to come apart again, beside a pump or a filter: the
  pipe is cut, and gets two flanges with their gasket and bolts. `flanged_type` "Weld neck" or "Slip-on" for
  steel. A weld neck flange, slip-on flange or flange adapter of the library that is put on the middle of a
  pipe does the same.
- **saddles** are points where a clamp with a branch goes round the pipe, which is drilled and not
  cut: for a small branch on a big line, or on one that is there already. The branch is at most three
  quarters of the pipe. `saddle_size` (steel) or `glued_saddle` (plastic) is its size, `saddle_turn` or
  `saddle_turns` its angle from up. Its port is named `branch`, as that of a tee.
- **paint** true with **color** "#2f7fd6" gives the pipes and fittings of the route a color, to tell
  one line from another. Valves, clamps and bolts keep theirs.
- **network** "Drain" is a name for several routes and fittings: they are one group of the assembly,
  that can be hidden, colored and drawn alone (`component_group`, `only` of `drawing_view`,
  `drawing_group_sheets`).
- **gasket** (3) is how thick the gasket at each joint of two flanges is, with a part and a row of its
  own. The faces stand that far apart and the pipes are cut for it. 0: none. Equipment that is mated to a
  flange by hand has to stand as far off.
- **bolts** (on): bolts, washers and nuts at each joint of two flanges, in the next length that is sold.
  **bolt_rows** "One set for each joint" is one component for each; "Bolts, nuts and washers" gives each of
  them a component and a row in the bill of materials. The cut list counts them one by one either way.
  **bolt_material** "Stainless steel A2-70" is written in their names, as `Bolt set M16 x 90, 4 pcs, A2-70`.
  **bolt_size** "M12" and **bolt_length** "80 mm" (or "3 1/4 in" for bolts in inches) take the place of the
  automatic ones: leave these out unless the user asks for some. One that does not go through the holes, or
  is too short, is an error that says what fits.
- **stock** 6000 splits longer pipes; **gap** leaves room for the weld root.

A route follows the components its points are on. Do not move its pipes: change the route, with
`feature: "Route1"` and only the inputs that are to be others.

Read the message it answers with. A line with `Warning:` is something that cannot be bought or
built as it is: change it, or tell the user.

## Glued PVC-U

**standard** "PVC-U, PN16" or "PVC-U, PN10" makes the line of plastic pipe with glued fittings.

- **glued_size** is the outside diameter; "As the port" takes d63 for a DN50 flange, and so on.
- The cut lengths go from stop to stop inside the sockets: they are what is sawn.
- **glued_start**, **glued_end**: "As the port" puts a flange adapter, a collar with a loose flange, on
  a flanged port.
- Elbows, 45° or 90° only: another angle is an error. Lead the pipe with a point more.
- Between two fittings there is always a pipe, as long as the two sockets are deep. If it does not fit,
  the answer says so: move the points apart or take another **solution**.
- **valves** are union ball valves. **stock** makes long pipes of several. **joints** "Socket on
  the pipe" (the default): each is glued into the socket the next one has from the factory; its length is
  all of it, with that socket. "Coupling": cut ends in a sleeve, as after a repair.
- The fittings are measured differently by each maker. The command `plugin_routing_range` gives the user a
  range file of their own, which updates leave alone: the measures of the maker can be put there, as `socket`, how deep the pipe goes into the next one. Say so
  when exact cut lengths matter.
- The same file has `ref`: the codes of the shop, for each size and fitting. They become the part
  numbers (`PartNo`) in the bill of materials and stand in the cut list. Once some are filled in, the answer
  warns of articles without one and of a code that stands at two articles. Do not make codes up.

## Fittings

`library_items` puts flanges, valves, tees, reducers, elbows, couplings and caps on a port, with the flanges
they need. Then start the next route or fitting at the new open port.

## After it

1. `plugin_routing_check` tells where pipes run into something. Try another `solution`, or a point
   that leads the pipe round.
2. `plugin_routing_cutlist` writes the cut lengths, masses and fittings to a CSV file.
