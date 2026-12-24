# 7-series field tables

These tables say which positions a setting sets, for every 7-series tile of the kind. They were decoded from Vivado 2026.2 bitstreams of the Basys 3, PYNQ-Z2 and NiteFury parts, which use the same codes. A position is `minor_bit`: the frame within the tile's column and the bit counted from the tile's first word. No board has loaded these bitstreams.

| File | Content |
| --- | --- |
| `pad-fields.json` | High range pads: driver by standard and strength, slew, receiver, pull, termination, low power input, step-down and differential termination. `DQS_BIAS` of a differential SSTL input sets `38_90` on both sides. `single` is an unpaired pad, `p` and `n` are the two sides of a pair. Positions are those of the even site. The odd site has minor `m ^ 1` and bit `127 - b`. A pad sets the union of its entries. |
| `bank-fields.json` | The two bias generators for true differential outputs of a bank, in `HCLK_IOI3`. The pad position `39_103` selects the second one. |
| `dsp-fields.json` | DSP48E1 attributes of the even site. The odd site is 160 bits higher. A leading `!` marks a bit that is stored inverted. `ADREG` and `DREG` are stored as 0 when `USE_DPORT` is `FALSE` or `USE_MULT` is `NONE`. `tied_low` lists what a pin tied to constant 0 changes: `flip` inverts a position and `set` sets it. `cascade` is set unless the register count is 2 with one cascade register. |
| `block-ram-fields.json` | How the attributes of block RAM and its FIFOs map to the upstream rows: bit order of `INIT` and `SRVAL`, widths, FIFO offsets, clock and enable inversion. |
| `transceiver-fields.json` | Every attribute of GTPE2_COMMON, GTPE2_CHANNEL and PCIE_2_1, with its default and the value that sets each position. The inversion of an unconnected clock pin is stored as the opposite value. |
| `phaser-fields.json` | PHASER_IN, PHASER_OUT, PHASER_REF and PHY_CONTROL parameters, and the sync line between PHY_CONTROL blocks. |
| `clock-manager-fields.json` | MMCME2_ADV and PLLE2_ADV: compensation with its delay per die and clock region, fine phase shift, power register, output cascade, spread spectrum, and the switches of the frequency lines between regions. |
