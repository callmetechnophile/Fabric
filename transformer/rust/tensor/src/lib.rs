//! MTX V0.1 tensor descriptor, status codes, and overflow-safe addressing.
//!
//! No process-local raw pointers are stored or serialized by this crate.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Current ABI major version for the tensor descriptor contract.
pub const ABI_MAJOR: u16 = 1;
/// Current ABI minor version for the tensor descriptor contract.
pub const ABI_MINOR: u16 = 0;
/// Maximum rank representable in the V0.1 tensor descriptor.
pub const MAX_RANK: usize = 8;
/// Minimum base/offset alignment in bytes for owned tensor buffers.
pub const MIN_ALIGNMENT: u32 = 64;
/// Maximum length in bytes of a shared-memory region identifier.
pub const MAX_REGION_ID_LEN: usize = 64;
/// Size of an IEEE-754 FP32 element in bytes.
pub const F32_BYTES: u64 = 4;

/// Stable cross-language status codes matching `abi/status_codes.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum StatusCode {
    Ok = 0,
    ErrProtocolVersion = 1,
    ErrMalformedMessage = 2,
    ErrUnknownOp = 3,
    ErrRequestIdMismatch = 4,
    ErrInvalidDescriptor = 10,
    ErrOverflow = 11,
    ErrOutOfBounds = 12,
    ErrInvalidRegionId = 13,
    ErrStaleGeneration = 14,
    ErrAccessViolation = 15,
    ErrShmIo = 16,
    ErrStateViolation = 17,
    ErrValueMismatch = 20,
    ErrWorkerIo = 21,
    ErrInternal = 99,
}

impl StatusCode {
    #[must_use]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    #[must_use]
    pub const fn from_i32(code: i32) -> Option<Self> {
        match code {
            0 => Some(Self::Ok),
            1 => Some(Self::ErrProtocolVersion),
            2 => Some(Self::ErrMalformedMessage),
            3 => Some(Self::ErrUnknownOp),
            4 => Some(Self::ErrRequestIdMismatch),
            10 => Some(Self::ErrInvalidDescriptor),
            11 => Some(Self::ErrOverflow),
            12 => Some(Self::ErrOutOfBounds),
            13 => Some(Self::ErrInvalidRegionId),
            14 => Some(Self::ErrStaleGeneration),
            15 => Some(Self::ErrAccessViolation),
            16 => Some(Self::ErrShmIo),
            17 => Some(Self::ErrStateViolation),
            20 => Some(Self::ErrValueMismatch),
            21 => Some(Self::ErrWorkerIo),
            99 => Some(Self::ErrInternal),
            _ => None,
        }
    }
}

/// Supported element data types in MTX V0.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DType {
    F32,
}

impl DType {
    #[must_use]
    pub const fn size_bytes(self) -> u64 {
        match self {
            Self::F32 => F32_BYTES,
        }
    }
}

/// Access mode advertised in the tensor descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessMode {
    ReadOnly,
    WriteOnly,
    ReadWrite,
}

impl AccessMode {
    #[must_use]
    pub const fn allows_read(self) -> bool {
        matches!(self, Self::ReadOnly | Self::ReadWrite)
    }

    #[must_use]
    pub const fn allows_write(self) -> bool {
        matches!(self, Self::WriteOnly | Self::ReadWrite)
    }
}

/// Explicit contiguous storage order used when computing strides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContiguousLayout {
    RowMajor,
    ColMajor,
}

/// Cross-process tensor descriptor with no process-local pointers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TensorDescriptor {
    pub abi_major: u16,
    pub abi_minor: u16,
    pub region_id: String,
    pub generation: u64,
    pub offset_bytes: u64,
    pub capacity_bytes: u64,
    pub rank: u32,
    pub dims: Vec<u64>,
    pub strides: Vec<u64>,
    pub dtype: DType,
    pub access: AccessMode,
    pub alignment: u32,
}

