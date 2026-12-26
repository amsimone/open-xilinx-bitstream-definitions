# Open Xilinx bitstream definitions

This is the repository for the versioned bitstream format, canonical device and feature mappings, and the Rust library that reads and writes them. The initial target is the Artix-7 `xc7a35tcpg236-1`, with Vivado 2026.2 build 6713330 as the reference.

The Rust crate reads Vivado `.bit` containers and raw `.bin` files, decodes Series-7 configuration packets, and writes back the same bytes. Round trips preserve register writes and existing CRC values. The Basys 3 assembler calculates frame ECC and generates a full uncompressed programming payload from a part layout and a ledger with resolved feature coordinates. It supports the default CRC-disabled OpenXC7 profile and an optional CRC-enabled profile. [AMD 7 Series Configuration User Guide](https://docs.amd.com/v/u/en-US/ug470_7Series_Config) · [Project X-Ray bitstream format](https://f4pga.readthedocs.io/projects/prjxray/en/latest/architecture/bitstream_format.html)

The [companion harness](https://github.com/amsimone/open-xilinx-bitstream-harness) contains the reusable Vivado drivers, experiment definitions, extraction code, and validation checks. It pins the definitions revision used in each validation run. Generated bitstreams, checkpoints, reports, and one-off scripts live in the harness's ignored run and scratch directories.

## Inspect a stream

```sh
cargo build --offline
target/debug/xc7-bitstream inspect input.bit
target/debug/xc7-bitstream roundtrip input.bit copy.bit
cmp input.bit copy.bit
```

The `payload` command extracts the raw programming stream. The `fdri` command emits the frame data from FDRI writes in stream order. `verify-crc` recomputes and checks the explicit CRC writes. Generated output paths must be new files.

## Assemble a full-device payload

```sh
target/debug/xc7-bitstream assemble part-layout.txt feature-ledger.tsv design.bin
target/debug/xc7-bitstream assemble --crc part-layout.txt feature-ledger.tsv design-crc.bin
target/debug/xc7-bitstream verify-crc design-crc.bin
```

The companion harness exports the frame layout and resolves feature assignments using Project X-Ray. The layout carries the part's IDCODE and frame ranges, so the same command assembles any 7-series part; `assemble-basys3` remains as an alias. Its encoder check compares the generated payload with OpenXC7 for the clocked Basys 3 timing probe, a separate Basys 3 binary counter build and a PYNQ-Z2 (`xc7z020clg400-1`) counter build. The [hardware record](devices/xc7a35tcpg236-1/basys3-hardware-tests.json) shows such a payload loaded on a Basys 3. The device started without a CRC error, and its readback equals the stream outside unused block RAM.

The [configuration CRC validation](devices/xc7a35tcpg236-1/basys3-configuration-crc.json) reproduced both raw payloads in each of three Vivado reference pairs. The assembler received the frame positions measured in the CRC-disabled references and computed frame ECC and the two configuration CRC words.

Use `assemble --startup-cor0 HEX` to supply the startup settings in COR0, with `--crc` before that option to include configuration CRC checks. Use the complete COR0 word and keep the other COR0 fields at their Basys 3 defaults. The [startup validation](devices/xc7a35tcpg236-1/basys3-configuration-startup.json) matches 12 full Vivado payloads, including two mixed startup settings and a mixed case with CRC. [AMD configuration register definitions](https://docs.amd.com/api/khub/documents/FOs3lXmlcWxBhTIFxVKyGA/content#page=108)

The [startup clock validation](devices/xc7a35tcpg236-1/basys3-configuration-user-clock.json) matches five full payloads. Vivado selected `UserClk` when the `STARTUPE2.CLK` input was active. With that input tied low, Vivado selected `Cclk`. Both designs also matched the explicit `JtagClk` encoding.

## Comparison with upstream Project X-Ray

The [comparison record](devices/xc7a35tcpg236-1/basys3-database-comparison-8d6875c.json) checks the 731 Artix-7 bit-table rows that changed between database revisions `a90f27c` and `8d6875c`. Of these, 575 match accepted records and 138 match new Vivado runs ([first](devices/xc7a35tcpg236-1/basys3-database-update-6ce4c9c.json), [second](devices/xc7a35tcpg236-1/basys3-database-clock-io-8d6875c.json)). Two rows differ and eight are incomplete.

- `ICAP.IN_USE` applies only to `ICAP_X0Y1`. The [ICAP site record](devices/xc7a35tcpg236-1/basys3-icap-sites.json) has the positions of both sites and the CTL0 value each one needs.
- `XADC.IN_USE` includes a position that Vivado leaves clear when every control input is tied.
- The eight rows for fabric inputs of the BUFMRs each lack three positions. The [BUFMR input record](devices/xc7a35tcpg236-1/basys3-bufmr-inputs.json) has the complete rows.

## Fields missing from Project X-Ray

A check that every set position has an explanation found fields with no Project X-Ray row. The [record](devices/xc7a35tcpg236-1/basys3-fifo-clock-startup-fields.json) defines all 40 IN_FIFO and OUT_FIFO sites, BUFGs that feed a neighboring BUFG, BUFHCEs clocked from the fabric, and designs that drive GSR or GTS through STARTUPE2.

A second [record](devices/xc7a35tcpg236-1/basys3-io-register-and-drp-fields.json) defines flip-flops and latches in I/O pins, inverted IDELAYE2 clocks, and MMCMs and PLLs whose reconfiguration write enable is driven by the fabric.

The block field records of the [Basys 3](devices/xc7a35tcpg236-1/basys3-block-fields.json) and the [PYNQ-Z2](devices/xc7z020clg400-1/pynq-z2-block-fields.json) add memory interface blocks with their clocks, FIFO connections and memory-mode I/O, wide serialisers, I/O bank bias generators, XADC inputs, and, on the Artix part, the GTP transceivers and PCI Express. Together with the database, the rows explain every set position of 140 and 133 held-out random designs. Each row matches exactly where the settings and routes call for it, and every pad, DSP48E1, transceiver and PCI Express attribute position equals the prediction. The [field tables](families/xc7/README.md) hold the values of the settings. Of the 1,060 rows, 948 and 880 matched directly in these designs. Most others have the same positions as a row that matched in a mirrored tile or on the other part. The fabric check records list the remaining 48, which no held-out design reached. No board has loaded these bitstreams.

The [NiteFury record](devices/xc7a200tfbg484-2/nitefury-block-fields.json) carries the rows over to the XC7A200T. Its rules were fixed before each of seven runs, and all 228 designs that Vivado built match, 54 of them in the larger `xc7a200tffg1156-1` package, which connects the transceiver quads that the NiteFury package leaves out. A design with PCI Express x4 and DDR3 on the board's pins showed one gap for all parts: the sync line that joins the `PHY_CONTROL` blocks of a memory interface over several banks. The earlier records had its positions in `PHY_CONTROL.IN_USE`. Their `corrected_rows` replace that row, and 18 new held-out designs on each of the two parts match.

These upstream rows are wrong or misleading:

- `DSP48.DSP_*.AREG_1` and `BREG_1` hold only when `INMODE[0]` or `INMODE[4]` is tied to 0. Otherwise one register sets none of the three positions.
- `SLICEM_X0.DOUTMUX.MC31` also asks for `30_10`, which belongs to `A5FFMUX.IN_B`.
- `MMCME2_ADV.IN_USE` includes `29_990`, which Vivado clears for the `DOWN` values of `SS_MODE`.
- The rows for the feedback source of MMCMs and PLLs (`*_CLKFBIN.*`) include `29_979` and `28_76`. Vivado clears these with `ZHOLD` compensation, the usual setting of a clock from a pad, so the rows fail there.
- `MMCM_CLK_FREQ_BB_NS*.MMCM_CLK_FREQ_BB_REBUF*_NS` covers one direction of a switch that works in both. The PLL tile has the same switches and no rows.
- `CFG_CENTER_MID.ALWAYS_ON_PROP1` to `3` are the three positions of `ICAP_X0Y1` in use.
- `GTPE2_COMMON.ENABLE_DRP` is set when the fabric drives `DRPWE` of a channel.
- `CMT_PLL_PHYCTRL_SYNC_BB_UP.CMT_PLL_PHYCTRL_SYNC_BB_DN` is listed as always on. It is a real switch of the sync line, with positions `28_7 29_6`.
- Phaser position `29_123` follows the strobe source, and `RCLK` plays no part in it.
- The Zynq tables lack rows that the Artix tables have, 30 of them in `HCLK_CMT`. Where both families have a row, it is the same.
- `ILOGIC.IFF.ZHOLD` depends on the die: `28_82 28_102 28_112 29_119` on the xc7a35t, `28_82 28_102 29_105 29_119` on the xc7z020 and `28_82 28_90 28_102 29_119` on the xc7a200t. The hold delay of the clock managers depends on the die and the clock region.

These settings have no upstream row at all: `ZHOLD` delay and fine phase shift of the clock managers, `IS_CLKDIV_INVERTED` and `IS_CLKDIVP_INVERTED` of `ISERDESE2`, and `DQS_BIAS`, which Vivado accepts only on differential SSTL inputs. The [clock manager table](families/xc7/clock-manager-fields.json) also gives the rules for spread spectrum, the power register and the output cascade.

Two effects depend on the netlist and do not make a row wrong. Vivado makes a constant 0 on `OPMODE[5:0]`, `ALUMODE[1:0]` and `CARRYIN` of a DSP48E1 from a 1, which flips `ZIS_*_INVERTED`. `OCLKB` of an `ILOGIC` can come from `IOI_OCLK` or `IOI_OCLKM`, and the choice is not stored: 25 pins moved to the other source left the bitstream unchanged.

## Fabric checks

An explained position does not show that a row has the right name. The fabric check records of the [PYNQ-Z2](devices/xc7z020clg400-1/pynq-z2-fabric-checks.json) and the [Basys 3](devices/xc7a35tcpg236-1/basys3-fabric-checks.json) take Vivado's routes and settings as the reference: every routed pip has its row, no interconnect row matches without a routed pip, block RAM, look-up table and register contents are where the database puts them, and clock manager registers hold the values that the settings call for. Designs built from Vivado's own IP have no unexplained position either. On the PYNQ-Z2 the designs exercise 98.4% of the rows. The record gives a reason for every other row. The most common reason is that nothing on this part can drive the wire.

On the XC7A200T the [checks](devices/xc7a200tfbg484-2/nitefury-fabric-checks.json) cover 3.4 million routed pips. The designs exercise 99.2% of the 115,250 rows, and every other row has a recorded reason. In 52 forced designs, five routes through unused phasers are absent from the bitstream. Vivado writes the clock routes that leave a transceiver quad only if a clock also enters the quad. A tool that writes bitstreams has to know this rule, and no table states it.

The [sealed campaign](devices/xc7a35tcpg236-1/basys3-sealed-campaign.json) tests the definitions on 155 random designs for the XC7A35T, whose rules and sources were saved before Vivado ran. The designs use the FGG484 package, because it has the same frame layout and connects every pad of the die. Vivado refused three designs. In the other 152, all 6.7 million set positions are explained, and every expected setting is present with no unexpected one. The [position evidence](devices/xc7a35tcpg236-1/basys3-position-evidence/evidence.json) adds designs that fill all contents, set the interconnect switches in bulk, or set the modes of every block RAM, DSP and latch site. It also uses three more sealed campaigns with [78](devices/xc7a35tcpg236-1/basys3-sealed-campaign-2.json), [40](devices/xc7a35tcpg236-1/basys3-sealed-campaign-3.json) and [2](devices/xc7a35tcpg236-1/basys3-sealed-campaign-4.json) designs, whose set positions are all explained. Another 18 bitstreams each change one option of the configuration pins. No predicted row was missing in the 380 bitstreams. The evidence lists 8,059,826 positions that Vivado sets where a rule predicts it. Among them are 270,296 of the 276,670 positions that had a Project X-Ray candidate but no evidence, and 309 of the 342 positions that public bitstreams set without an explanation. The other 33 have a row in the definitions, but these designs give no evidence for them yet. Of the 6,374 candidates left, 2,050 are set by a design that no rule here predicts. The others are never set here. They are mostly clock switches at the clock managers, memory modes of the I/O logic, transceiver input delays, and reserved bits of the clock managers. All of this is Vivado output. Nothing was loaded into a board.

The device coverage records of the [PYNQ-Z2](devices/xc7z020clg400-1/pynq-z2-device-coverage.json) and the [XC7A200T](devices/xc7a200tfbg484-2/nitefury-device-coverage.json) count the individual frame positions that a Vivado design sets and a rule predicts at that place: 21.8 of 32.2 million on the PYNQ-Z2 (67.7%, or 87.0% of the positions inside tiles) and 55.6 of 77.4 million on the XC7A200T (71.8%, or 86.1% inside tiles). All block RAM contents on both parts are among them, and more than nine in ten of the positions that an interconnect switch can set. Another 0.2 and 0.5 million positions are set by a design but not confirmed at that place, and no design read for this count sets the rest. The [Basys 3](devices/xc7a35tcpg236-1/basys3-device-coverage.json) figure also counts positions that its replays confirmed clear. Counted that way, the two parts reach 68.6% and 72.9%.

## Tests on a board

The [Basys 3 hardware record](devices/xc7a35tcpg236-1/basys3-hardware-tests.json) covers one board. A design that Vivado never saw was loaded and read back without a difference. Routes were then exchanged in the bits of a design with 32 ring oscillators. The bits equal Vivado's for all 160 nets compared, and the exchange also works frame by frame while the design runs. The change of the period measures the delay of a wire. On 795 routes predicted before the measurement, one constant per kind of wire, fitted to the chip on other routes, has a median error of 27 ps. Vivado's delays with a correction fitted in the same way have 12 ps. Vivado's slow corner delays alone have 14 ps after a scale of 0.533, which was fitted on the 795 routes themselves. An earlier set of 957 routes gave the same scale. The fitting and test routes belong to the same 32 nets, each with one load and no long line, on one chip at room temperature. Other nets, places and chips are untested, and the numbers are no limits for a design. The CLB slack model below was not part of this test.

The [hard block record](devices/xc7a35tcpg236-1/basys3-hard-block-tests.json) covers DSP48E1, RAMB18E1, RAMB36E1, FIFO18E1, FIFO36E1, IN_FIFO, OUT_FIFO, an MMCM and a PLL. In 24 held-out variants with random settings, the bits computed from the definitions equal Vivado's, and the chip answers like AMD's simulation model except for one data bit in some ECC reads. Single wrong bits were loaded on purpose as a control. The record names the rows that never had an effect, and the blocks that no board has tested.

The [delay model](devices/xc7a35tcpg236-1/basys3-delay-model.json) reproduces Vivado's wire delays from the electrical data of Project X-Ray, with a median error of 0.4 ps. Corrected for one chip, it predicted 64 complete logic paths of 1.2 to 13.4 ns before their measurement, with a median error of 0.42% and at most 82 ps. The numbers hold for that chip at one temperature.

## ZCU104 (UltraScale+)

The [ZCU104 record](devices/xczu7ev-ffvc1156-2-e/zcu104-baseline.json) covers the first work on the xczu7ev. It uses Vivado bitstreams only, and no board was involved. All 38 bitstreams tested are rebuilt byte for byte from their frames, with ECC and CRC computed anew. The tables of Project U-Ray come from a smaller part. With the additions in [families/usp](families/usp/README.md) they carry over: 3.8 million routed pips, 34,146 LUTs and 157,743 slice settings in eleven designs, none of them wrong. Two of these designs were also used to find the additions. In another 44 LUTs, half of the table passes a signal through, which Vivado does not report.

The new block fields predict the DSP, block RAM and UltraRAM tiles of two sealed designs without an error. One has random settings, cascades and tied pins, and the other is ordinary Verilog. Three earlier versions passed their first test and then failed on a design made in another way, and the record says how. FIFOs and some setting combinations are not covered.

The clock tiles are predicted completely, except for the settings of MMCM and PLL. The rules were saved before the test designs were built. In 30 random designs they predicted 88,656 positions with none wrong, and two set positions had no explanation. After those were solved, a second test with 16 designs had nothing wrong either, and only tiles with an MMCM or a PLL had unexplained positions. Some of the clock rows have not been used by any design and are listed apart as inferred.

In the eleven designs, 33 of 12.3 million set positions still have no explanation, all in the transceiver column. Pads, transceivers, PCIe and the processing system are still missing.

The settings of MMCM and PLL are predicted as well. The rules were saved first, and then all 88,968 predicted bits of 14 designs with random settings were right. The [manager fields](families/usp/manager-fields.json) hold the positions that are always set with a used MMCM or PLL. The registers are computed by `ultrascale_plus/manager_model.py` of the harness. It reads the lock and filter values from the installed Vivado.

The [ZCU104 device coverage](devices/xczu7ev-ffvc1156-2-e/zcu104-device-coverage.json) counts each position on its own. A position has evidence if Vivado sets it and a rule that was saved earlier predicts it there. This holds for 91,420,675 of 152,279,136 data positions (60.03%), or 79.59% of the positions inside tiles. Another 697,799 were set without such a prediction, and 60,160,662 were never set by a design here. Of these, 37.4 million are in no tile. None of the 167 designs has a wrong prediction.

The [ZCU104 delay model](devices/xczu7ev-ffvc1156-2-e/zcu104-delay-model.json) gives the delay of a routed net as a sum of constants for its switches, wires and branches. The constants are fitted to the net delays that Vivado reports. The model and the programs were saved before the delays of three test designs were exported. On these designs half of the interconnect delays are within 2.2% to 2.4% of Vivado's at the slow maximum. Two ordinary Verilog designs give 2.6% and 2.8%, but they were looked at while the model was made, and one of them has 5% of its delays off by more than 147 ps. The model is checked against Vivado only. No board was measured, and cell delays, setup and hold, clock trees and pads are not covered.

## Configuration registers

The configuration register records of the [Basys 3](devices/xc7a35tcpg236-1/basys3-configuration-registers.json) and the [PYNQ-Z2](devices/xc7z020clg400-1/pynq-z2-configuration-registers.json) cover the packets that Vivado's `BITSTREAM` options change: 31 and 41 bitstreams, all but one per part with random options, matched in every packet, CRC value and dedicated frame position. The design changes two registers as well. `CAPTUREE2` with `ONESHOT` sets `COR0` bit 23. `FRAME_ECCE2` clears `CTL0` bit 8, and its `FARSRC` value `FAR` sets bit 7. The [NiteFury record](devices/xc7a200tfbg484-2/nitefury-configuration-registers.json) adds 165 option mixes. It shows that Vivado writes `COR1` before `COR0` when an external master clock is enabled and `BPI_1ST_READ_CYCLE` is not 1. The complete packet lists of the same 28 option mixes and a default bitstream match on the xc7a35t. The xc7z020 does not have these options. Encryption, per-frame CRC and debug streams are not covered.

## First device mapping

The [Basys 3 LUT2 INIT mapping](devices/xc7a35tcpg236-1/basys3-lut2-init.json) covers `SLICE_X0Y11`, `SLICEL.A6LUT`, and the input routing of the LUT probe. The harness flipped each of the four truth-table entries separately, then used those changes to predict the independently generated `INIT=4'hB` raw bitstream byte for byte. Project X-Ray supplied the frame addresses for the observed changes. The mapping records the Vivado version and evidence hashes for this placement.

The [differential input mapping](devices/xc7a35tcpg236-1/basys3-io-differential-input.json) records `DIFF_SSTL15` receiver bias and the `TMDS_33` input encoding for the two high-range I/O tile orientations. Full-frame changes matched across Banks 14 and 34 with differential termination disabled. The four bias tests by physical pin pair include a Bank 14 pair without a DQS designation.

The [transfer at `SLICE_X0Y62`](devices/xc7a35tcpg236-1/basys3-lut2-init-x0y62.json) verifies the same four masks at a second `CLBLL_L` tile and configuration row with `I0:A3 I1:A6`. Project X-Ray tile geometry supplied the address and word translation. The transfer sweep tested six `INIT` values. Predictions for the remaining ten matched independent Vivado outputs byte for byte, completing all 16 legal `INIT` values with this placement, pin map, and routing. The destination tile ledger records 64 mapped positions, 2,240 unobserved positions, and zero unexplained observed changes out of 2,304 positions in its `CLB_IO_CLK` window. [Exhaustive INIT matrix evidence](devices/xc7a35tcpg236-1/basys3-lut2-init-x0y62-matrix.json)

The clocked OpenXC7 build uses `SLICE_X0Y2/A6LUT` with `I0:A1 I1:A4`. A [separate Vivado sweep](devices/xc7a35tcpg236-1/basys3-lut2-init-x0y2.json) recovered all four masks for that placement and pin assignment. The companion harness build ledger verifies all 64 corresponding positions in the bitstream generated by OpenXC7.

The [LUT6 INIT model](devices/xc7a35tcpg236-1/basys3-lut6-init-model.json) assigns all 64 INIT positions per BEL with `I0:A1` through `I5:A6`. Its coded sweep recovered all eight LUTs in each of 12 pilot tiles and checked a held-out pattern across the whole decoded frame image. Project X-Ray supplied frame and tile geometry. Its feature assignments were compared after extraction.

[Device-wide LUT6 INIT coverage](devices/xc7a35tcpg236-1/basys3-lut6-init-coverage.json) verifies all 2,086,400 INIT positions across 32,600 BELs in 8,150 slices. All six held-out transfer bitstreams matched. Two routed builds also matched predictions derived from the model and their effective pin assignments, including shared inputs.

The [SLICEM storage model](devices/xc7a35tcpg236-1/basys3-slicem-storage-model.json) verified the RAM, SRL, and SMALL mode bits in 40 LUTs across both tile orientations. Its coded INIT sweep measured the physical mappings for RAM32X1S, RAM64X1S, SRL16E, and SRLC32E. An independent Vivado build at the same placements as the patched open compiler matched all 268 predicted mode and INIT positions. [Open build comparison](devices/xc7a35tcpg236-1/basys3-slicem-storage-reference.json)

The [SLICEM transfer coverage](devices/xc7a35tcpg236-1/basys3-slicem-storage-coverage.json) verified both states of 28,800 mode positions across all 2,400 SLICEM slices using complementary RAM32 and SRL32 fixtures. All six 800-slice transfers matched the complete decoded frame data for the reference, zero, all-ones, and held-out INIT cases.

The [wide RAM model](devices/xc7a35tcpg236-1/basys3-slicem-wide-ram-model.json) checks `WA7USED` and `WA8USED` for 64-, 128-, and 256-deep single-port RAM at six sites across both tile orientations. It records the physical LUT holding each 64-bit INIT subword. The [matched-placement reference](devices/xc7a35tcpg236-1/basys3-slicem-wide-ram-reference.json) verifies 950 mode, write-address, and INIT positions in independent Vivado and open builds.

The [wide RAM transfer record](devices/xc7a35tcpg236-1/basys3-slicem-wide-ram-coverage.json) verifies 4,800 write-address positions across all 2,400 SLICEM sites in each of the three tested widths. Both complete decoded INIT comparisons passed in each of the six runs.

The [SLICEM write-enable record](devices/xc7a35tcpg236-1/basys3-slicem-write-enable-coverage.json) verifies the `WEMUX.CE` position at all 2,400 SLICEM slices. Vivado's site routing shows the CE path in the distributed RAM and SRL controls. The held-out pure-LUT banks give the clear state at every site. In a separate four-site fixture, the RAM uses CE when it shares its enable with the flip-flop and WE when the enables are separate. The two physical choices set and clear the bit, respectively, in both tile orientations.

The [SRL cascade coverage](devices/xc7a35tcpg236-1/basys3-slicem-cascade-coverage.json) verifies 7,200 input-mux positions across all 2,400 SLICEM slices. Each position was exercised with its local fabric input and dedicated MC31 cascade input. The three cascade banks matched complete decoded frames for both all-ones and held-out INIT. A separate [mixed-input sweep](devices/xc7a35tcpg236-1/basys3-slicem-cascade-batchmixed.json) checked all eight combinations of those input choices in each tile orientation and configuration row. The [matched-placement open build](devices/xc7a35tcpg236-1/basys3-slicem-cascade-reference.json) verifies 1,085 mode, INIT, and input mux fields.

The [MC31 mux record](devices/xc7a35tcpg236-1/basys3-slicem-mc31-mux.json) records independent MC31 output and A5FF input selections in both SLICEM orientations. Relative bit `30_10` follows `A5FFMUX.IN_B` across the four paired cases. The output mux uses four signed positions and the measured correction removes `30_10` from its Project X-Ray entry. Separate controls verify the `DFFMUX.MC31` and `DFFMUX.DX` choices.

The capture register at the same slice has controlled evidence for the [local LUT and fabric bypass mux inputs](devices/xc7a35tcpg236-1/basys3-affmux-x0y2.json) and [initialization, reset, and clock inversion](devices/xc7a35tcpg236-1/basys3-aff-modes-x0y2.json). Both records include comparisons with the open build.

The [RAMB36E1 INIT record](devices/xc7a35tcpg236-1/basys3-ram-init-x0y5.json) covers all 36,864 initialization bits at `RAMB36_X0Y5`. Sixteen Vivado bitstreams independently identified each position and an additional bitstream matched the predicted frame image. The comparison reconciles the RAM contents of the open and Vivado builds using the open build's effective data and parity pin ordering. The [DSP register record](devices/xc7a35tcpg236-1/basys3-dsp-registers-x0y8.json) verifies the `MREG` and `PREG` positions across all four settings at `DSP48_X0Y8`.

At that DSP site, the [MASK and PATTERN comparison](devices/xc7a35tcpg236-1/basys3-dsp-pattern-reference-x0y8.json) corroborates all 96 frame positions using the OpenXC7 and Vivado builds with pattern detection disabled.

The [coded DSP sweep](devices/xc7a35tcpg236-1/basys3-dsp-pattern-sweep-x0y8.json) recovers all 96 MASK and PATTERN positions at the same site. Both pattern detection settings use the recovered mapping in the held-out case.

The DSP pilot extracted MASK and PATTERN positions independently for both tile orientations and both DSP halves. The model then predicted all 11,520 positions at the 120 DSP sites in the Vivado inventory. Both 60-site transfers matched the full decoded frame data for all-ones and held-out values. [DSP model](devices/xc7a35tcpg236-1/basys3-dsp-pattern-bank-model.json) · [Device coverage and transfer records](devices/xc7a35tcpg236-1/basys3-dsp-pattern-coverage.json)

The DSP register pilot extracted 72 signed positions across four tile halves and orientations, including the four legal stage and cascade combinations for each A and B input. The two 60-site transfers verified 2,160 positions across the Vivado site inventory. Both batches matched every predicted frame image. ADREG and DREG changes produced identical frames in the scoped fixture with the D port disabled. [DSP register model](devices/xc7a35tcpg236-1/basys3-dsp-register-bank-model.json) · [Register coverage and transfer records](devices/xc7a35tcpg236-1/basys3-dsp-register-coverage.json)

The DSP arithmetic pilot measured the `ONE48`, `TWO24`, and `FOUR12` settings and the bit that clears when `USE_MULT` changes from `NONE` to `DYNAMIC`. Both 60-site transfers reproduced the complete decoded frames for the reference settings and each held-out mixture. The model assigns four arithmetic mode positions at each of the 120 DSP48E1 sites. [Arithmetic model](devices/xc7a35tcpg236-1/basys3-dsp-arithmetic-mode-model.json) · [First transfer](devices/xc7a35tcpg236-1/basys3-dsp-arithmetic-mode-batch1.json) · [Second transfer](devices/xc7a35tcpg236-1/basys3-dsp-arithmetic-mode-batch2.json)

The DSP preadder pilot separated `USE_DPORT`, `ADREG`, and `DREG` at four sites with the D input routed. Both 60-site transfers matched the complete frame data, covering all 360 positions. Setting both register attributes with the D port disabled reproduced the disabled baseline throughout the transfer. [DSP D-port coverage](devices/xc7a35tcpg236-1/basys3-dsp-dport-bank-coverage.json)

The RAM INIT mapping transferred to all 75 RAMB36 placement sites reported by Vivado. Each batch compared the whole decoded frame image for all coded patterns and a separate held-out pattern. These tests cover 2,764,800 data and parity initialization positions. [First transfer batch](devices/xc7a35tcpg236-1/basys3-ram-init-transfer-batch1.json) · [Second transfer batch](devices/xc7a35tcpg236-1/basys3-ram-init-transfer-batch2.json)

The RAMB36 output pilot mapped 144 signed initialization and reset bits and 12 write-mode and reset-priority positions per site in registered width-36 true dual port mode. All 288 pilot output-value assignments matched the corresponding Project X-Ray RAMB18 maps. The 40- and 35-site transfers matched every predicted frame image and covered 11,700 positions across the 75 Vivado-listed sites. [RAMB36 output model](devices/xc7a35tcpg236-1/basys3-ram36-output-bank-model.json) · [Output coverage and transfer records](devices/xc7a35tcpg236-1/basys3-ram36-output-bank-coverage.json)

The [SRLC32E comparison](devices/xc7a35tcpg236-1/basys3-srl-reference-x2y17.json) checks all 65 INIT and mode positions for the distributed probe's setting at `SLICE_X2Y17/B6LUT`.

The [LVCMOS33 control sweep](devices/xc7a35tcpg236-1/basys3-io-controls-U16-V17.json) verifies 12 positions for output drive and slew at U16 and input pull at V17. The combined held-out output matched the predicted frame image.

The [I/O standard sweep](devices/xc7a35tcpg236-1/basys3-io-standards-timing-probe.json) measures 120 changing positions across six standards on the four timing probe pins. Both held-out standard and slew combinations matched the predicted frame images.

The [V17 input delay and DDR capture sweep](devices/xc7a35tcpg236-1/basys3-idelay-iddr-v17.json) verifies 18 positions, including five complementary tap pairs. A held-out combination of tap value, performance mode, and capture edge matched the predicted frame image.

Two directed routing checks used the build ledger and Project X-Ray assignments to predict six alternative paths each to `IMUX_L11` and `IMUX_L7` in `INT_L_X2Y2`. All 12 predicted frame images matched Vivado and corroborated 105 distinct changing positions. [IMUX_L11 evidence](devices/xc7a35tcpg236-1/basys3-directed-route-int-l-x2y2-imux-l11.json) · [IMUX_L7 evidence](devices/xc7a35tcpg236-1/basys3-directed-route-int-l-x2y2-imux-l7.json)

The grouped routing pilot and its independent transfer changed three source choices at each of 168 fixed input muxes, covering both tile orientations and all three configuration rows. All six complete frame predictions matched Vivado. The 504 selections verified 1,485 distinct changed positions in the pilot and 3,696 in the transfer. The two additional directed checks each exercised three alternate paths from an existing build. [Grouped pilot](devices/xc7a35tcpg236-1/basys3-imux-bank-pilot.json) · [Independent transfer](devices/xc7a35tcpg236-1/basys3-imux-bank-transfer.json) · [Directed check 1](devices/xc7a35tcpg236-1/basys3-directed-route-imux-pilot1.json) · [Directed check 2](devices/xc7a35tcpg236-1/basys3-directed-route-imux-pilot2.json)

Four more rounds at the 120 transfer locations verified 480 selections at 4,862 distinct changed positions. An independent bank ranked with the device position ledger verified 612 of 4,692 mapped candidate choices at 204 new locations, covering 6,845 distinct changed positions. All seven decoded frame images matched their full predictions. [Additional choices](devices/xc7a35tcpg236-1/basys3-imux-bank-other-choices.json) · [Ledger-ranked transfer](devices/xc7a35tcpg236-1/basys3-imux-bank-ledger-ranked.json)

The updated ledger ranked another round of 204 distinct choices at those 204 locations. The whole frame image matched Vivado at 4,132 changed positions. [Fourth ranked round](devices/xc7a35tcpg236-1/basys3-imux-bank-ledger-ranked-round4.json)

The fifth ranked round also matched the complete frame image, covering 4,694 positions across another 204 distinct input choices. [Fifth ranked round](devices/xc7a35tcpg236-1/basys3-imux-bank-ledger-ranked-round5.json)

Another round at the 48 original pilot endpoints matched 972 changed positions. The routing driver checked ownership of each candidate input node before attempting a path. [Pilot follow-up](devices/xc7a35tcpg236-1/basys3-imux-bank-pilot-round4.json)

The routing comparisons identified paths that Vivado implements by programming a LUT to pass its routed input through. The extraction cases established the INIT pattern and the `O6` selection on a path through the slice output mux. The model matched the 448 additional INIT bits across 14 held-out pass-through LUTs, including an independent input pin. Two added bidirectional PIPs also matched the signed assignments for their direction of travel. [Extraction and held-out input](devices/xc7a35tcpg236-1/basys3-imux-bank-other-choices.json) · [Across-tile transfer](devices/xc7a35tcpg236-1/basys3-imux-bank-ledger-ranked.json)

The constant-ground fixture exercised the three remaining named `GND_WIRE` sources at GFAN selectors. The pilot and transfer matched all 108 signed frame changes each, including the fixed LUT input and INIT effects. The transfer used independent tiles in a different clock row. [Ground-to-GFAN evidence](devices/xc7a35tcpg236-1/basys3-gfan-ground-sources.json)

The O6 diagonal routing fixture verified 16 requested choices across both interconnect orientations. Ten were introduced by directed routing and six were verified by switching away from the original routes. The two complete signed frame comparisons matched 160 and 88 positions. [Directed selections](devices/xc7a35tcpg236-1/basys3-logic-output-o6-diagonal-remaining.json) · [Original-route selections](devices/xc7a35tcpg236-1/basys3-logic-output-o6-diagonal-baseline-choices.json)

The fabric-clock pilot and transfer verify all 16 named local clock selector choices driven by `ER1END1`, `WR1END1`, `SR1END1`, or `FAN_BOUNCE5`. Each group keeps the routed flip-flop and its clock pin fixed. The two complete signed comparisons matched 56 and 182 changed frame positions. The transfer was regenerated independently with identical physical switches and frame changes. [Pilot clock paths](devices/xc7a35tcpg236-1/basys3-local-clock-fabric-source-pilot.json) · [Transfer clock paths](devices/xc7a35tcpg236-1/basys3-local-clock-fabric-source-transfer.json)

Directed synchronous-reset routes verified the nine final named `CTRL` choices across both interconnect orientations. The comparisons matched 74 and 66 signed frame changes, completing the catalog of 64 named reset selector choices. [Reset pilot](devices/xc7a35tcpg236-1/basys3-fabric-reset-selector-pilot.json) · [Independent reset placements](devices/xc7a35tcpg236-1/basys3-fabric-reset-selector-transfer.json)

The cardinal O6 fixtures verified 35 explicitly selected paths and six paths already present in the original routes. The complete frame comparisons matched 500 and 92 signed changes, respectively. [Directed cardinal selections](devices/xc7a35tcpg236-1/basys3-logic-output-o6-cardinal-remaining.json) · [Original cardinal selections](devices/xc7a35tcpg236-1/basys3-logic-output-o6-cardinal-baseline-choices.json)

The [flip-flop INIT model](devices/xc7a35tcpg236-1/basys3-ff-init-bank-model.json) covers the FDRE initialization bits and the shared slice clock polarity bit in four CLB tile types. The pilot recovered 216 positions across 24 slices and matched a held-out frame image. Project X-Ray geometry supplied the frame address translation. The feature assignments were compared after extraction. The model also matched every predicted INIT and clock polarity position in three OpenXC7 designs and their fixed-route Vivado replays.

[Device-wide flip-flop coverage](devices/xc7a35tcpg236-1/basys3-ff-init-coverage.json) verifies INIT at 65,200 FDRE BELs and clock polarity at all 8,150 placeable slices. All 32 transfer frame images matched their predictions, including four held-out combinations.

The [flip-flop reset model](devices/xc7a35tcpg236-1/basys3-ff-reset-bank-model.json) identifies the synchronous reset-value role for every FF BEL in four CLB tile types. The coded pilot recovered 192 signed positions, matched a held-out frame image and agreed with the Project X-Ray assignments. The FDRE and FDSE fixture verifies both reset values in the OpenXC7 build and its fixed-route Vivado replay.

[Device-wide reset coverage](devices/xc7a35tcpg236-1/basys3-ff-reset-coverage.json) verifies both synchronous reset values at 65,200 BELs in all 8,150 placeable slices. All eight transfer frame images matched, including four independently selected mixes of reset and set cells.

The [differential input control record](devices/xc7a35tcpg236-1/basys3-io-differential-v16-v17.json) verifies four positions for termination and input power at V16/V17. The combined LVDS_25 setting reproduces the entire predicted frame image.

The mixed differential output tests verified a two-bit selector per pair for the bank's second output standard. Four held-out `LVDS_25`, `RSDS_25`, and `PPDS_25` combinations matched their complete predicted frames in Bank 14, assigning roles to five pending essential positions. Three further combinations matched in Bank 34 with the same translated pair and bank fields. The W5/W4 selector resolved one more essential position. [Bank 14 model](devices/xc7a35tcpg236-1/basys3-io-differential-standard-slots.json) · [Bank 34 transfer](devices/xc7a35tcpg236-1/basys3-io-differential-standard-slots-bank34.json)

Three Bank 14 mixtures using `MINI_LVDS_25` also matched the complete frame predictions. The standard uses the same measured bank-wide settings as `LVDS_25` in both slots and has its own per-pair output setting. [MINI_LVDS_25 output cases](devices/xc7a35tcpg236-1/basys3-io-differential-standard-slots-mini-lvds.json)

The [SSTL15 split termination record](devices/xc7a35tcpg236-1/basys3-io-sstl-v16-v17.json) verifies six per-pin positions and 55 shared changes. The shared response matches 54 Project X-Ray STEPDOWN positions and a one-bit transition between the named input encodings at E18, the PUDC_B pin. The held-out combination matched the entire predicted frame image.

The [bidirectional SSTL15 split termination record](devices/xc7a35tcpg236-1/basys3-io-buffer-disable-termination.json) verifies 40 positions at ten pins in banks 14 and 34. All signed termination settings matched the Project X-Ray assignments and both mixed per-pin settings matched the complete frame images. The three buffer-disable settings produced identical frame data with the fixture's fixed routes and no split termination.

The PCI33_3 versus LVCMOS33 sweeps assigned roles to 15 previously unattributed essential positions across the timing, routing, and bidirectional I/O fixtures. The routing transfer verified five pre-recorded per-port predictions and identified additional tile and direction templates. The bidirectional fixture verified 81 changed positions across nine ports. All held-out combinations matched the complete decoded frame data. [Timing extraction](devices/xc7a35tcpg236-1/basys3-io-pci-timing-model.json) · [Routing transfer](devices/xc7a35tcpg236-1/basys3-io-pci-routing-transfer.json) · [Bidirectional sweep](devices/xc7a35tcpg236-1/basys3-io-pci-bidir.json)

The [E19 output serialization sweep](devices/xc7a35tcpg236-1/basys3-io-oserdes-e19.json) verifies 13 OSERDESE2 positions for initialization, reset, and tristate modes. A held-out combination matched the full decoded frame image.

The [V16 and V17 input deserialization sweep](devices/xc7a35tcpg236-1/basys3-io-iserdes-v16-v17.json) verifies 22 ISERDESE2 positions for initialization, reset, clock enables, and dynamic inversion in DDR width-four networking mode. Both held-out combinations matched the complete decoded frame data.

The [device coverage snapshot](devices/xc7a35tcpg236-1/basys3-device-coverage.json) counts all physical frame positions and records the current evidence by configuration block. Device exhaustion depends on evidence for the remaining positions, legal feature settings, and their interactions.

The [clock probe observations](devices/xc7a35tcpg236-1/basys3-clock-probe-unresolved-background.json) retain 206 distinct set positions with unresolved roles. They appear in four PHASER site fixtures and two XADC clock polarity images. The PHASER parameter transfer assigned roles to six positions previously recorded there.

The experimental CLB slack correction uses route lengths, fanout, slice geometry, and physical pin assignments. On 98 seed-188 paths held out until predictions were saved, setup median error fell from 133 ps to 47 ps and hold median error fell from 54 ps to 27 ps. The setup estimates missed three failures with either model. The hold estimates missed seven with the established calibration and eight with the correction. Use these coefficients for advisory estimation pending broader failure-rate checks. [Experimental residual coefficients](devices/xc7a35tcpg236-1/basys3-clb-slack-residual-model.json)
