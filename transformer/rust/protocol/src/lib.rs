//! MTX V0.1 versioned length-delimited JSON control-plane protocol.

use std::io::{Read, Write};

use mtx_tensor::{StatusCode, TensorDescriptor};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Current control-plane protocol major version.
pub const PROTOCOL_MAJOR: u16 = 1;
/// Current control-plane protocol minor version.
pub const PROTOCOL_MINOR: u16 = 0;
/// Maximum allowed control message payload size in bytes (1 MiB).
pub const MAX_FRAME_BYTES: usize = 1_048_576;
/// Maximum diagnostic string length in bytes.
pub const MAX_DIAGNOSTIC_LEN: usize = 1024;
/// Maximum interoperable unsigned integer value representable across Rust `u64` and Julia `JSON3.jl` (`Int64::MAX`).
pub const MAX_PROTOCOL_INT: u64 = i64::MAX as u64;

/// Supported ME1 control operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Handshake,
    Ping,
    TestPatternWrite,
    TestPatternVerify,
    Shutdown,
}

/// Control-plane request envelope. Contains no raw pointers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub protocol_major: u16,
    pub protocol_minor: u16,
    pub request_id: u64,
    pub op: Operation,
    #[serde(default)]
    pub shm_dir: Option<String>,
    #[serde(default)]
    pub tensors: Vec<TensorDescriptor>,
    #[serde(default)]
    pub seed: Option<u64>,
}

impl Request {
    #[must_use]
    pub fn handshake(request_id: u64, shm_dir: String) -> Self {
        Self {
            protocol_major: PROTOCOL_MAJOR,
            protocol_minor: PROTOCOL_MINOR,
            request_id,
            op: Operation::Handshake,
            shm_dir: Some(shm_dir),
            tensors: Vec::new(),
            seed: None,
        }
    }

    #[must_use]
    pub fn ping(request_id: u64) -> Self {
        Self {
            protocol_major: PROTOCOL_MAJOR,
            protocol_minor: PROTOCOL_MINOR,
            request_id,
            op: Operation::Ping,
            shm_dir: None,
            tensors: Vec::new(),
            seed: None,
        }
    }

    #[must_use]
    pub fn test_pattern_write(request_id: u64, tensor: TensorDescriptor, seed: u64) -> Self {
        Self {
            protocol_major: PROTOCOL_MAJOR,
            protocol_minor: PROTOCOL_MINOR,
            request_id,
            op: Operation::TestPatternWrite,
            shm_dir: None,
            tensors: vec![tensor],
            seed: Some(seed),
        }
    }

    #[must_use]
    pub fn test_pattern_verify(request_id: u64, tensor: TensorDescriptor, seed: u64) -> Self {
        Self {
            protocol_major: PROTOCOL_MAJOR,
            protocol_minor: PROTOCOL_MINOR,
            request_id,
            op: Operation::TestPatternVerify,
            shm_dir: None,
            tensors: vec![tensor],
            seed: Some(seed),
        }
    }

    #[must_use]
    pub fn shutdown(request_id: u64) -> Self {
        Self {
            protocol_major: PROTOCOL_MAJOR,
            protocol_minor: PROTOCOL_MINOR,
            request_id,
            op: Operation::Shutdown,
            shm_dir: None,
            tensors: Vec::new(),
            seed: None,
        }
    }
}

/// Control-plane response envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub protocol_major: u16,
    pub protocol_minor: u16,
    pub request_id: u64,
    pub status: i32,
    pub released: bool,
    pub message: String,
    #[serde(default)]
    pub elements_processed: u64,
}

impl Response {
    #[must_use]
    pub fn status_code(&self) -> Option<StatusCode> {
        StatusCode::from_i32(self.status)
    }

    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.status == StatusCode::Ok.as_i32()
    }
}

/// Protocol framing, serialization, and validation errors.
#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid frame length {0} (allowed 1..={MAX_FRAME_BYTES})")]
    InvalidFrameLength(u32),
    #[error("malformed message: {0}")]
    Malformed(String),
    #[error("unsupported protocol major version {0} (expected {PROTOCOL_MAJOR})")]
    UnsupportedVersion(u16),
    #[error("request id mismatch: expected {expected}, got {actual}")]
    RequestIdMismatch { expected: u64, actual: u64 },
    #[error(
        "integer field '{field}' value {value} exceeds max interoperable value {MAX_PROTOCOL_INT}"
    )]
    IntegerOutOfRange { field: String, value: u64 },
}