/// Validated structural summary of a descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutSummary {
    pub numel: u64,
    pub max_element_offset: Option<u64>,
    pub required_end_bytes: u64,
}

/// Errors produced by tensor descriptor validation and indexing.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TensorError {
    #[error("invalid descriptor: {0}")]
    InvalidDescriptor(String),
    #[error("invalid region id: {0}")]
    InvalidRegionId(String),
    #[error("arithmetic overflow: {0}")]
    Overflow(String),
    #[error("out of bounds: {0}")]
    OutOfBounds(String),
    #[error("access violation: {0}")]
    AccessViolation(String),
}

impl TensorError {
    #[must_use]
    pub const fn status_code(&self) -> StatusCode {
        match self {
            Self::InvalidDescriptor(_) => StatusCode::ErrInvalidDescriptor,
            Self::InvalidRegionId(_) => StatusCode::ErrInvalidRegionId,
            Self::Overflow(_) => StatusCode::ErrOverflow,
            Self::OutOfBounds(_) => StatusCode::ErrOutOfBounds,
            Self::AccessViolation(_) => StatusCode::ErrAccessViolation,
        }
    }
}

/// Validates that a region ID is a safe ASCII identifier with no path separators.
pub fn validate_region_id(region_id: &str) -> Result<(), TensorError> {
    if region_id.is_empty() {
        return Err(TensorError::InvalidRegionId(
            "region_id must not be empty".to_owned(),
        ));
    }
    if region_id.len() > MAX_REGION_ID_LEN {
        return Err(TensorError::InvalidRegionId(format!(
            "region_id length {} exceeds max {MAX_REGION_ID_LEN}",
            region_id.len()
        )));
    }
    if !region_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(TensorError::InvalidRegionId(
            "region_id must contain only ASCII [A-Za-z0-9_-]".to_owned(),
        ));
    }
    Ok(())
}

/// Computes contiguous positive element strides for the requested layout.
pub fn compute_contiguous_strides(
    dims: &[u64],
    layout: ContiguousLayout,
) -> Result<Vec<u64>, TensorError> {
    if dims.is_empty() || dims.len() > MAX_RANK {
        return Err(TensorError::InvalidDescriptor(format!(
            "rank {} must be in 1..={MAX_RANK}",
            dims.len()
        )));
    }
    let mut strides = vec![1_u64; dims.len()];
    match layout {
        ContiguousLayout::RowMajor => {
            let mut acc = 1_u64;
            for i in (0..dims.len()).rev() {
                strides[i] = acc;
                if dims[i] > 0 {
                    acc = acc.checked_mul(dims[i]).ok_or_else(|| {
                        TensorError::Overflow("row-major stride overflow".to_owned())
                    })?;
                }
            }
        }
        ContiguousLayout::ColMajor => {
            let mut acc = 1_u64;
            for i in 0..dims.len() {
                strides[i] = acc;
                if dims[i] > 0 {
                    acc = acc.checked_mul(dims[i]).ok_or_else(|| {
                        TensorError::Overflow("column-major stride overflow".to_owned())
                    })?;
                }
            }
        }
    }
    Ok(strides)
}

/// Exact IEEE-754 FP32 deterministic test pattern shared between Rust and Julia.
///
/// Every value `(seed + flat_idx * 17) % 1021 * 0.03125` is represented exactly in FP32.
#[must_use]
pub const fn test_pattern_value(seed: u64, flat_idx: u64) -> f32 {
    let mixed = seed.wrapping_add(flat_idx.wrapping_mul(17)) % 1021;
    (mixed as u32) as f32 * 0.03125_f32
}

