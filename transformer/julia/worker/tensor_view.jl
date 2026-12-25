module MtxTensorView

using Mmap
using ..MtxProtocol
using ..MtxProtocol: ProtocolException

const ABI_MAJOR = UInt16(1)
const ABI_MINOR = UInt16(0)
const MAX_RANK = 8
const MIN_ALIGNMENT = UInt32(64)
const MAX_REGION_ID_LEN = 64
const F32_BYTES = UInt64(4)

const ALLOWED_DESCRIPTOR_KEYS = Set([
    :abi_major,
    :abi_minor,
    :region_id,
    :generation,
    :offset_bytes,
    :capacity_bytes,
    :rank,
    :dims,
    :strides,
    :dtype,
    :access,
    :alignment,
])

struct ValidatedDescriptor
    abi_major::UInt16
    abi_minor::UInt16
    region_id::String
    generation::UInt64
    offset_bytes::UInt64
    capacity_bytes::UInt64
    rank::UInt32
    dims::Vector{UInt64}
    strides::Vector{UInt64}
    dtype::String
    access::String
    alignment::UInt32
    numel::UInt64
    required_end_bytes::UInt64
end

function is_power_of_two(x::UInt32)::Bool
    return x != 0 && (x & (x - UInt32(1))) == 0
end

function checked_mul_u64(a::UInt64, b::UInt64, ctx::String)::UInt64
    if a == 0 || b == 0
        return UInt64(0)
    end
    a > div(typemax(UInt64), b) && throw(ProtocolException(
        MtxProtocol.STATUS_ERR_OVERFLOW,
        "overflow multiplying in $(ctx)",
    ))
    return a * b
end

function checked_add_u64(a::UInt64, b::UInt64, ctx::String)::UInt64
    a > (typemax(UInt64) - b) && throw(ProtocolException(
        MtxProtocol.STATUS_ERR_OVERFLOW,
        "overflow adding in $(ctx)",
    ))
    return a + b
end

function validate_region_id(region_id::AbstractString)
    isempty(region_id) && throw(ProtocolException(
        MtxProtocol.STATUS_ERR_INVALID_REGION_ID,
        "region_id must not be empty",
    ))
    ncodeunits(region_id) > MAX_REGION_ID_LEN && throw(ProtocolException(
        MtxProtocol.STATUS_ERR_INVALID_REGION_ID,
        "region_id exceeds max length $(MAX_REGION_ID_LEN)",
    ))
    for b in codeunits(region_id)
        ok = (0x41 <= b <= 0x5a) || (0x61 <= b <= 0x7a) ||
             (0x30 <= b <= 0x39) || b == 0x5f || b == 0x2d
        ok || throw(ProtocolException(
            MtxProtocol.STATUS_ERR_INVALID_REGION_ID,
            "region_id contains disallowed character",
        ))
    end
    return nothing
end

function parse_u64_vector(obj, key::Symbol)::Vector{UInt64}
    haskey(obj, key) || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_INVALID_DESCRIPTOR,
        "missing descriptor field '$(key)'",
    ))
    raw = obj[key]
    raw isa AbstractVector || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_INVALID_DESCRIPTOR,
        "descriptor field '$(key)' must be an array",
    ))
    out = Vector{UInt64}(undef, length(raw))
    for (i, item) in enumerate(raw)
        MtxProtocol.is_strict_integer(item) || throw(ProtocolException(
            MtxProtocol.STATUS_ERR_INVALID_DESCRIPTOR,
            "descriptor field '$(key)' element must be an integer",
        ))
        item < 0 && throw(ProtocolException(
            MtxProtocol.STATUS_ERR_INVALID_DESCRIPTOR,
            "descriptor field '$(key)' element must be non-negative",
        ))
        item > typemax(UInt64) && throw(ProtocolException(
            MtxProtocol.STATUS_ERR_INVALID_DESCRIPTOR,
            "descriptor field '$(key)' element out of UInt64 range",
        ))
        out[i] = UInt64(item)
    end
    return out
end