impl ProtocolError {
    #[must_use]
    pub const fn status_code(&self) -> StatusCode {
        match self {
            Self::Io(_) => StatusCode::ErrWorkerIo,
            Self::InvalidFrameLength(_) | Self::Malformed(_) | Self::IntegerOutOfRange { .. } => {
                StatusCode::ErrMalformedMessage
            }
            Self::UnsupportedVersion(_) => StatusCode::ErrProtocolVersion,
            Self::RequestIdMismatch { .. } => StatusCode::ErrRequestIdMismatch,
        }
    }
}

/// Validates that a wire integer stays within the signed 64-bit interoperable ceiling `0..=i64::MAX`.
pub fn validate_protocol_int(field: &str, value: u64) -> Result<(), ProtocolError> {
    if value > MAX_PROTOCOL_INT {
        return Err(ProtocolError::IntegerOutOfRange {
            field: field.to_owned(),
            value,
        });
    }
    Ok(())
}

/// Validates all protocol-level integer fields inside a request envelope.
pub fn validate_request(req: &Request) -> Result<(), ProtocolError> {
    validate_protocol_int("request_id", req.request_id)?;
    if let Some(seed) = req.seed {
        validate_protocol_int("seed", seed)?;
    }
    for (idx, desc) in req.tensors.iter().enumerate() {
        validate_protocol_int(&format!("tensors[{idx}].generation"), desc.generation)?;
        validate_protocol_int(&format!("tensors[{idx}].offset_bytes"), desc.offset_bytes)?;
        validate_protocol_int(
            &format!("tensors[{idx}].capacity_bytes"),
            desc.capacity_bytes,
        )?;
        for (k, &dim) in desc.dims.iter().enumerate() {
            validate_protocol_int(&format!("tensors[{idx}].dims[{k}]"), dim)?;
        }
        for (k, &stride) in desc.strides.iter().enumerate() {
            validate_protocol_int(&format!("tensors[{idx}].strides[{k}]"), stride)?;
        }
    }
    Ok(())
}

/// Validates all protocol-level integer fields inside a response envelope.
pub fn validate_response(resp: &Response) -> Result<(), ProtocolError> {
    validate_protocol_int("request_id", resp.request_id)?;
    validate_protocol_int("elements_processed", resp.elements_processed)?;
    Ok(())
}

/// Truncates a diagnostic string safely on a UTF-8 boundary to `MAX_DIAGNOSTIC_LEN` bytes.
#[must_use]
pub fn truncate_diagnostic(s: &str) -> String {
    if s.len() <= MAX_DIAGNOSTIC_LEN {
        return s.to_owned();
    }
    let mut end = MAX_DIAGNOSTIC_LEN;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}

/// Writes a single length-delimited frame (`[u32 BE len][payload]`).
pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> Result<(), ProtocolError> {
    if payload.is_empty() || payload.len() > MAX_FRAME_BYTES {
        let len_u32 = u32::try_from(payload.len()).unwrap_or(u32::MAX);
        return Err(ProtocolError::InvalidFrameLength(len_u32));
    }
    let len =
        u32::try_from(payload.len()).map_err(|_| ProtocolError::InvalidFrameLength(u32::MAX))?;
    writer.write_all(&len.to_be_bytes())?;
    writer.write_all(payload)?;
    writer.flush()?;
    Ok(())
}

/// Reads a single length-delimited frame, validating length before allocating.
pub fn read_frame<R: Read>(reader: &mut R) -> Result<Vec<u8>, ProtocolError> {
    let mut len_buf = [0_u8; 4];
    reader.read_exact(&mut len_buf)?;
    let len = u32::from_be_bytes(len_buf);
    if len == 0 || (len as usize) > MAX_FRAME_BYTES {
        return Err(ProtocolError::InvalidFrameLength(len));
    }
    let mut buf = vec![0_u8; len as usize];
    reader.read_exact(&mut buf)?;
    Ok(buf)
}

