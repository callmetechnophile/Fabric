using Sockets

include(joinpath(@__DIR__, "protocol.jl"))
include(joinpath(@__DIR__, "tensor_view.jl"))

using .MtxProtocol
using .MtxTensorView

function handle_request(state::Dict{Symbol, Any}, obj, req_id::UInt64, op::String)
    if op == "handshake"
        shm_dir_raw = MtxProtocol.require_string(obj, :shm_dir, MtxProtocol.STATUS_ERR_SHM_IO)
        validated = MtxTensorView.validate_shm_dir(shm_dir_raw)
        state[:shm_dir] = validated
        return (
            MtxProtocol.make_response(req_id, MtxProtocol.STATUS_OK, true, "handshake ok"),
            false,
        )
    elseif op == "ping"
        return (
            MtxProtocol.make_response(req_id, MtxProtocol.STATUS_OK, true, "pong"),
            false,
        )
    elseif op == "shutdown"
        return (
            MtxProtocol.make_response(req_id, MtxProtocol.STATUS_OK, true, "shutdown ok"),
            true,
        )
    elseif op == "test_pattern_write" || op == "test_pattern_verify"
        shm_dir = get(state, :shm_dir, nothing)
        shm_dir === nothing && throw(MtxProtocol.ProtocolException(
            MtxProtocol.STATUS_ERR_STATE_VIOLATION,
            "handshake must complete before tensor operations",
        ))
        haskey(obj, :tensors) && obj[:tensors] isa AbstractVector && length(obj[:tensors]) == 1 ||
            throw(MtxProtocol.ProtocolException(
                MtxProtocol.STATUS_ERR_INVALID_DESCRIPTOR,
                "expected exactly 1 tensor descriptor",
            ))
        desc = MtxTensorView.validate_descriptor(obj[:tensors][1])
        seed = MtxProtocol.require_u64(obj, :seed, MtxProtocol.STATUS_ERR_MALFORMED_MESSAGE)
        count = if op == "test_pattern_write"
            MtxTensorView.execute_test_pattern_write(shm_dir, desc, seed)
        else
            MtxTensorView.execute_test_pattern_verify(shm_dir, desc, seed)
        end
        return (
            MtxProtocol.make_response(
                req_id,
                MtxProtocol.STATUS_OK,
                true,
                "$(op) ok";
                elements_processed=count,
            ),
            false,
        )
    else
        throw(MtxProtocol.ProtocolException(
            MtxProtocol.STATUS_ERR_UNKNOWN_OP,
            "unknown operation '$(op)'",
        ))
    end
end

function run_worker(socket_path::String)
    sock = connect(socket_path)
    state = Dict{Symbol, Any}(:shm_dir => nothing)
    try
        while true
            payload = try
                MtxProtocol.read_frame(sock)
            catch err
                if err isa EOFError
                    break
                elseif err isa MtxProtocol.ProtocolException
                    MtxProtocol.send_response(
                        sock,
                        MtxProtocol.make_response(UInt64(0), err.code, true, err.message),
                    )
                    break
                else
                    rethrow(err)
                end
            end

            req_id = UInt64(0)
            should_exit = false
            resp = try
                parsed = MtxProtocol.parse_request(payload)
                req_id = parsed.request_id
                r, should_exit = handle_request(state, parsed.obj, req_id, parsed.op)
                r
            catch err
                if err isa MtxProtocol.ProtocolException
                    MtxProtocol.make_response(req_id, err.code, true, err.message)
                else
                    MtxProtocol.make_response(
                        req_id,
                        MtxProtocol.STATUS_ERR_INTERNAL,
                        true,
                        "internal worker error: $(err)",
                    )
                end
            end

            MtxProtocol.send_response(sock, resp)
            should_exit && break
        end
    finally
        close(sock)
    end
    return nothing
end

function main()
    if length(ARGS) != 1
        println(stderr, "usage: main.jl <unix_socket_path>")
        exit(2)
    end
    run_worker(ARGS[1])
end

if abspath(PROGRAM_FILE) == @__FILE__
    main()
end
