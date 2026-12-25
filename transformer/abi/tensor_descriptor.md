# MTX V0.1 Tensor Descriptor Contract

Cross-process tensor descriptor (`abi_major = 1`, `abi_minor = 0`). No process-local raw pointer is ever serialized or transmitted across IPC.

## Fields

| Field (JSON) | Type | Constraints |
|---|---|---|
| `abi_major` | `u16` | Must equal `1` |
| `abi_minor` | `u16` | Current `0` |
| `region_id` | `string` | Non-empty, max 64 bytes, ASCII `[A-Za-z0-9_-]` only (no `/`, `\`, `.`) |
| `generation` | `u64` | Strictly positive monotonic generation owned by Rust host |
| `offset_bytes` | `u64` | Start of tensor data inside the shared region; must be aligned to `alignment` |
| `capacity_bytes` | `u64` | Accessible region capacity in bytes (`offset_bytes <= capacity_bytes`) |
| `rank` | `u32` | `1..=8` (ME1 tests cover rank `1..=4`) |
| `dims` | `u64[rank]` | Length must equal `rank` |
| `strides` | `u64[rank]` | Length must equal `rank`; non-negative element strides |
| `dtype` | `string` | V0.1 accepts only `"f32"` (IEEE-754 binary32, 4 bytes) |
| `access` | `string` | `"read_only"`, `"write_only"`, or `"read_write"` |
| `alignment` | `u32` | Power of two and `>= 64` |

## Addressing & Bounds

For 0-based indices `(i_0, ..., i_{r-1})` with `0 <= i_k < dims[k]`:

- `element_offset = sum(i_k * strides[k])` (checked `u64` arithmetic)
- `byte_offset = offset_bytes + element_offset * 4` (checked `u64` arithmetic)
- `byte_end = byte_offset + 4` (checked `u64` arithmetic)

If any `dims[k] == 0`, the tensor has zero logical elements and only `offset_bytes <= capacity_bytes` and alignment are required. Otherwise the maximum reachable element offset `sum((dims[k] - 1) * strides[k])` is computed with checked arithmetic and must satisfy:

`offset_bytes + (max_element_offset + 1) * 4 <= capacity_bytes`

The mapped shared-memory object size must be `>= capacity_bytes`.

## Layout Semantics

- Contiguous row-major and column-major tensors are both representable via explicit `strides`.
- Non-contiguous positive strides are valid.
- Neither Julia nor Rust silently reinterprets or converts layouts.