/// Validates, serializes, and sends a request frame.
pub fn send_request<W: Write>(writer: &mut W, req: &Request) -> Result<(), ProtocolError> {
    validate_request(req)?;
    let bytes = serde_json::to_vec(req).map_err(|e| ProtocolError::Malformed(e.to_string()))?;
    write_frame(writer, &bytes)
}

/// Parses and validates request JSON bytes (strict UTF-8, version, integer range, no unknown fields).
pub fn parse_request_bytes(bytes: &[u8]) -> Result<Request, ProtocolError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| ProtocolError::Malformed(format!("invalid UTF-8: {e}")))?;
    let req: Request =
        serde_json::from_str(text).map_err(|e| ProtocolError::Malformed(e.to_string()))?;
    if req.protocol_major != PROTOCOL_MAJOR {
        return Err(ProtocolError::UnsupportedVersion(req.protocol_major));
    }
    validate_request(&req)?;
    Ok(req)
}

/// Reads and parses a response frame, validating UTF-8 and protocol major version.
pub fn recv_response<R: Read>(reader: &mut R) -> Result<Response, ProtocolError> {
    let bytes = read_frame(reader)?;
    parse_response_bytes(&bytes)
}

/// Parses and validates response JSON bytes.
pub fn parse_response_bytes(bytes: &[u8]) -> Result<Response, ProtocolError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| ProtocolError::Malformed(format!("invalid UTF-8: {e}")))?;
    let mut resp: Response =
        serde_json::from_str(text).map_err(|e| ProtocolError::Malformed(e.to_string()))?;
    if resp.protocol_major != PROTOCOL_MAJOR {
        return Err(ProtocolError::UnsupportedVersion(resp.protocol_major));
    }
    validate_response(&resp)?;
    resp.message = truncate_diagnostic(&resp.message);
    Ok(resp)
}

