module MtxProtocol

using JSON3

const PROTOCOL_MAJOR = UInt16(1)
const PROTOCOL_MINOR = UInt16(0)
const MAX_FRAME_BYTES = 1_048_576
const MAX_DIAGNOSTIC_LEN = 1024
# Signed 64-bit interoperable ceiling (Int64::MAX / 2^63 - 1).
# JSON3.jl promotes JSON integers > Int64::MAX to Float64, so protocol integers
# must be strict non-boolean integer values in 0..=MAX_PROTOCOL_INT.
const MAX_PROTOCOL_INT = UInt64(typemax(Int64))

const STATUS_OK = Int32(0)
const STATUS_ERR_PROTOCOL_VERSION = Int32(1)
const STATUS_ERR_MALFORMED_MESSAGE = Int32(2)
const STATUS_ERR_UNKNOWN_OP = Int32(3)
const STATUS_ERR_REQUEST_ID_MISMATCH = Int32(4)
const STATUS_ERR_INVALID_DESCRIPTOR = Int32(10)
const STATUS_ERR_OVERFLOW = Int32(11)
const STATUS_ERR_OUT_OF_BOUNDS = Int32(12)
const STATUS_ERR_INVALID_REGION_ID = Int32(13)
const STATUS_ERR_STALE_GENERATION = Int32(14)
const STATUS_ERR_ACCESS_VIOLATION = Int32(15)
const STATUS_ERR_SHM_IO = Int32(16)
const STATUS_ERR_STATE_VIOLATION = Int32(17)
const STATUS_ERR_VALUE_MISMATCH = Int32(20)
const STATUS_ERR_WORKER_IO = Int32(21)
const STATUS_ERR_INTERNAL = Int32(99)

struct ProtocolException <: Exception
    code::Int32
    message::String
end

const ALLOWED_REQUEST_KEYS = Set([
    :protocol_major,
    :protocol_minor,
    :request_id,
    :op,
    :shm_dir,
    :tensors,
    :seed,
])

function truncate_diagnostic(msg::AbstractString)::String
    s = String(msg)
    ncodeunits(s) <= MAX_DIAGNOSTIC_LEN && return s
    io = IOBuffer()
    written = 0
    for ch in s
        sz = ncodeunits(ch)
        written + sz > MAX_DIAGNOSTIC_LEN && break
        write(io, ch)
        written += sz
    end
    return String(take!(io))
end

function is_strict_integer(x)::Bool
    return (x isa Integer) && !(x isa Bool)
end

function validate_non_negative_protocol_int(
    val,
    label::AbstractString,
    code::Int32=STATUS_ERR_MALFORMED_MESSAGE,
)::UInt64
    is_strict_integer(val) || throw(ProtocolException(
        code,
        "$(label) must be a strict integer in 0..=$(MAX_PROTOCOL_INT)",
    ))
    val < 0 && throw(ProtocolException(
        code,
        "$(label) must be non-negative (allowed 0..=$(MAX_PROTOCOL_INT))",
    ))
    val > MAX_PROTOCOL_INT && throw(ProtocolException(
        code,
        "$(label) exceeds signed 64-bit interoperable limit $(MAX_PROTOCOL_INT)",
    ))
    return UInt64(val)
end

function require_u64(obj, key::Symbol, code::Int32=STATUS_ERR_MALFORMED_MESSAGE)::UInt64
    haskey(obj, key) || throw(ProtocolException(code, "missing field '$(key)'"))
    return validate_non_negative_protocol_int(obj[key], "field '$(key)'", code)
end

function require_u16(obj, key::Symbol, code::Int32=STATUS_ERR_MALFORMED_MESSAGE)::UInt16
    v = require_u64(obj, key, code)
    v > typemax(UInt16) && throw(ProtocolException(code, "field '$(key)' out of UInt16 range"))
    return UInt16(v)
end

function require_u32(obj, key::Symbol, code::Int32=STATUS_ERR_MALFORMED_MESSAGE)::UInt32
    v = require_u64(obj, key, code)
    v > typemax(UInt32) && throw(ProtocolException(code, "field '$(key)' out of UInt32 range"))
    return UInt32(v)
end

function require_string(obj, key::Symbol, code::Int32=STATUS_ERR_MALFORMED_MESSAGE)::String
    haskey(obj, key) || throw(ProtocolException(code, "missing field '$(key)'"))
    val = obj[key]
    val isa AbstractString || throw(ProtocolException(code, "field '$(key)' must be a string"))
    return String(val)
end