function validate_descriptor(obj)::ValidatedDescriptor
    for k in keys(obj)
        if !(k in ALLOWED_DESCRIPTOR_KEYS)
            throw(ProtocolException(
                MtxProtocol.STATUS_ERR_INVALID_DESCRIPTOR,
                "unknown descriptor field '$(k)'",
            ))
        end
    end

    c = MtxProtocol.STATUS_ERR_INVALID_DESCRIPTOR
    abi_major = MtxProtocol.require_u16(obj, :abi_major, c)
    abi_minor = MtxProtocol.require_u16(obj, :abi_minor, c)
    abi_major == ABI_MAJOR || throw(ProtocolException(
        c,
        "unsupported abi_major $(abi_major) (expected $(ABI_MAJOR))",
    ))

    region_id = MtxProtocol.require_string(obj, :region_id, c)
    validate_region_id(region_id)

    generation = MtxProtocol.require_u64(obj, :generation, c)
    generation >= 1 || throw(ProtocolException(c, "generation must be >= 1"))

    offset_bytes = MtxProtocol.require_u64(obj, :offset_bytes, c)
    capacity_bytes = MtxProtocol.require_u64(obj, :capacity_bytes, c)
    alignment = MtxProtocol.require_u32(obj, :alignment, c)

    (alignment >= MIN_ALIGNMENT && is_power_of_two(alignment)) || throw(ProtocolException(
        c,
        "alignment $(alignment) must be a power of two and >= $(MIN_ALIGNMENT)",
    ))
    offset_bytes % UInt64(alignment) == 0 || throw(ProtocolException(
        c,
        "offset_bytes $(offset_bytes) is not aligned to $(alignment)",
    ))
    offset_bytes <= capacity_bytes || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_OUT_OF_BOUNDS,
        "offset_bytes $(offset_bytes) exceeds capacity_bytes $(capacity_bytes)",
    ))

    rank = MtxProtocol.require_u32(obj, :rank, c)
    (1 <= rank <= MAX_RANK) || throw(ProtocolException(
        c,
        "rank $(rank) must be in 1..=$(MAX_RANK)",
    ))
    dims = parse_u64_vector(obj, :dims)
    strides = parse_u64_vector(obj, :strides)
    (length(dims) == Int(rank) && length(strides) == Int(rank)) || throw(ProtocolException(
        c,
        "dims/strides lengths must match rank $(rank)",
    ))

    dtype = MtxProtocol.require_string(obj, :dtype, c)
    dtype == "f32" || throw(ProtocolException(c, "unsupported dtype '$(dtype)'"))

    access = MtxProtocol.require_string(obj, :access, c)
    access in ("read_only", "write_only", "read_write") || throw(ProtocolException(
        c,
        "invalid access mode '$(access)'",
    ))

    numel = UInt64(1)
    for d in dims
        numel = checked_mul_u64(numel, d, "element count")
    end

    required_end = offset_bytes
    if numel > 0
        max_elem_offset = UInt64(0)
        for k in 1:Int(rank)
            term = checked_mul_u64(dims[k] - UInt64(1), strides[k], "stride span")
            max_elem_offset = checked_add_u64(max_elem_offset, term, "max element offset")
        end
        elem_span = checked_add_u64(max_elem_offset, UInt64(1), "element span")
        byte_span = checked_mul_u64(elem_span, F32_BYTES, "byte span")
        required_end = checked_add_u64(offset_bytes, byte_span, "required_end_bytes")
        required_end <= capacity_bytes || throw(ProtocolException(
            MtxProtocol.STATUS_ERR_OUT_OF_BOUNDS,
            "required_end_bytes $(required_end) exceeds capacity_bytes $(capacity_bytes)",
        ))
    end

    return ValidatedDescriptor(
        abi_major,
        abi_minor,
        region_id,
        generation,
        offset_bytes,
        capacity_bytes,
        rank,
        dims,
        strides,
        dtype,
        access,
        alignment,
        numel,
        required_end,
    )
end

function current_euid()::UInt32
    return ccall(:geteuid, UInt32, ())
end

function validate_shm_dir(shm_dir::AbstractString)::String
    startswith(shm_dir, "/dev/shm/") || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_SHM_IO,
        "shm_dir must reside under /dev/shm/",
    ))
    st = try
        lstat(shm_dir)
    catch err
        throw(ProtocolException(MtxProtocol.STATUS_ERR_SHM_IO, "lstat(shm_dir) failed: $(err)"))
    end
    isdir(st) && !islink(st) || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_SHM_IO,
        "shm_dir must be a real directory",
    ))
    (st.mode & 0o777) == 0o700 || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_SHM_IO,
        "shm_dir must have mode 0700",
    ))
    st.uid == current_euid() || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_SHM_IO,
        "shm_dir must be owned by current user",
    ))
    return String(shm_dir)
end

"""
Exact IEEE-754 FP32 deterministic test pattern matching Rust `test_pattern_value`.
"""
function test_pattern_value(seed::UInt64, flat_idx::UInt64)::Float32
    mixed = (seed + flat_idx * UInt64(17)) % UInt64(1021)
    return Float32(mixed) * Float32(0.03125)
