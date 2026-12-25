# MTX V0.1 Status Codes

All cross-process responses and future in-process ABI calls return a fixed-width signed 32-bit integer status code (`i32` / `Int32`). `0` denotes success; non-zero denotes a specific failure category. No exception or unwind may cross a language or process boundary.

| Code | Constant | Meaning |
|---:|---|---|
| `0` | `OK` | Operation succeeded |
| `1` | `ERR_PROTOCOL_VERSION` | Unsupported control-protocol major version |
| `2` | `ERR_MALFORMED_MESSAGE` | Invalid UTF-8, invalid JSON, missing/unknown fields, or oversized frame |
| `3` | `ERR_UNKNOWN_OP` | Unknown operation name |
| `4` | `ERR_REQUEST_ID_MISMATCH` | Request/response ID mismatch |
| `10` | `ERR_INVALID_DESCRIPTOR` | Descriptor invariant violated (ABI version, rank, dims/strides length, dtype, access, alignment) |
| `11` | `ERR_OVERFLOW` | Arithmetic overflow in element-count, stride-offset, or byte-range computation |
| `12` | `ERR_OUT_OF_BOUNDS` | Required tensor byte span exceeds `capacity_bytes` or mapped region length |
| `13` | `ERR_INVALID_REGION_ID` | Invalid or unsafe shared-memory region identifier |
| `14` | `ERR_STALE_GENERATION` | Generation ID does not match the active region allocation |
| `15` | `ERR_ACCESS_VIOLATION` | Operation violates descriptor `access` mode |
| `16` | `ERR_SHM_IO` | Shared-memory create, stat, open, mmap, munmap, or unlink error |
| `17` | `ERR_STATE_VIOLATION` | Invalid region lifecycle state transition |
| `20` | `ERR_VALUE_MISMATCH` | Deterministic test pattern verification mismatch |
| `21` | `ERR_WORKER_IO` | Unix socket I/O, worker spawn, timeout, or crash failure |
| `99` | `ERR_INTERNAL` | Unexpected caught internal failure |
