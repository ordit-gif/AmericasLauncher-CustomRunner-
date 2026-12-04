#![allow(dead_code)] // Public memory API is staged for the interpreter milestone.

//! Safe, deterministic guest-memory model backed by owned Rust buffers.
//! This is not host virtual memory, process memory access, or Xbox emulation.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryPermissions {
    pub read: bool,
    pub write: bool,
    pub execute: bool,
}

impl MemoryPermissions {
    pub const READ_ONLY: Self = Self {
        read: true,
        write: false,
        execute: false,
    };
    pub const READ_WRITE: Self = Self {
        read: true,
        write: true,
        execute: false,
    };
    pub const READ_EXECUTE: Self = Self {
        read: true,
        write: false,
        execute: true,
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryError {
    EmptyRegion,
    AddressOverflow,
    AddressLimitExceeded,
    OverlappingRegion,
    UnmappedAddress,
    RangeCrossesRegion,
    ReadDenied,
    WriteDenied,
    ExecuteDenied,
}

impl std::fmt::Display for MemoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::EmptyRegion => "region or access must not be empty",
            Self::AddressOverflow => "guest address arithmetic overflow",
            Self::AddressLimitExceeded => "guest address limit exceeded",
            Self::OverlappingRegion => "region overlaps an existing mapping",
            Self::UnmappedAddress => "address is not mapped",
            Self::RangeCrossesRegion => "access crosses a region boundary",
            Self::ReadDenied => "read permission denied",
            Self::WriteDenied => "write permission denied",
            Self::ExecuteDenied => "execute permission denied",
        })
    }
}

impl std::error::Error for MemoryError {}

#[derive(Debug, Clone)]
struct Region {
    end: u64,
    bytes: Vec<u8>,
    permissions: MemoryPermissions,
}

#[derive(Debug, Clone)]
pub struct MemorySpace {
    address_limit: u64,
    regions: BTreeMap<u64, Region>,
}

impl MemorySpace {
    pub fn new(address_limit: u64) -> Self {
        Self {
            address_limit,
            regions: BTreeMap::new(),
        }
    }

    pub fn region_count(&self) -> usize {
        self.regions.len()
    }

    pub fn map_region(
        &mut self,
        base: u64,
        bytes: Vec<u8>,
        permissions: MemoryPermissions,
    ) -> Result<(), MemoryError> {
        if bytes.is_empty() {
            return Err(MemoryError::EmptyRegion);
        }
        let len = u64::try_from(bytes.len()).map_err(|_| MemoryError::AddressOverflow)?;
        let end = base.checked_add(len).ok_or(MemoryError::AddressOverflow)?;
        if end > self.address_limit {
            return Err(MemoryError::AddressLimitExceeded);
        }
        if self
            .regions
            .range(..=base)
            .next_back()
            .is_some_and(|(_, region)| region.end > base)
            || self
                .regions
                .range(base..)
                .next()
                .is_some_and(|(&next, _)| end > next)
        {
            return Err(MemoryError::OverlappingRegion);
        }
        self.regions.insert(
            base,
            Region {
                end,
                bytes,
                permissions,
            },
        );
        Ok(())
    }

    pub fn unmap_region(&mut self, base: u64) -> Result<(), MemoryError> {
        self.regions
            .remove(&base)
            .map(|_| ())
            .ok_or(MemoryError::UnmappedAddress)
    }

    pub fn read(&self, address: u64, length: usize) -> Result<Vec<u8>, MemoryError> {
        let (base, offset, end_offset) = self.resolve(address, length)?;
        let region = self
            .regions
            .get(&base)
            .ok_or(MemoryError::UnmappedAddress)?;
        if !region.permissions.read {
            return Err(MemoryError::ReadDenied);
        }
        Ok(region.bytes[offset..end_offset].to_vec())
    }

    pub fn write(&mut self, address: u64, bytes: &[u8]) -> Result<(), MemoryError> {
        let (base, offset, end_offset) = self.resolve(address, bytes.len())?;
        let region = self
            .regions
            .get_mut(&base)
            .ok_or(MemoryError::UnmappedAddress)?;
        if !region.permissions.write {
            return Err(MemoryError::WriteDenied);
        }
        region.bytes[offset..end_offset].copy_from_slice(bytes);
        Ok(())
    }

    pub fn validate_execute(&self, address: u64) -> Result<(), MemoryError> {
        let (_, region) = self
            .regions
            .range(..=address)
            .next_back()
            .ok_or(MemoryError::UnmappedAddress)?;
        if address >= region.end {
            return Err(MemoryError::UnmappedAddress);
        }
        if region.permissions.execute {
            Ok(())
        } else {
            Err(MemoryError::ExecuteDenied)
        }
    }

