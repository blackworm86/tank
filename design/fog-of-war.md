# Fog of war

These are the director's decisions of 2026-12-06. The old sheet hanging over the map is gone. The fog is now painted
on the world itself.

## Rules

1. **Cells.** The map is cut into 1 m cells (`CELL_M`, src/systems/fog.rs). Each cell is in one of three states,
   recomputed after each look of the fog (`view_states`, src/presentation/fog_view.rs):
   - **seen**: an eye of ours sees the cell now, or 6 of its 8 neighbours are seen (this leaves no pinholes);
   - **memory**: the cell was seen before and nobody watches it now;
   - **never**: nobody of ours has ever seen the cell.
2. **Edges step along the grid.** The states go to the GPU as one texel per cell, sampled nearest. Every edge,
   seen/memory and memory/never, is a sharp grid step. There is no blur and no gradient.
3. **Seen** cells are drawn in full colour, as they are now.
4. **Memory** cells are drawn as they were when last seen. Their colour is desaturated (`fog_mem_desat`), darker
   (`fog_mem_dim`) and slightly cold (`fog_mem_cool`).
   - Enemy units are not drawn there.
   - A change in a memory cell appears only when the cell is seen again. This applies to:
     - voxels removed or added (collapses, craters, rubble);
     - props destroyed (they stay drawn as a ghost until the cell is seen);
     - wrecks burning;
     - trees felled;
     - wires cut.
5. **Never seen** cells are solid black (`fog_unknown`, where 1 is solid). Nothing standing there is drawn: no voxels
   of buildings or works, no trees, no props. The minimap follows the same rule: black for never seen, grey for
   memory.
6. **Edge line.** A light line one voxel wide is drawn on the seen side of the seen/memory edge (`fog_edge` 0.35;
   0 turns it off). It was tried against no line and reads better: the pockets of memory behind buildings stand out
   from brown roads of the same darkness.
7. **Buildings are seen whole.** The fog's rays stop on a building's walls, so the cells inside it (its roof seen from
   above) are never reached. A building's footprint therefore takes the best state of its cells: a wall seen shows the
   whole building, and a wall remembered remembers the whole building (`whole_buildings`).

All the numbers are in `data/base/rules/sight.toml`.

## How the freeze works

- **Voxels.** A changed grid cell of the voxel world whose footprint holds no seen fog cell is held (`HeldCells`),
  and the GPU keeps its old bricks. The cell is sent to the GPU once a fog cell under it is seen.

  One exception: if another cell needs the GPU brick slot that a held cell still uses, the held cell is sent too.
  This is rare, and it keeps the GPU's copy coherent.
- **Props, trees and wires** are meshes with the fog material (`FogMat`). They keep their old state, or stay as a
  ghost, until their cell is seen.

## Evidence

- `production/qa/evidence/nebbia-vista.png`: the seen/memory edge, with the line;
  `nebbia-vista-senza-linea.png` shows the same edge without it.
- `production/qa/evidence/nebbia-ricordo.png`: the memory/never edge.
- `production/qa/evidence/nebbia-crollo.png`: a building emptied of its voxels while in memory, still drawn whole;
  `nebbia-crollo-visto.png` shows the same building once the tank is set beside it: seen, it is drawn empty.
- The test `a_cell_in_memory_keeps_its_old_look_until_it_is_seen_again` in fog_view.rs.

To take the shots again, run:

```
RUSTLINE_FOG_SHOT=vista|ricordo|crollo|crollo-visto cargo run --features dev -- --seed 1796556948326299800 --shot <png>
```