impl TensorDescriptor {
    /// Constructs a validated contiguous FP32 descriptor.
    pub fn new_contiguous_f32(
        region_id: impl Into<String>,
        generation: u64,
        offset_bytes: u64,
        capacity_bytes: u64,
        dims: Vec<u64>,
        layout: ContiguousLayout,
        access: AccessMode,
    ) -> Result<Self, TensorError> {
        let strides = compute_contiguous_strides(&dims, layout)?;
        let rank = u32::try_from(dims.len())
            .map_err(|_| TensorError::InvalidDescriptor("rank does not fit in u32".to_owned()))?;
        let desc = Self {
            abi_major: ABI_MAJOR,
            abi_minor: ABI_MINOR,
            region_id: region_id.into(),
            generation,
            offset_bytes,
            capacity_bytes,
            rank,
            dims,
            strides,
            dtype: DType::F32,
            access,
            alignment: MIN_ALIGNMENT,
        };
        let _ = desc.validate()?;
        Ok(desc)
    }

    /// Validates all structural, alignment, overflow, and capacity invariants.
    pub fn validate(&self) -> Result<LayoutSummary, TensorError> {
        if self.abi_major != ABI_MAJOR {
            return Err(TensorError::InvalidDescriptor(format!(
                "unsupported abi_major {} (expected {ABI_MAJOR})",
                self.abi_major
            )));
        }
        validate_region_id(&self.region_id)?;
        if self.generation == 0 {
            return Err(TensorError::InvalidDescriptor(
                "generation must be >= 1".to_owned(),
            ));
        }
        if self.alignment < MIN_ALIGNMENT || !self.alignment.is_power_of_two() {
            return Err(TensorError::InvalidDescriptor(format!(
                "alignment {} must be a power of two and >= {MIN_ALIGNMENT}",
                self.alignment
            )));
        }
        if !self.offset_bytes.is_multiple_of(u64::from(self.alignment)) {
            return Err(TensorError::InvalidDescriptor(format!(
                "offset_bytes {} is not aligned to {} bytes",
                self.offset_bytes, self.alignment
            )));
        }
        if self.offset_bytes > self.capacity_bytes {
            return Err(TensorError::OutOfBounds(format!(
                "offset_bytes {} exceeds capacity_bytes {}",
                self.offset_bytes, self.capacity_bytes
            )));
        }

        let rank_usize = self.rank as usize;
        if rank_usize == 0 || rank_usize > MAX_RANK {
            return Err(TensorError::InvalidDescriptor(format!(
                "rank {} must be in 1..={MAX_RANK}",
                self.rank
            )));
        }
        if self.dims.len() != rank_usize || self.strides.len() != rank_usize {
            return Err(TensorError::InvalidDescriptor(format!(
                "dims len {} and strides len {} must equal rank {}",
                self.dims.len(),
                self.strides.len(),
                self.rank
            )));
        }

        let elem_size = self.dtype.size_bytes();
        let mut numel = 1_u64;
        for &d in &self.dims {
            numel = numel
                .checked_mul(d)
                .ok_or_else(|| TensorError::Overflow("element count overflow".to_owned()))?;
        }

        if numel == 0 {
            return Ok(LayoutSummary {
                numel: 0,
                max_element_offset: None,
                required_end_bytes: self.offset_bytes,
            });
        }

        let mut max_elem_offset = 0_u64;
        for (&dim, &stride) in self.dims.iter().zip(self.strides.iter()) {
            let term = (dim - 1)
                .checked_mul(stride)
                .ok_or_else(|| TensorError::Overflow("stride span overflow".to_owned()))?;
            max_elem_offset = max_elem_offset
                .checked_add(term)
                .ok_or_else(|| TensorError::Overflow("max element offset overflow".to_owned()))?;
        }

        let elem_span = max_elem_offset
            .checked_add(1)
            .ok_or_else(|| TensorError::Overflow("element span overflow".to_owned()))?;
        let byte_span = elem_span
            .checked_mul(elem_size)
            .ok_or_else(|| TensorError::Overflow("byte span overflow".to_owned()))?;
        let required_end_bytes = self
            .offset_bytes
            .checked_add(byte_span)
            .ok_or_else(|| TensorError::Overflow("end byte offset overflow".to_owned()))?;

        if required_end_bytes > self.capacity_bytes {
            return Err(TensorError::OutOfBounds(format!(
                "required_end_bytes {required_end_bytes} exceeds capacity_bytes {}",
                self.capacity_bytes
            )));
        }

        Ok(LayoutSummary {
            numel,
            max_element_offset: Some(max_elem_offset),
            required_end_bytes,
        })
    }

