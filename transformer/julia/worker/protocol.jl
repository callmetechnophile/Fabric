module MtxProtocol

using JSON3

const PROTOCOL_MAJOR = UInt16(1)
const PROTOCOL_MINOR = UInt16(0)
const MAX_FRAME_BYTES = 1_048_576
const MAX_DIAGNOSTIC_LEN = 1024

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

function require_u64(obj, key::Symbol, code::Int32=STATUS_ERR_MALFORMED_MESSAGE)::UInt64
    haskey(obj, key) || throw(ProtocolException(code, "missing field '$(key)'"))
    val = obj[key]
    is_strict_integer(val) || throw(ProtocolException(code, "field '$(key)' must be an integer"))
    val < 0 && throw(ProtocolException(code, "field '$(key)' must be non-negative"))
    val > typemax(UInt64) && throw(ProtocolException(code, "field '$(key)' out of UInt64 range"))
    return UInt64(val)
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
    return Dict{String, Any}(
        "protocol_major" => PROTOCOL_MAJOR,
        "protocol_minor" => PROTOCOL_MINOR,
        "request_id" => request_id,
        "status" => status,
        "released" => released,
        "message" => truncate_diagnostic(message),
        "elements_processed" => elements_processed,
    )
end

function send_response(io::IO, resp::Dict{String, Any})
    encoded = Vector{UInt8}(codeunits(JSON3.write(resp)))
    write_frame(io, encoded)
    return nothing
end

function parse_request(payload::Vector{UInt8})
    isvalid(String, payload) || throw(ProtocolException(
        STATUS_ERR_MALFORMED_MESSAGE,
        "request payload is not valid UTF-8",
    ))
    obj = try
        JSON3.read(String(payload))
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
    pmaj = require_u16(obj, :protocol_major)
    _pmin = require_u16(obj, :protocol_minor)
    req_id = require_u64(obj, :request_id)
    if pmaj != PROTOCOL_MAJOR
        throw(ProtocolException(
            STATUS_ERR_PROTOCOL_VERSION,
            "unsupported protocol_major $(pmaj) (expected $(PROTOCOL_MAJOR))",
        ))
    end
    op = require_string(obj, :op)
    return (obj=obj, request_id=req_id, op=op)
end

end # module MtxProtocol