function read_frame(io::IO)::Vector{UInt8}
    len_bytes = read(io, 4)
    length(len_bytes) == 4 || throw(EOFError())
    len = (UInt32(len_bytes[1]) << 24) |
          (UInt32(len_bytes[2]) << 16) |
          (UInt32(len_bytes[3]) << 8)  |
           UInt32(len_bytes[4])
    if len == 0 || len > MAX_FRAME_BYTES
        throw(ProtocolException(
            STATUS_ERR_MALFORMED_MESSAGE,
            "invalid frame length $(len) (allowed 1..=$(MAX_FRAME_BYTES))",
        ))
    end
    payload = read(io, Int(len))
    length(payload) == Int(len) || throw(EOFError())
    return payload
end

function write_frame(io::IO, payload::AbstractVector{UInt8})
    len = length(payload)
    if len == 0 || len > MAX_FRAME_BYTES
        throw(ProtocolException(
            STATUS_ERR_MALFORMED_MESSAGE,
            "outbound frame length $(len) out of bounds",
        ))
    end
    len_u32 = UInt32(len)
    header = UInt8[
        UInt8((len_u32 >> 24) & 0xff),
        UInt8((len_u32 >> 16) & 0xff),
        UInt8((len_u32 >> 8) & 0xff),
        UInt8(len_u32 & 0xff),
    ]
    write(io, header)
    write(io, payload)
    flush(io)
    return nothing
end

function make_response(
    request_id::UInt64,
    status::Int32,
    released::Bool,
    message::AbstractString;
    elements_processed::UInt64=UInt64(0),
)::Dict{String, Any}
    safe_req_id = request_id <= MAX_PROTOCOL_INT ? request_id : UInt64(0)
    safe_elems = elements_processed <= MAX_PROTOCOL_INT ? elements_processed : UInt64(0)
    return Dict{String, Any}(
        "protocol_major" => PROTOCOL_MAJOR,
        "protocol_minor" => PROTOCOL_MINOR,
        "request_id" => safe_req_id,
        "status" => status,
        "released" => released,
        "message" => truncate_diagnostic(message),
        "elements_processed" => safe_elems,
    )
end

function send_response(io::IO, resp::Dict{String, Any})
    encoded = Vector{UInt8}(codeunits(JSON3.write(resp)))
    write_frame(io, encoded)
    return nothing
end

const ENVELOPE_INT_KEYS = Set([
    "protocol_major",
    "protocol_minor",
    "request_id",
    "seed",
])
const DESCRIPTOR_INT_KEYS = Set([
    "abi_major",
    "abi_minor",
    "generation",
    "offset_bytes",
    "capacity_bytes",
    "rank",
    "alignment",
])
const DESCRIPTOR_INT_ARRAY_KEYS = Set(["dims", "strides"])
const STRICT_UINT_RE = r"^(0|[1-9][0-9]*)$"
const MAX_PROTOCOL_INT_STR = "9223372036854775807"

function is_strict_uint_token(tok::AbstractString)::Bool
    occursin(STRICT_UINT_RE, tok) || return false
    n = ncodeunits(tok)
    n < 19 && return true
    n == 19 && return tok <= MAX_PROTOCOL_INT_STR
    return false
end

function strict_int_slot(stack::Vector{Tuple{Symbol, Bool, Union{String, Nothing}}})
    isempty(stack) && return nothing
    kind, awaiting_key, key = stack[end]
    if kind === :object && !awaiting_key && key !== nothing
        if key in ENVELOPE_INT_KEYS
            return (key, STATUS_ERR_MALFORMED_MESSAGE, key == "seed")
        elseif key in DESCRIPTOR_INT_KEYS
            return (key, STATUS_ERR_INVALID_DESCRIPTOR, false)
        end
    elseif kind === :array && key !== nothing && (key in DESCRIPTOR_INT_ARRAY_KEYS)
        return ("$(key)[]", STATUS_ERR_INVALID_DESCRIPTOR, false)
    end
    return nothing
end

function read_json_string_token(bytes::Vector{UInt8}, i::Int)::Tuple{String, Int}
    n = length(bytes)
    start = i + 1
    j = start
    while j <= n
        b = bytes[j]
        if b == UInt8('\\')
            j += 2
            continue
        elseif b == UInt8('"')
            return (String(bytes[start:(j - 1)]), j + 1)
        end
        j += 1
    end
    throw(ProtocolException(STATUS_ERR_MALFORMED_MESSAGE, "unterminated JSON string"))
end

