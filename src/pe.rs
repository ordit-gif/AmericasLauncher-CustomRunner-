//! Read-only PE/COFF metadata inspection. This does not load or execute binaries.

use std::{fmt, fs, path::Path};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeSection {
    pub name: String,
    pub virtual_size: u32,
    pub virtual_address: u32,
    pub raw_size: u32,
    pub raw_offset: u32,
    pub characteristics: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeInfo {
    pub machine: u16,
    pub machine_name: &'static str,
    pub timestamp: u32,
    pub characteristics: u16,
    pub entry_point_rva: u32,
    pub image_base: u64,
    pub section_count: u16,
    pub optional_header_magic: u16,
    pub subsystem: u16,
    pub sections: Vec<PeSection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeError(pub String);

impl fmt::Display for PeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PeError {}

fn read_u16(data: &[u8], offset: usize) -> Result<u16, PeError> {
    let bytes = data
        .get(
            offset
                ..offset
                    .checked_add(2)
                    .ok_or_else(|| PeError("Offset overflow".into()))?,
        )
        .ok_or_else(|| PeError(format!("Truncated PE file at offset 0x{offset:X}")))?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32, PeError> {
    let bytes = data
        .get(
            offset
                ..offset
                    .checked_add(4)
                    .ok_or_else(|| PeError("Offset overflow".into()))?,
        )
        .ok_or_else(|| PeError(format!("Truncated PE file at offset 0x{offset:X}")))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_u64(data: &[u8], offset: usize) -> Result<u64, PeError> {
    let bytes = data
        .get(
            offset
                ..offset
                    .checked_add(8)
                    .ok_or_else(|| PeError("Offset overflow".into()))?,
        )
        .ok_or_else(|| PeError(format!("Truncated PE file at offset 0x{offset:X}")))?;
    Ok(u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]))
}

fn machine_name(machine: u16) -> &'static str {
    match machine {
        0x014c => "x86",
        0x8664 => "x86_64",
        0xAA64 => "ARM64",
        0xA641 => "ARM64EC",
        0x01c0 | 0x01c4 => "ARM",
        _ => "unknown",
    }
}

/// Parse PE headers and section metadata without mapping or executing the file.
pub fn parse(data: &[u8]) -> Result<PeInfo, PeError> {
    if data.get(0..2) != Some(b"MZ") {
        return Err(PeError(
            "Missing DOS MZ signature; not a PE executable".into(),
        ));
    }

    let pe_offset = read_u32(data, 0x3c)? as usize;
    if pe_offset < 0x40 {
        return Err(PeError("PE header overlaps the DOS header".into()));
    }
    let signature = data
        .get(
            pe_offset
                ..pe_offset
                    .checked_add(4)
                    .ok_or_else(|| PeError("PE header offset overflow".into()))?,
        )
        .ok_or_else(|| PeError("PE header is outside the file".into()))?;
    if signature != b"PE\0\0" {
        return Err(PeError("Invalid PE signature".into()));
    }

    let coff = pe_offset
        .checked_add(4)
        .ok_or_else(|| PeError("COFF offset overflow".into()))?;
    let machine = read_u16(data, coff)?;
    let section_count = read_u16(data, coff + 2)?;
    let timestamp = read_u32(data, coff + 4)?;
    let optional_size = read_u16(data, coff + 16)? as usize;
    let characteristics = read_u16(data, coff + 18)?;
    let optional = coff
        .checked_add(20)
        .ok_or_else(|| PeError("Optional header offset overflow".into()))?;
    let optional_end = optional
        .checked_add(optional_size)
        .ok_or_else(|| PeError("Optional header size overflow".into()))?;
    if optional_end > data.len() || optional_size < 2 {
        return Err(PeError("Optional header is truncated or too small".into()));
    }

    let magic = read_u16(data, optional)?;
    if magic != 0x10b && magic != 0x20b {
        return Err(PeError(format!(
            "Unsupported PE optional-header magic 0x{magic:04X}"
        )));
    }
    let minimum_optional_size = if magic == 0x10b { 96 } else { 112 };
    if optional_size < minimum_optional_size {
        return Err(PeError(format!(
            "Optional header size {optional_size} is smaller than the {minimum_optional_size}-byte minimum for this format"
        )));
    }

    let machine_matches_magic = match machine {
        0x014c | 0x01c0 | 0x01c4 => magic == 0x10b,
        0x8664 | 0xAA64 | 0xA641 => magic == 0x20b,
        _ => true,
    };
    if !machine_matches_magic {
        return Err(PeError(format!(
            "Machine type 0x{machine:04X} does not match optional-header magic 0x{magic:04X}"
        )));
    }

    let entry_point_rva = read_u32(data, optional + 16)?;
    let image_base = match magic {
        0x10b => read_u32(data, optional + 28)? as u64,
        0x20b => read_u64(data, optional + 24)?,
        _ => unreachable!("optional-header magic validated above"),
    };
    let subsystem = read_u16(data, optional + 68)?;
    let section_table_size = (section_count as usize)
        .checked_mul(40)
        .ok_or_else(|| PeError("Section table size overflow".into()))?;
    let section_table_end = optional_end
        .checked_add(section_table_size)
        .ok_or_else(|| PeError("Section table offset overflow".into()))?;
    if section_table_end > data.len() {
        return Err(PeError("Section table is truncated".into()));
    }

    let mut sections = Vec::with_capacity(section_count as usize);
    let mut raw_ranges: Vec<(usize, usize, String)> = Vec::new();
    for index in 0..section_count as usize {
        let offset = optional_end + index * 40;
        let name_bytes = &data[offset..offset + 8];
        let name_len = name_bytes.iter().position(|byte| *byte == 0).unwrap_or(8);
        let name = String::from_utf8_lossy(&name_bytes[..name_len]).into_owned();
        let raw_size = read_u32(data, offset + 16)?;
        let raw_offset = read_u32(data, offset + 20)?;
        let raw_end = (raw_offset as usize)
            .checked_add(raw_size as usize)
            .ok_or_else(|| PeError("Section raw-data range overflow".into()))?;
        if raw_size > 0 && (raw_offset as usize) < section_table_end {
            return Err(PeError(format!(
                "Section '{name}' raw data overlaps PE headers"
            )));
        }
        if raw_end > data.len() {
            return Err(PeError(format!(
                "Section '{name}' raw data extends beyond the file"
            )));
        }
        if raw_size > 0 {
            if let Some((_, _, previous_name)) = raw_ranges
                .iter()
                .find(|(start, end, _)| (raw_offset as usize) < *end && *start < raw_end)
            {
                return Err(PeError(format!(
                    "Section '{name}' raw data overlaps section '{previous_name}'"
                )));
            }
            raw_ranges.push((raw_offset as usize, raw_end, name.clone()));
        }

        sections.push(PeSection {
            name,
            virtual_size: read_u32(data, offset + 8)?,
            virtual_address: read_u32(data, offset + 12)?,
            raw_size,
            raw_offset,
            characteristics: read_u32(data, offset + 36)?,
        });
    }

    Ok(PeInfo {
        machine,
        machine_name: machine_name(machine),
        timestamp,
        characteristics,
        entry_point_rva,
        image_base,
        section_count,
        optional_header_magic: magic,
        subsystem,
        sections,
    })
}

pub fn inspect_file(path: &Path) -> Result<PeInfo, PeError> {
    let bytes = fs::read(path)
        .map_err(|error| PeError(format!("Could not read '{}': {error}", path.display())))?;
    parse(&bytes)
}

pub fn subsystem_name(subsystem: u16) -> &'static str {
    match subsystem {
        1 => "native",
        2 => "Windows GUI",
        3 => "Windows console",
        9 => "Windows CE GUI",
        10 => "EFI application",
        11 => "EFI boot service driver",
        12 => "EFI runtime driver",
        13 => "EFI ROM",
        14 => "Xbox",
        16 => "Windows boot application",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0u8; 0x400];
        bytes[0..2].copy_from_slice(b"MZ");
        bytes[0x3c..0x40].copy_from_slice(&(0x80u32).to_le_bytes());
        bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
        let coff = 0x84;
        bytes[coff..coff + 2].copy_from_slice(&(0x8664u16).to_le_bytes());
        bytes[coff + 2..coff + 4].copy_from_slice(&(1u16).to_le_bytes());
        bytes[coff + 4..coff + 8].copy_from_slice(&(1_700_000_000u32).to_le_bytes());
        bytes[coff + 16..coff + 18].copy_from_slice(&(0xF0u16).to_le_bytes());
        bytes[coff + 18..coff + 20].copy_from_slice(&(0x0022u16).to_le_bytes());
        let optional = coff + 20;
        bytes[optional..optional + 2].copy_from_slice(&(0x20bu16).to_le_bytes());
        bytes[optional + 16..optional + 20].copy_from_slice(&(0x1000u32).to_le_bytes());
        bytes[optional + 24..optional + 32].copy_from_slice(&(0x0000000140000000u64).to_le_bytes());
        bytes[optional + 68..optional + 70].copy_from_slice(&(3u16).to_le_bytes());
        let section = optional + 0xF0;
        bytes[section..section + 5].copy_from_slice(b".text");
        bytes[section + 8..section + 12].copy_from_slice(&(0x1000u32).to_le_bytes());
        bytes[section + 12..section + 16].copy_from_slice(&(0x1000u32).to_le_bytes());
        bytes[section + 16..section + 20].copy_from_slice(&(0x200u32).to_le_bytes());
        bytes[section + 20..section + 24].copy_from_slice(&(0x200u32).to_le_bytes());
        bytes[section + 36..section + 40].copy_from_slice(&(0x60000020u32).to_le_bytes());
        bytes
    }

    #[test]
    fn parses_x64_pe_and_section_metadata() {
        let info = parse(&fixture()).expect("valid fixture");
        assert_eq!(info.machine_name, "x86_64");
        assert_eq!(info.timestamp, 1_700_000_000);
        assert_eq!(info.characteristics, 0x0022);
        assert_eq!(info.entry_point_rva, 0x1000);
        assert_eq!(info.image_base, 0x0000000140000000);
        assert_eq!(info.section_count, 1);
        assert_eq!(info.optional_header_magic, 0x20b);
        assert_eq!(info.subsystem, 3);
        assert_eq!(info.sections[0].name, ".text");
        assert_eq!(info.sections[0].virtual_size, 0x1000);
        assert_eq!(info.sections[0].virtual_address, 0x1000);
        assert_eq!(info.sections[0].raw_size, 0x200);
        assert_eq!(info.sections[0].raw_offset, 0x200);
        assert_eq!(info.sections[0].characteristics, 0x60000020);
    }

    #[test]
    fn parses_pe32_image_base() {
        let mut bytes = fixture();
        let optional = 0x98;
        // PE32 fixture must use an x86 COFF machine type.
        bytes[0x84..0x86].copy_from_slice(&(0x014cu16).to_le_bytes());
        bytes[optional..optional + 2].copy_from_slice(&(0x10bu16).to_le_bytes());
        bytes[optional + 24..optional + 28].fill(0);
        bytes[optional + 28..optional + 32].copy_from_slice(&(0x00400000u32).to_le_bytes());
        let info = parse(&bytes).expect("valid PE32 fixture");
        assert_eq!(info.image_base, 0x00400000);
    }

    #[test]
    fn rejects_pe_header_inside_dos_header() {
        let mut bytes = fixture();
        bytes[0x3c..0x40].copy_from_slice(&(0x20u32).to_le_bytes());
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn rejects_machine_and_optional_header_mismatch() {
        let mut bytes = fixture();
        let coff = 0x84;
        bytes[coff..coff + 2].copy_from_slice(&(0x014cu16).to_le_bytes());
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn rejects_overlapping_section_raw_data() {
        let mut bytes = fixture();
        bytes.extend_from_slice(&[0u8; 40]);
        let second = 0x1B0;
        bytes[second..second + 5].copy_from_slice(b".data");
        bytes[second + 8..second + 12].copy_from_slice(&(0x1000u32).to_le_bytes());
        bytes[second + 12..second + 16].copy_from_slice(&(0x2000u32).to_le_bytes());
        bytes[second + 16..second + 20].copy_from_slice(&(0x100u32).to_le_bytes());
        bytes[second + 20..second + 24].copy_from_slice(&(0x280u32).to_le_bytes());
        bytes[0x86..0x88].copy_from_slice(&(2u16).to_le_bytes());
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn rejects_section_raw_data_outside_file() {
        let mut bytes = fixture();
        let section = 0x188;
        bytes[section + 20..section + 24].copy_from_slice(&(0x3F00u32).to_le_bytes());
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn rejects_truncated_optional_header() {
        let mut bytes = fixture();
        let coff = 0x84;
        bytes[coff + 16..coff + 18].copy_from_slice(&(70u16).to_le_bytes());
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn rejects_non_pe_input() {
        assert!(parse(b"not a PE file").is_err());
    }

    #[test]
    fn rejects_truncated_section_table() {
        let mut bytes = fixture();
        bytes.truncate(0x180);
        assert!(parse(&bytes).is_err());
    }
}