    /// Computes the validated byte offset within the shared region for 0-based indices.
    pub fn element_byte_offset(&self, indices: &[u64]) -> Result<u64, TensorError> {
        let _ = self.validate()?;
        if indices.len() != self.dims.len() {
            return Err(TensorError::InvalidDescriptor(format!(
                "expected {} indices, got {}",
                self.dims.len(),
                indices.len()
            )));
        }

        let mut elem_offset = 0_u64;
        for ((&idx, &dim), &stride) in indices
            .iter()
            .zip(self.dims.iter())
            .zip(self.strides.iter())
        {
            if idx >= dim {
                return Err(TensorError::OutOfBounds(format!(
                    "index {idx} out of range for dimension {dim}"
                )));
            }
            let term = idx
                .checked_mul(stride)
                .ok_or_else(|| TensorError::Overflow("index * stride overflow".to_owned()))?;
            elem_offset = elem_offset
                .checked_add(term)
                .ok_or_else(|| TensorError::Overflow("element offset overflow".to_owned()))?;
        }

        let elem_size = self.dtype.size_bytes();
        let rel_bytes = elem_offset
            .checked_mul(elem_size)
            .ok_or_else(|| TensorError::Overflow("relative byte offset overflow".to_owned()))?;
        let byte_offset = self
            .offset_bytes
            .checked_add(rel_bytes)
            .ok_or_else(|| TensorError::Overflow("byte offset overflow".to_owned()))?;
        let byte_end = byte_offset
            .checked_add(elem_size)
            .ok_or_else(|| TensorError::Overflow("element end byte offset overflow".to_owned()))?;
        if byte_end > self.capacity_bytes {
            return Err(TensorError::OutOfBounds(format!(
                "element byte range [{byte_offset}, {byte_end}) exceeds capacity_bytes {}",
                self.capacity_bytes
            )));
        }
        Ok(byte_offset)
    }

    /// Iterates logical indices in row-major order, invoking `f(flat_idx, byte_offset)`.
    pub fn for_each_byte_offset(
        &self,
        mut f: impl FnMut(u64, u64) -> Result<(), TensorError>,
    ) -> Result<u64, TensorError> {
        let summary = self.validate()?;
        if summary.numel == 0 {
            return Ok(0);
        }
        let rank = self.dims.len();
        let mut idx = vec![0_u64; rank];
        let mut flat = 0_u64;
        let elem_size = self.dtype.size_bytes();

        loop {
            let mut elem_offset = 0_u64;
            for k in 0..rank {
                elem_offset = elem_offset
                    .checked_add(idx[k].checked_mul(self.strides[k]).ok_or_else(|| {
                        TensorError::Overflow("index * stride overflow".to_owned())
                    })?)
                    .ok_or_else(|| TensorError::Overflow("element offset overflow".to_owned()))?;
            }
            let byte_offset = self
                .offset_bytes
                .checked_add(elem_offset.checked_mul(elem_size).ok_or_else(|| {
                    TensorError::Overflow("relative byte offset overflow".to_owned())
                })?)
                .ok_or_else(|| TensorError::Overflow("byte offset overflow".to_owned()))?;
            f(flat, byte_offset)?;
            flat = flat
                .checked_add(1)
                .ok_or_else(|| TensorError::Overflow("flat index overflow".to_owned()))?;

            let mut k = rank;
            let mut done = true;
            while k > 0 {
                k -= 1;
                idx[k] += 1;
                if idx[k] < self.dims[k] {
                    done = false;
                    break;
                }
                idx[k] = 0;
            }
            if done {
                break;
            }
        }
        Ok(flat)
    }