    fn resolve(&self, address: u64, length: usize) -> Result<(u64, usize, usize), MemoryError> {
        if length == 0 {
            return Err(MemoryError::EmptyRegion);
        }
        let len = u64::try_from(length).map_err(|_| MemoryError::AddressOverflow)?;
        let end = address
            .checked_add(len)
            .ok_or(MemoryError::AddressOverflow)?;
        if end > self.address_limit {
            return Err(MemoryError::AddressLimitExceeded);
        }
        let (&base, region) = self
            .regions
            .range(..=address)
            .next_back()
            .ok_or(MemoryError::UnmappedAddress)?;
        if address >= region.end {
            return Err(MemoryError::UnmappedAddress);
        }
        if end > region.end {
            return Err(MemoryError::RangeCrossesRegion);
        }
        let offset = usize::try_from(address - base).map_err(|_| MemoryError::AddressOverflow)?;
        let end_offset = offset
            .checked_add(length)
            .ok_or(MemoryError::AddressOverflow)?;
        Ok((base, offset, end_offset))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_reads_and_writes() {
        let mut m = MemorySpace::new(0x10000);
        m.map_region(0x1000, vec![1, 2, 3, 4], MemoryPermissions::READ_WRITE)
            .unwrap();
        assert_eq!(m.read(0x1001, 2).unwrap(), vec![2, 3]);
        m.write(0x1002, &[8, 9]).unwrap();
        assert_eq!(m.read(0x1000, 4).unwrap(), vec![1, 2, 8, 9]);
    }

    #[test]
    fn enforces_permissions() {
        let mut m = MemorySpace::new(0x1000);
        m.map_region(0x100, vec![0; 4], MemoryPermissions::READ_EXECUTE)
            .unwrap();
        assert_eq!(m.write(0x100, &[1]), Err(MemoryError::WriteDenied));
        assert!(m.validate_execute(0x100).is_ok());
        m.map_region(0x200, vec![0; 4], MemoryPermissions::READ_ONLY)
            .unwrap();
        assert_eq!(m.validate_execute(0x200), Err(MemoryError::ExecuteDenied));
    }

    #[test]
    fn rejects_empty_overlap_and_limit() {
        let mut m = MemorySpace::new(0x1000);
        assert_eq!(
            m.map_region(0x100, vec![], MemoryPermissions::READ_ONLY),
            Err(MemoryError::EmptyRegion)
        );
        m.map_region(0x100, vec![0; 8], MemoryPermissions::READ_ONLY)
            .unwrap();
        assert_eq!(
            m.map_region(0x107, vec![0; 2], MemoryPermissions::READ_ONLY),
            Err(MemoryError::OverlappingRegion)
        );
        assert_eq!(
            m.map_region(0xfff, vec![0; 2], MemoryPermissions::READ_ONLY),
            Err(MemoryError::AddressLimitExceeded)
        );
    }

    #[test]
    fn rejects_unmapped_cross_boundary_and_overflow() {
        let mut m = MemorySpace::new(u64::MAX);
        m.map_region(0x100, vec![1, 2], MemoryPermissions::READ_ONLY)
            .unwrap();
        assert_eq!(m.read(0x200, 1), Err(MemoryError::UnmappedAddress));
        assert_eq!(m.read(0x101, 2), Err(MemoryError::RangeCrossesRegion));
        assert_eq!(m.read(u64::MAX, 2), Err(MemoryError::AddressOverflow));
    }

    #[test]
    fn adjacent_regions_and_unmap() {
        let mut m = MemorySpace::new(0x1000);
        m.map_region(0x100, vec![1, 2], MemoryPermissions::READ_ONLY)
            .unwrap();
        m.map_region(0x102, vec![3, 4], MemoryPermissions::READ_ONLY)
            .unwrap();
        assert_eq!(m.region_count(), 2);
        m.unmap_region(0x100).unwrap();
        assert_eq!(m.region_count(), 1);
        assert_eq!(m.read(0x100, 1), Err(MemoryError::UnmappedAddress));
    }

    #[test]
    fn rejects_zero_length_access() {
        let mut m = MemorySpace::new(0x1000);
        m.map_region(0x100, vec![1], MemoryPermissions::READ_WRITE)
            .unwrap();
        assert_eq!(m.read(0x100, 0), Err(MemoryError::EmptyRegion));
        assert_eq!(m.write(0x100, &[]), Err(MemoryError::EmptyRegion));
    }
}