end

function for_each_byte_offset(desc::ValidatedDescriptor, f::Function)::UInt64
    desc.numel == 0 && return UInt64(0)
    r = Int(desc.rank)
    idx = zeros(UInt64, r)
    flat = UInt64(0)
    while true
        elem_off = UInt64(0)
        for k in 1:r
            elem_off = checked_add_u64(
                elem_off,
                checked_mul_u64(idx[k], desc.strides[k], "index*stride"),
                "element offset",
            )
        end
        byte_off = checked_add_u64(
            desc.offset_bytes,
            checked_mul_u64(elem_off, F32_BYTES, "relative bytes"),
            "byte offset",
        )
        f(flat, byte_off)
        flat += UInt64(1)

        k = r
        done = true
        while k >= 1
            idx[k] += UInt64(1)
            if idx[k] < desc.dims[k]
                done = false
                break
            end
            idx[k] = UInt64(0)
            k -= 1
        end
        done && break
    end
    return flat
end

function with_mapped_region(f::Function, shm_dir::String, desc::ValidatedDescriptor, writable::Bool)
    path = joinpath(shm_dir, desc.region_id)
    st = try
        lstat(path)
    catch err
        throw(ProtocolException(MtxProtocol.STATUS_ERR_SHM_IO, "lstat(region) failed: $(err)"))
    end
    isfile(st) && !islink(st) || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_SHM_IO,
        "region backing path must be a regular non-symlink file",
    ))
    (st.mode & 0o777) == 0o600 || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_SHM_IO,
        "region file must have mode 0600",
    ))
    st.uid == current_euid() || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_SHM_IO,
        "region file must be owned by current user",
    ))
    UInt64(st.size) >= desc.capacity_bytes || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_OUT_OF_BOUNDS,
        "region file size $(st.size) < capacity_bytes $(desc.capacity_bytes)",
    ))
    desc.capacity_bytes <= UInt64(typemax(Int)) || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_OVERFLOW,
        "capacity_bytes exceeds Int",
    ))

    io = open(path; read=true, write=writable)
    buf = nothing
    try
        buf = Mmap.mmap(io, Vector{UInt8}, Int(desc.capacity_bytes), 0; grow=false, shared=true)
        return f(buf)
    finally
        if buf !== nothing
            finalize(buf)
            buf = nothing
        end
        close(io)
    end
end

function execute_test_pattern_write(shm_dir::String, desc::ValidatedDescriptor, seed::UInt64)::UInt64
    desc.access in ("write_only", "read_write") || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_ACCESS_VIOLATION,
        "tensor descriptor is read-only",
    ))
    for k in 1:Int(desc.rank)
        if desc.dims[k] > 1 && desc.strides[k] == 0
            throw(ProtocolException(
                MtxProtocol.STATUS_ERR_INVALID_DESCRIPTOR,
                "zero stride with dimension > 1 aliases elements on write",
            ))
        end
    end
    return with_mapped_region(shm_dir, desc, true) do buf
        usable = div(length(buf), 4) * 4
        f32_view = reinterpret(Float32, @view buf[1:usable])
        for_each_byte_offset(desc, function (flat, byte_off)
            slot = Int(div(byte_off, UInt64(4))) + 1
            f32_view[slot] = test_pattern_value(seed, flat)
            return nothing
        end)
    end
end

function execute_test_pattern_verify(shm_dir::String, desc::ValidatedDescriptor, seed::UInt64)::UInt64
    desc.access in ("read_only", "read_write") || throw(ProtocolException(
        MtxProtocol.STATUS_ERR_ACCESS_VIOLATION,
        "tensor descriptor is write-only",
    ))
    return with_mapped_region(shm_dir, desc, false) do buf
        usable = div(length(buf), 4) * 4
        f32_view = reinterpret(Float32, @view buf[1:usable])
        for_each_byte_offset(desc, function (flat, byte_off)
            slot = Int(div(byte_off, UInt64(4))) + 1
            expected = test_pattern_value(seed, flat)
            actual = f32_view[slot]
            if reinterpret(UInt32, actual) != reinterpret(UInt32, expected)
                throw(ProtocolException(
                    MtxProtocol.STATUS_ERR_VALUE_MISMATCH,
                    "mismatch at flat=$(flat) byte_off=$(byte_off): expected=$(expected) actual=$(actual)",
                ))
            end
            return nothing
        end)
    end
end

end # module MtxTensorView