    /// Ensures non-aliasing strides for write operations (rejects zero stride on extent > 1).
    pub fn validate_non_aliasing_for_write(&self) -> Result<(), TensorError> {
        let _ = self.validate()?;
        if !self.access.allows_write() {
            return Err(TensorError::AccessViolation(
                "tensor descriptor is read-only".to_owned(),
            ));
        }
        for (&dim, &stride) in self.dims.iter().zip(self.strides.iter()) {
            if dim > 1 && stride == 0 {
                return Err(TensorError::InvalidDescriptor(
                    "zero stride with dimension > 1 aliases elements on write".to_owned(),
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_and_col_major_strides() {
        let rm = compute_contiguous_strides(&[2, 3, 4], ContiguousLayout::RowMajor).unwrap();
        assert_eq!(rm, vec![12, 4, 1]);
        let cm = compute_contiguous_strides(&[2, 3, 4], ContiguousLayout::ColMajor).unwrap();
        assert_eq!(cm, vec![1, 2, 6]);
    }

    #[test]
    fn validates_rank_limits_and_lengths() {
        let mut d = TensorDescriptor::new_contiguous_f32(
            "reg_0",
            1,
            0,
            256,
            vec![2, 3],
            ContiguousLayout::RowMajor,
            AccessMode::ReadWrite,
        )
        .unwrap();
        assert_eq!(d.validate().unwrap().numel, 6);

        d.rank = 0;
        assert_eq!(
            d.validate().unwrap_err().status_code(),
            StatusCode::ErrInvalidDescriptor
        );

        d.rank = 9;
        assert_eq!(
            d.validate().unwrap_err().status_code(),
            StatusCode::ErrInvalidDescriptor
        );

        d.rank = 3;
        assert_eq!(
            d.validate().unwrap_err().status_code(),
            StatusCode::ErrInvalidDescriptor
        );
    }

    #[test]
    fn validates_alignment_and_offset() {
        let mut d = TensorDescriptor::new_contiguous_f32(
            "reg_1",
            1,
            64,
            256,
            vec![4],
            ContiguousLayout::RowMajor,
            AccessMode::ReadWrite,
        )
        .unwrap();
        assert_eq!(d.validate().unwrap().required_end_bytes, 80);

        d.offset_bytes = 32;
        assert_eq!(
            d.validate().unwrap_err().status_code(),
            StatusCode::ErrInvalidDescriptor
        );

        d.offset_bytes = 64;
        d.alignment = 48;
        assert_eq!(
            d.validate().unwrap_err().status_code(),
            StatusCode::ErrInvalidDescriptor
        );
    }

    #[test]
    fn detects_overflow_and_out_of_bounds() {
        let d_overflow = TensorDescriptor {
            abi_major: ABI_MAJOR,
            abi_minor: ABI_MINOR,
            region_id: "r".to_owned(),
            generation: 1,
            offset_bytes: 0,
            capacity_bytes: u64::MAX,
            rank: 2,
            dims: vec![u64::MAX, 2],
            strides: vec![1, 1],
            dtype: DType::F32,
            access: AccessMode::ReadOnly,
            alignment: 64,
        };
        assert_eq!(
            d_overflow.validate().unwrap_err().status_code(),
            StatusCode::ErrOverflow
        );

        let d_stride_overflow = TensorDescriptor {
            abi_major: ABI_MAJOR,
            abi_minor: ABI_MINOR,
            region_id: "r".to_owned(),
            generation: 1,
            offset_bytes: 0,
            capacity_bytes: u64::MAX,
            rank: 1,
            dims: vec![4],
            strides: vec![u64::MAX / 2],
            dtype: DType::F32,
            access: AccessMode::ReadOnly,
            alignment: 64,
        };
        assert_eq!(
            d_stride_overflow.validate().unwrap_err().status_code(),
            StatusCode::ErrOverflow
        );

        let d_oob = TensorDescriptor {
            abi_major: ABI_MAJOR,
            abi_minor: ABI_MINOR,
            region_id: "r".to_owned(),
            generation: 1,
            offset_bytes: 64,
            capacity_bytes: 76, // only 12 bytes left, need 16
            rank: 1,
            dims: vec![4],
            strides: vec![1],
            dtype: DType::F32,
            access: AccessMode::ReadWrite,
            alignment: 64,
        };
        assert_eq!(
            d_oob.validate().unwrap_err().status_code(),
            StatusCode::ErrOutOfBounds
        );
    }

    #[test]
    fn rejects_unsafe_region_ids() {
        for bad in ["", "../escape", "a/b", "a\\b", "has space", "dot.name"] {
            assert_eq!(
                validate_region_id(bad).unwrap_err().status_code(),
                StatusCode::ErrInvalidRegionId,
                "expected rejection for {bad:?}"
            );
        }
        assert!(validate_region_id("tensor_0-A").is_ok());
        assert_eq!(
            validate_region_id(&"a".repeat(65))
                .unwrap_err()
                .status_code(),
            StatusCode::ErrInvalidRegionId
        );
    }

    #[test]
    fn positive_non_contiguous_strides_and_zero_dim() {
        let d = TensorDescriptor {
            abi_major: ABI_MAJOR,
            abi_minor: ABI_MINOR,
            region_id: "strided".to_owned(),
            generation: 2,
            offset_bytes: 64,
            capacity_bytes: 256,
            rank: 2,
            dims: vec![2, 3],
            strides: vec![10, 2],
            dtype: DType::F32,
            access: AccessMode::ReadWrite,
            alignment: 64,
        };
        // max elem offset = 1*10 + 2*2 = 14 -> 15 * 4 = 60 bytes -> end = 124
        assert_eq!(d.validate().unwrap().required_end_bytes, 124);
        assert_eq!(d.element_byte_offset(&[1, 2]).unwrap(), 64 + 14 * 4);
        assert_eq!(
            d.element_byte_offset(&[2, 0]).unwrap_err().status_code(),
            StatusCode::ErrOutOfBounds
        );

        let z = TensorDescriptor {
            dims: vec![0, 5],
            strides: vec![10, 2],
            ..d
        };
        let s = z.validate().unwrap();
        assert_eq!(s.numel, 0);
        assert_eq!(s.max_element_offset, None);
    }

    #[test]
    fn write_rejects_read_only_and_zero_stride_aliasing() {
        let ro = TensorDescriptor::new_contiguous_f32(
            "r",
            1,
            0,
            64,
            vec![4],
            ContiguousLayout::RowMajor,
            AccessMode::ReadOnly,
        )
        .unwrap();
        assert_eq!(
            ro.validate_non_aliasing_for_write()
                .unwrap_err()
                .status_code(),
            StatusCode::ErrAccessViolation
        );

        let alias = TensorDescriptor {
            abi_major: ABI_MAJOR,
            abi_minor: ABI_MINOR,
            region_id: "r".to_owned(),
            generation: 1,
            offset_bytes: 0,
            capacity_bytes: 64,
            rank: 1,
            dims: vec![3],
            strides: vec![0],
            dtype: DType::F32,
            access: AccessMode::ReadWrite,
            alignment: 64,
        };
        assert_eq!(
            alias
                .validate_non_aliasing_for_write()
                .unwrap_err()
                .status_code(),
            StatusCode::ErrInvalidDescriptor
        );
    }

    #[test]
    fn test_pattern_is_exact_fp32() {
        let v = test_pattern_value(42, 0);
        assert_eq!(v, 42.0_f32 / 32.0_f32);
        assert!((v as f64 - 42.0 / 32.0).abs() == 0.0);
    }
}
