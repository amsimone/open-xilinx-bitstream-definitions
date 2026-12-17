use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;

use xc7_bitstream::{Bitstream, CRC, FAR, FDRI, IDCODE};

const USAGE: &str = "Usage: xc7-bitstream <inspect|verify-crc|roundtrip|payload|fdri> <input.bit|input.bin> [new-output-file]\n       xc7-bitstream assemble [--crc] [--startup-cor0 HEX] <part-layout> <feature-ledger.tsv> <new-output.bin>";

fn main() -> ExitCode {
    match run(std::env::args_os().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<OsString>) -> Result<(), Box<dyn Error>> {
    if let [command, options @ ..] = args.as_slice() {
        // assemble-basys3 is the earlier name of the same part-independent command.
        if command == "assemble" || command == "assemble-basys3" {
            let [flags @ .., layout, ledger, output] = options else {
                return Err(USAGE.into());
            };
            let (crc, startup) = match flags {
                [] => (false, None),
                [flag] if flag == "--crc" => (true, None),
                [flag, word] if flag == "--startup-cor0" => (false, Some(cor0_word(word)?)),
                [check, flag, word] if check == "--crc" && flag == "--startup-cor0" => {
                    (true, Some(cor0_word(word)?))
                }
                _ => return Err(USAGE.into()),
            };
            return assemble(layout, ledger, output, crc, startup);
        }
    }
    let command = match args.as_slice() {
        [command, _] if command == "inspect" => "inspect",
        [command, _] if command == "verify-crc" => "verify-crc",
        [command, _, _] if command == "roundtrip" => "roundtrip",
        [command, _, _] if command == "payload" => "payload",
        [command, _, _] if command == "fdri" => "fdri",
        _ => return Err(USAGE.into()),
    };
    let input_path = Path::new(&args[1]);
    let input = fs::read(input_path)?;
    let stream = Bitstream::parse(&input)?;
    if command == "inspect" {
        print_summary(&stream);
        return Ok(());
    }
    if command == "verify-crc" {
        let checks = stream.configuration_crc_checks()?;
        if checks.is_empty() {
            return Err("no explicit configuration CRC checks in this bitstream".into());
        }
        for check in &checks {
            if check.expected != check.stored {
                return Err(format!(
                    "configuration CRC mismatch at word {} after sync: stored {:08x}, expected {:08x}",
                    check.word_offset, check.stored, check.expected
                )
                .into());
            }
        }
        println!("Verified {} configuration CRC checks", checks.len());
        return Ok(());
    }
    if command == "fdri"
        && stream
            .register_writes(FDRI)
            .all(|packet| packet.data().is_empty())
    {
        return Err("no FDRI data in this bitstream".into());
    }

    let output_path = Path::new(&args[2]);
    let mut output = BufWriter::new(
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output_path)?,
    );
    match command {
        "roundtrip" => stream.write(&mut output)?,
        "payload" => stream.write_payload(&mut output)?,
        "fdri" => {
            for packet in stream.register_writes(FDRI) {
                for word in packet.data() {
                    output.write_all(&word.to_be_bytes())?;
                }
            }
        }
        _ => unreachable!(),
    }
    output.flush()?;
    Ok(())
}

fn cor0_word(word: &OsString) -> Result<u32, Box<dyn Error>> {
    let text = word.to_str().ok_or("expected a hexadecimal COR0 word")?;
    let digits = text.strip_prefix("0x").unwrap_or(text);
    Ok(u32::from_str_radix(digits, 16)?)
}

fn assemble(
    layout: &OsString,
    ledger: &OsString,
    output: &OsString,
    crc: bool,
    startup_cor0: Option<u32>,
) -> Result<(), Box<dyn Error>> {
    let layout = fs::read_to_string(layout)?;
    let ledger = fs::read_to_string(ledger)?;
    let mut bytes = Vec::new();
    if let Some(cor0) = startup_cor0 {
        xc7_bitstream::assemble_basys3_with_startup(&layout, &ledger, &mut bytes, cor0, crc)?;
    } else if crc {
        xc7_bitstream::assemble_basys3_with_crc(&layout, &ledger, &mut bytes)?;
    } else {
        xc7_bitstream::assemble_basys3(&layout, &ledger, &mut bytes)?;
    }
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?;
    output.write_all(&bytes)?;
    Ok(())
}

fn print_summary(stream: &Bitstream<'_>) {
    if let Some(header) = stream.header() {
        for field in header {
            let label = match field.tag {
                b'a' => "Design",
                b'b' => "Part",
                b'c' => "Date",
                b'd' => "Time",
                _ => continue,
            };
            let text = field.value.strip_suffix(&[0]).unwrap_or(field.value);
            println!("{label}: {}", String::from_utf8_lossy(text));
        }
    }
    println!("Packet headers: {}", stream.packets().len());
    for (label, register) in [("IDCODE", IDCODE), ("FAR", FAR), ("CRC", CRC)] {
        for word in stream
            .register_writes(register)
            .flat_map(|packet| packet.data())
        {
            println!("{label}: 0x{word:08x}");
        }
    }
    for packet in stream
        .register_writes(FDRI)
        .filter(|packet| !packet.data().is_empty())
    {
        println!(
            "FDRI: {} words in type {}",
            packet.word_count(),
            packet.packet_type().unwrap()
        );
    }
}
