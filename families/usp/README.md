# UltraScale+ tables

These tables come from Vivado 2026.2 bitstreams of the xczu7ev (ZCU104). Other UltraScale+ parts should use the same codes, but they are untested. No board has loaded these bitstreams. A position is `frame_bit`: the frame within the tile's column, and the bit counted from the tile's first bit.

| File | Content |
| --- | --- |
| `rows.json` | Changes to the tables of [Project U-Ray](https://github.com/f4pga/prjuray-db) at the revision it names. `replace` corrects nine rows that select the source of `CTRL_W5`. Upstream they contain the position `21_35`, which does not follow this choice. `add` gives the clock inversion of LUT memories, which has no upstream row, and the clock tiles `CMT_L` and `RCLK_*`. `inferred` holds clock rows that no test design has used. They follow from the pattern of the others and are not tested. |
| `block-fields.json` | DSP48E2, RAMB18E2, RAMB36E2 and URAM288, with URAM288_BASE as a URAM288 without a cascade. For each site of a tile, each position names the settings that decide it, and the values that set or clear it. `initial_values` is the stored order of `INIT` and `SRVAL` for each read width. The `in use` entries are positions that show which sites are occupied. |
| `manager-fields.json` | Positions that are always set with a used MMCM or PLL. The settings themselves are computed by the harness file `ultrascale_plus/manager_model.py`. |

`block-fields.json` uses the settings as the block stores them. The function `derive` in the harness file `ultrascale_plus/block_model.py` turns Vivado's settings into these. Its header lists the rules, for example that a block RAM with a 72-bit port stores all its widths as 36. The constants of tied pins matter as well: a pin with an inverter that is tied to 0 is stored as an inverted 1. In the fields, `pin D[3]` stands for the constant on that pin, or `signal`.

The clock tiles need rules besides the rows. Every driver of a long clock wire inverts the clock, and the next buffer corrects it, so the stored inversion of a buffer depends on the route before it. The row and leaf buffers have a programmable delay, which Vivado shows only in the `ROUTE` text of a net. The header of the harness file `ultrascale_plus/clock_model.py` lists all of them.

Two more rules belong to a writer of bitstreams. The ECC of a frame counts the contents of LUT memories and shift registers as 0. Block RAM content frames have no ECC. The harness file `ultrascale_plus/frames.py` implements both.

The [ZCU104 record](../../devices/xczu7ev-ffvc1156-2-e/zcu104-baseline.json) has the test designs, the results and the list of what is missing.
