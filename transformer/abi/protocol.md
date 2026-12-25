# MTX V0.1 Control-Plane Protocol

Transport: `AF_UNIX`, `SOCK_STREAM` inside a user-private directory (`0o700`) with socket mode `0o600`.

## Framing

Each message is length-delimited:

1. `length`: 4-byte unsigned big-endian integer (`u32`).
2. `payload`: exactly `length` bytes of UTF-8 JSON.

Bounds: `1 <= length <= 1_048_576` (1 MiB). Length is validated **before** allocating the payload buffer or parsing JSON.

## Versioning

Current protocol version: `protocol_major = 1`, `protocol_minor = 0`.
Any receiver receiving an unknown `protocol_major` fails closed with `ERR_PROTOCOL_VERSION (1)`.

## Request Envelope

```json
{
  "protocol_major": 1,
  "protocol_minor": 0,
  "request_id": 1,
  "op": "handshake",
  "shm_dir": "/dev/shm/mtx-1234-abcdef0123456789",
  "tensors": [],
  "seed": null
}
```

Supported ME1 operations:
- `handshake`: Establishes session `shm_dir` (validated to be an existing directory under `/dev/shm` owned by the current user with mode `0o700`).
- `ping`: Liveness check.
- `test_pattern_write`: Validates `tensors[0]` (must be writable), maps shared memory, writes deterministic FP32 test pattern across explicit `dims`/`strides`, unmaps & closes fd, replies with `released: true`.
- `test_pattern_verify`: Validates `tensors[0]` (must be readable), maps shared memory, checks every logical element matches deterministic FP32 test pattern for `seed`, unmaps & closes fd, replies with `released: true`.
- `shutdown`: Cleanly terminates the worker loop after acknowledging.

Unknown fields are rejected. `request_id` in the response must match the request.

## Response Envelope

```json
{
  "protocol_major": 1,
  "protocol_minor": 0,
  "request_id": 1,
  "status": 0,
  "released": true,
  "message": "ok",
  "elements_processed": 16
}
```

- `released`: `true` guarantees the worker has released all shared-memory mappings and closed file descriptors for the request before sending the response.
- `message`: UTF-8 diagnostic string truncated to at most 1024 bytes.

## Integer Range Interoperability Note

`JSON3.jl` parses JSON integers exceeding `Int64::MAX` (`2^63 - 1`) as `Float64`. The Julia worker strictly rejects non-integer JSON values so silent precision loss cannot occur. Control-plane integer fields (`request_id`, `generation`, `offset_bytes`, `capacity_bytes`, `dims`, `strides`, `seed`) should remain in `0..=i64::MAX` (`0..=9_223_372_036_854_775_807`).

## Deterministic ME1 FP32 Test Pattern

For 0-based logical row-major ordinal `flat_idx` (`u64`) and `seed` (`u64`), using wrapping unsigned 64-bit arithmetic:

`val = f32((seed + flat_idx * 17) % 1021) * 0.03125`

Because `1021 < 2^10` and `0.03125 = 2^-5`, every value is represented **exactly** in IEEE-754 FP32 with zero rounding difference across Rust and Julia.