/// Validates that a response matches the expected protocol version and request ID.
pub fn validate_response_for_request(req: &Request, resp: &Response) -> Result<(), ProtocolError> {
    if resp.protocol_major != PROTOCOL_MAJOR {
        return Err(ProtocolError::UnsupportedVersion(resp.protocol_major));
    }
    validate_response(resp)?;
    if resp.request_id != req.request_id {
        return Err(ProtocolError::RequestIdMismatch {
            expected: req.request_id,
            actual: resp.request_id,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn frame_roundtrip_and_limits() {
        let req = Request::ping(7);
        let mut wire = Vec::new();
        send_request(&mut wire, &req).unwrap();
        let payload = read_frame(&mut Cursor::new(&wire)).unwrap();
        let decoded: Request = serde_json::from_slice(&payload).unwrap();
        assert_eq!(decoded, req);

        // Reject zero-length frame
        let zero = 0_u32.to_be_bytes();
        assert_eq!(
            read_frame(&mut Cursor::new(zero))
                .unwrap_err()
                .status_code(),
            StatusCode::ErrMalformedMessage
        );

        // Reject oversized frame before allocating
        let huge = ((MAX_FRAME_BYTES as u32) + 1).to_be_bytes();
        assert_eq!(
            read_frame(&mut Cursor::new(huge))
                .unwrap_err()
                .status_code(),
            StatusCode::ErrMalformedMessage
        );
    }

    #[test]
    fn rejects_bad_version_unknown_fields_and_mismatched_id() {
        let bad_ver = br#"{"protocol_major":99,"protocol_minor":0,"request_id":1,"status":0,"released":true,"message":"ok","elements_processed":0}"#;
        assert_eq!(
            parse_response_bytes(bad_ver).unwrap_err().status_code(),
            StatusCode::ErrProtocolVersion
        );

        let extra_field = br#"{"protocol_major":1,"protocol_minor":0,"request_id":1,"status":0,"released":true,"message":"ok","elements_processed":0,"ptr":1234}"#;
        assert_eq!(
            parse_response_bytes(extra_field).unwrap_err().status_code(),
            StatusCode::ErrMalformedMessage
        );

        let req = Request::ping(42);
        let resp = Response {
            protocol_major: PROTOCOL_MAJOR,
            protocol_minor: PROTOCOL_MINOR,
            request_id: 41,
            status: 0,
            released: true,
            message: "ok".to_owned(),
            elements_processed: 0,
        };
        assert_eq!(
            validate_response_for_request(&req, &resp)
                .unwrap_err()
                .status_code(),
            StatusCode::ErrRequestIdMismatch
        );
    }

    #[test]
    fn enforces_signed_64_bit_integer_contract() {
        use mtx_tensor::{AccessMode, ContiguousLayout};

        // 0 and i64::MAX are accepted
        for boundary in [0_u64, MAX_PROTOCOL_INT] {
            let req = Request::ping(boundary);
            let mut wire = Vec::new();
            send_request(&mut wire, &req).unwrap();
            let payload = read_frame(&mut Cursor::new(&wire)).unwrap();
            let decoded = parse_request_bytes(&payload).unwrap();
            assert_eq!(decoded.request_id, boundary);

            let resp_json = format!(
                r#"{{"protocol_major":1,"protocol_minor":0,"request_id":{boundary},"status":0,"released":true,"message":"ok","elements_processed":{boundary}}}"#
            );
            let resp = parse_response_bytes(resp_json.as_bytes()).unwrap();
            assert_eq!(resp.request_id, boundary);
            assert_eq!(resp.elements_processed, boundary);
        }

        // i64::MAX + 1 and u64::MAX are rejected on send and receive
        let over_i64 = MAX_PROTOCOL_INT + 1;
        for bad in [over_i64, u64::MAX] {
            let mut wire = Vec::new();
            let req_bad_id = Request::ping(bad);
            assert_eq!(
                send_request(&mut wire, &req_bad_id)
                    .unwrap_err()
                    .status_code(),
                StatusCode::ErrMalformedMessage
            );

            let mut req_bad_seed = Request::ping(1);
            req_bad_seed.seed = Some(bad);
            assert_eq!(
                send_request(&mut wire, &req_bad_seed)
                    .unwrap_err()
                    .status_code(),
                StatusCode::ErrMalformedMessage
            );

            let mut desc = TensorDescriptor::new_contiguous_f32(
                "r0",
                1,
                0,
                64,
                vec![4],
                ContiguousLayout::RowMajor,
                AccessMode::ReadWrite,
            )
            .unwrap();
            desc.generation = bad;
            let req_bad_desc = Request::test_pattern_write(1, desc, 0);
            assert_eq!(
                send_request(&mut wire, &req_bad_desc)
                    .unwrap_err()
                    .status_code(),
                StatusCode::ErrMalformedMessage
            );

            let raw_req = format!(
                r#"{{"protocol_major":1,"protocol_minor":0,"request_id":{bad},"op":"ping","tensors":[]}}"#
            );
            assert_eq!(
                parse_request_bytes(raw_req.as_bytes())
                    .unwrap_err()
                    .status_code(),
                StatusCode::ErrMalformedMessage
            );

            let raw_resp = format!(
                r#"{{"protocol_major":1,"protocol_minor":0,"request_id":{bad},"status":0,"released":true,"message":"ok","elements_processed":0}}"#
            );
            assert_eq!(
                parse_response_bytes(raw_resp.as_bytes())
                    .unwrap_err()
                    .status_code(),
                StatusCode::ErrMalformedMessage
            );
        }

        // Negative, float, scientific float, boolean, string, null are strictly rejected
        for bad_tok in ["-1", "1.0", "1.5", "1e2", "true", "false", r#""1""#, "null"] {
            let raw_req = format!(
                r#"{{"protocol_major":1,"protocol_minor":0,"request_id":{bad_tok},"op":"ping","tensors":[]}}"#
            );
            assert_eq!(
                parse_request_bytes(raw_req.as_bytes())
                    .unwrap_err()
                    .status_code(),
                StatusCode::ErrMalformedMessage,
                "expected rejection for request_id={bad_tok}"
            );

            let raw_resp = format!(
                r#"{{"protocol_major":1,"protocol_minor":0,"request_id":1,"status":0,"released":true,"message":"ok","elements_processed":{bad_tok}}}"#
            );
            assert_eq!(
                parse_response_bytes(raw_resp.as_bytes())
                    .unwrap_err()
                    .status_code(),
                StatusCode::ErrMalformedMessage,
                "expected rejection for elements_processed={bad_tok}"
            );
        }
    }
}
