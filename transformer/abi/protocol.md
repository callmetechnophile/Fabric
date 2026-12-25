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

## Strict Signed 64-Bit Integer Contract

`JSON3.jl` (`v1.14.4`) decodes JSON integers greater than `Int64::MAX` (`2^63 - 1`) as `Float64` (losing precision) and coerces integral float/exponent tokens such as `1.0` and `1e2` to `Int64`. To guarantee exact, lossless cross-language integer representation, every integer field in the control-plane protocol must satisfy:

- **Constant:** `MAX_PROTOCOL_INT = 9_223_372_036_854_775_807` (`i64::MAX` / `typemax(Int64)`).
- **Allowed range & grammar:** `0..=MAX_PROTOCOL_INT`, matching exact JSON integer lexemes `^(0|[1-9][0-9]*)$` (optional `null` permitted only for `seed`).
- **Covered fields:**
  - Envelope: `protocol_major`, `protocol_minor`, `request_id`, `seed`, `elements_processed`.
  - Tensor descriptors: `abi_major`, `abi_minor`, `generation`, `offset_bytes`, `capacity_bytes`, `rank`, `dims[*]`, `strides[*]`, `alignment`.
- **Rejection rules:**
  - Negative integers (`< 0`), integers `> MAX_PROTOCOL_INT` (including `i64::MAX + 1` and `u64::MAX`), floating-point/exponent tokens (`1.0`, `1.5`, `1e2`), booleans (`true`, `false`), strings (`"1"`), and `null` (except `"seed": null`) are strictly rejected.
  - Rust `mtx-protocol::send_request`, `parse_request_bytes`, and `parse_response_bytes` fail closed with `ERR_MALFORMED_MESSAGE (2)`.
  - `mtx-host` wraps generated `request_id` values within `1..=MAX_PROTOCOL_INT`.
  - Julia `MtxProtocol.assert_strict_json_integers` validates raw JSON tokens before relying on `JSON3.read` numeric decoding, and `MtxProtocol.validate_non_negative_protocol_int` enforces the numeric ceiling on decoded values, returning `ERR_MALFORMED_MESSAGE (2)` for envelope fields and `ERR_INVALID_DESCRIPTOR (10)` for tensor descriptor fields.

## Deterministic ME1 FP32 Test Pattern

For 0-based logical row-major ordinal `flat_idx` (`u64`) and `seed` (`u64`), using wrapping unsigned 64-bit arithmetic:

`val = f32((seed + flat_idx * 17) % 1021) * 0.03125`

Because `1021 < 2^10` and `0.03125 = 2^-5`, every value is represented **exactly** in IEEE-754 FP32 with zero rounding difference across Rust and Julia.