"""
Validates raw JSON tokens for all MTX integer fields *before* relying on `JSON3.read`
numeric decoding, because `JSON3.jl` converts `1.0` and `1e2` to `Int64` and values
`> Int64::MAX` to `Float64`.
"""
function assert_strict_json_integers(text::AbstractString)
    bytes = Vector{UInt8}(codeunits(text))
    n = length(bytes)
    i = 1
    # (kind, awaiting_key, key)
    stack = Tuple{Symbol, Bool, Union{String, Nothing}}[]
    while i <= n
        b = bytes[i]
        if b == UInt8(' ') || b == UInt8('\t') || b == UInt8('\r') || b == UInt8('\n')
            i += 1
        elseif b == UInt8('{')
            slot = strict_int_slot(stack)
            slot !== nothing && throw(ProtocolException(slot[2], "field '$(slot[1])' must be a strict JSON integer"))
            push!(stack, (:object, true, nothing))
            i += 1
        elseif b == UInt8('}')
            isempty(stack) || pop!(stack)
            i += 1
        elseif b == UInt8('[')
            slot = strict_int_slot(stack)
            slot !== nothing && throw(ProtocolException(slot[2], "field '$(slot[1])' must be a strict JSON integer"))
            arr_key = if !isempty(stack) && stack[end][1] === :object && !stack[end][2]
                stack[end][3]
            else
                nothing
            end
            push!(stack, (:array, false, arr_key))
            i += 1
        elseif b == UInt8(']')
            isempty(stack) || pop!(stack)
            i += 1
        elseif b == UInt8(':')
            if !isempty(stack) && stack[end][1] === :object
                stack[end] = (:object, false, stack[end][3])
            end
            i += 1
        elseif b == UInt8(',')
            if !isempty(stack) && stack[end][1] === :object
                stack[end] = (:object, true, nothing)
            end
            i += 1
        elseif b == UInt8('"')
            str, next_i = read_json_string_token(bytes, i)
            if !isempty(stack) && stack[end][1] === :object && stack[end][2]
                stack[end] = (:object, true, str)
            else
                slot = strict_int_slot(stack)
                slot !== nothing && throw(ProtocolException(
                    slot[2],
                    "field '$(slot[1])' must be a strict JSON integer, got string",
                ))
            end
            i = next_i
        else
            tok_start = i
            while i <= n
                c = bytes[i]
                if c == UInt8(' ') || c == UInt8('\t') || c == UInt8('\r') || c == UInt8('\n') ||
                   c == UInt8(',') || c == UInt8('}') || c == UInt8(']')
                    break
                end
                i += 1
            end
            tok = String(bytes[tok_start:(i - 1)])
            slot = strict_int_slot(stack)
            if slot !== nothing
                label, code, allow_null = slot
                if !(allow_null && tok == "null") && !is_strict_uint_token(tok)
                    throw(ProtocolException(
                        code,
                        "field '$(label)' must be a strict integer in 0..=$(MAX_PROTOCOL_INT_STR), got '$(tok)'",
                    ))
                end
            end
        end
    end
    return nothing
end

function parse_request(payload::Vector{UInt8})
    isvalid(String, payload) || throw(ProtocolException(
        STATUS_ERR_MALFORMED_MESSAGE,
        "request payload is not valid UTF-8",
    ))
    text = String(payload)
    obj = try
        JSON3.read(text)
    catch err
        throw(ProtocolException(STATUS_ERR_MALFORMED_MESSAGE, "invalid JSON: $(err)"))
    end
    obj isa JSON3.Object || throw(ProtocolException(
        STATUS_ERR_MALFORMED_MESSAGE,
        "request payload must be a JSON object",
    ))
    for k in keys(obj)
        if !(k in ALLOWED_REQUEST_KEYS)
            throw(ProtocolException(STATUS_ERR_MALFORMED_MESSAGE, "unknown field '$(k)'"))
        end
    end
    assert_strict_json_integers(text)
    pmaj = require_u16(obj, :protocol_major)
    _pmin = require_u16(obj, :protocol_minor)
    req_id = require_u64(obj, :request_id)
    if pmaj != PROTOCOL_MAJOR
        throw(ProtocolException(
            STATUS_ERR_PROTOCOL_VERSION,
            "unsupported protocol_major $(pmaj) (expected $(PROTOCOL_MAJOR))",
        ))
    end
    if haskey(obj, :seed) && obj[:seed] !== nothing
        validate_non_negative_protocol_int(obj[:seed], "field 'seed'", STATUS_ERR_MALFORMED_MESSAGE)
    end
    op = require_string(obj, :op)
    return (obj=obj, request_id=req_id, op=op)
end

end # module MtxProtocol
