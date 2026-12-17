use xc7_bitstream::{Bitstream, FormatError, Operation, FDRI, IDCODE};

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_be_bytes()).collect()
}

#[test]
fn preserves_container_and_extended_writes() {
    let payload = bytes(&[
        0xffff_ffff,
        0xaa99_5566,
        0x3000_4000, // Type 1 establishes the FDRI register address.
        0x5000_0002, // Type 2 writes two words.
        0xaa99_5566, // A sync word in write data is just data.
        0x1234_5678,
        0x2000_0000,
        0,
    ]);
    let mut container = vec![0, 9, 15, 240, 15, 240, 15, 240, 15, 240, 0, 0, 1];
    container.extend_from_slice(b"a\0\x04lut\0");
    container.push(b'e');
    container.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    container.extend_from_slice(&payload);

    let parsed = Bitstream::parse(&container).unwrap();
    assert_eq!(parsed.header().unwrap()[0].value, b"lut\0");
    let fdri: Vec<_> = parsed.register_writes(FDRI).collect();
    assert_eq!(fdri.len(), 2);
    assert_eq!(fdri[1].packet_type(), Some(2));
    assert_eq!(fdri[1].data(), [0xaa99_5566, 0x1234_5678]);

    let mut output = Vec::new();
    parsed.write(&mut output).unwrap();
    assert_eq!(output, container);
    output.clear();
    parsed.write_payload(&mut output).unwrap();
    assert_eq!(output, payload);
}

#[test]
fn read_count_does_not_consume_following_packets() {
    let input = bytes(&[
        0xaa99_5566,
        0x2800_6000, // Type 1 selects FDRO.
        0x4800_0002, // Type 2 requests two words, neither in input.
        0x2000_0000,
    ]);
    let parsed = Bitstream::parse(&input).unwrap();
    let packet = &parsed.packets()[1];
    assert_eq!(packet.operation(), Some(Operation::Read));
    assert_eq!(packet.register(), Some(3));
    assert_eq!(packet.word_count(), 2);
    assert!(packet.data().is_empty());
    assert_eq!(parsed.packets()[2].operation(), Some(Operation::Nop));
}

#[test]
fn rejects_truncation_and_missing_extended_context() {
    for words in [
        vec![0xaa99_5566, 0x3000_4000, 0x57ff_ffff, 0],
        vec![0xaa99_5566, 0x5000_0001, 0],
        vec![0xaa99_5566, 0x3000_4000, 0x2000_0000, 0x5000_0001, 0],
    ] {
        assert!(matches!(
            Bitstream::parse(&bytes(&words)),
            Err(FormatError::Packet { .. })
        ));
    }
}

#[test]
fn detects_corruption_before_configuration_crc_and_honors_reset() {
    let mut words = [
        0xaa99_5566,
        0x3002_0001, // Write zero to WBSTAR (register 16).
        0,
        0x3000_0001,
        0x82f6_3b78, // The register's last address bit alone gives the polynomial.
        0x3000_8001, // CMD RCRC.
        7,
        0x3002_0001,
        0,
        0x3000_0001,
        0x82f6_3b78,
    ];
    let original = bytes(&words);
    let checks = Bitstream::parse(&original)
        .unwrap()
        .configuration_crc_checks()
        .unwrap();
    assert_eq!(checks.len(), 2);
    assert!(checks.iter().all(|check| check.expected == check.stored));

    words[2] ^= 1;
    let modified = bytes(&words);
    let checks = Bitstream::parse(&modified)
        .unwrap()
        .configuration_crc_checks()
        .unwrap();
    assert_ne!(checks[0].expected, checks[0].stored);
    assert_eq!(checks[1].expected, checks[1].stored);
}

fn exercise_layout() -> String {
    let mut layout = String::from("idcode 0362d093\n");
    for column in 0..=42u32 {
        let count = if column == 42 { 32 } else { 128 };
        layout.push_str(&format!("{:08x} {count}\n", column << 7));
    }
    layout
}

const LEDGER_HEADER: &str = "feature\tindex\torigin\ttile_type\txray_status\tframe_bits\n";

#[test]
fn generates_configuration_and_frame_ecc_from_assignments() {
    let ledger = format!("{LEDGER_HEADER}test\t0\tnextpnr\tTEST\tbit_mapping\t00000000_000_00=1\n");
    let mut output = Vec::new();
    xc7_bitstream::assemble_basys3(&exercise_layout(), &ledger, &mut output).unwrap();
    let parsed = Bitstream::parse(&output).unwrap();
    let fdri = parsed
        .register_writes(FDRI)
        .find(|packet| !packet.data().is_empty())
        .unwrap();
    assert_eq!(fdri.data()[0], 1);
    assert_eq!(fdri.data()[50], 0x0320);
    assert_eq!(fdri.data()[101], 0);
}

#[test]
fn assembly_rejects_unresolved_and_conflicting_features() {
    let set_bit = "enable\t0\tnextpnr\tTEST\tbit_mapping\t00000000_000_00=1\n";
    let clear_bit = "disable\t0\tnextpnr\tTEST\tbit_mapping\t00000000_000_00=0\n";
    let unresolved = "unknown\t0\tnextpnr\tTEST\tmissing_mapping\t\n";
    for ledger in [
        format!("{LEDGER_HEADER}{set_bit}{clear_bit}"),
        format!("{LEDGER_HEADER}{unresolved}"),
    ] {
        let mut output = Vec::new();
        assert!(xc7_bitstream::assemble_basys3(&exercise_layout(), &ledger, &mut output).is_err());
        assert!(output.is_empty());
    }
}

#[test]
fn assembly_writes_the_layout_idcode_for_other_parts() {
    // The PYNQ-Z2 Zynq-7020 IDCODE with a short layout: the part comes from the layout, not the encoder.
    let layout = "idcode 03727093\n00000000 128\n00000080 36\n";
    let ledger = format!("{LEDGER_HEADER}test\t0\tnextpnr\tTEST\tbit_mapping\t00000000_000_00=1\n");
    let mut output = Vec::new();
    xc7_bitstream::assemble_basys3(layout, &ledger, &mut output).unwrap();
    let parsed = Bitstream::parse(&output).unwrap();
    let ids: Vec<u32> = parsed
        .register_writes(IDCODE)
        .map(|packet| packet.data()[0])
        .collect();
    assert_eq!(ids, [0x0372_7093]);
}
