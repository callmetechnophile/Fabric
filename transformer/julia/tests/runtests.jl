using Test
using JSON3

include(joinpath(@__DIR__, "..", "worker", "protocol.jl"))
include(joinpath(@__DIR__, "..", "worker", "tensor_view.jl"))

using .MtxProtocol
using .MtxTensorView

@testset "MTX Julia Worker Unit Tests" begin
    @testset "Protocol parsing & validation" begin
        good = Vector{UInt8}(codeunits(JSON3.write(Dict(
            "protocol_major" => 1,
            "protocol_minor" => 0,
            "request_id" => 12,
            "op" => "ping",
            "tensors" => [],
        ))))
        parsed = MtxProtocol.parse_request(good)
        @test parsed.request_id == UInt64(12)
        @test parsed.op == "ping"

        bad_ver = Vector{UInt8}(codeunits("""{"protocol_major":9,"protocol_minor":0,"request_id":1,"op":"ping"}"""))
        err = try
            MtxProtocol.parse_request(bad_ver)
            nothing
        catch e
            e
        end
        @test err isa MtxProtocol.ProtocolException
        @test err.code == MtxProtocol.STATUS_ERR_PROTOCOL_VERSION

        unknown_field = Vector{UInt8}(codeunits("""{"protocol_major":1,"protocol_minor":0,"request_id":1,"op":"ping","ptr":123}"""))
        err = try
            MtxProtocol.parse_request(unknown_field)
            nothing
        catch e
            e
        end
        @test err isa MtxProtocol.ProtocolException
        @test err.code == MtxProtocol.STATUS_ERR_MALFORMED_MESSAGE

        bool_as_int = Vector{UInt8}(codeunits("""{"protocol_major":1,"protocol_minor":0,"request_id":true,"op":"ping"}"""))
        err = try
            MtxProtocol.parse_request(bool_as_int)
            nothing
        catch e
            e
        end
        @test err isa MtxProtocol.ProtocolException
        @test err.code == MtxProtocol.STATUS_ERR_MALFORMED_MESSAGE

        # Oversized frame header rejected before reading payload
        io = IOBuffer(UInt8[0x01, 0x00, 0x00, 0x00])
        err = try
            MtxProtocol.read_frame(io)
            nothing
        catch e
            e
        end
        @test err isa MtxProtocol.ProtocolException
        @test err.code == MtxProtocol.STATUS_ERR_MALFORMED_MESSAGE
    end

    @testset "Signed 64-bit integer boundary contract" begin
        max_i64 = typemax(Int64)
        for boundary in (0, max_i64)
            raw = Vector{UInt8}(codeunits(
                """{"protocol_major":1,"protocol_minor":0,"request_id":$(boundary),"op":"ping","tensors":[]}""",
            ))
            parsed = MtxProtocol.parse_request(raw)
            @test parsed.request_id == UInt64(boundary)
        end

        # Direct integer validator rejects values > Int64::MAX even for UInt64/BigInt
        for bad_val in (UInt64(max_i64) + UInt64(1), typemax(UInt64), BigInt(max_i64) + 1)
            err = try
                MtxProtocol.validate_non_negative_protocol_int(bad_val, "test_field")
                nothing
            catch e
                e
            end
            @test err isa MtxProtocol.ProtocolException
            @test err.code == MtxProtocol.STATUS_ERR_MALFORMED_MESSAGE
        end

        # JSON tokens outside strict 0..=Int64::MAX rejected for request_id
        for tok in ("9223372036854775808", "18446744073709551615", "-1", "1.0", "1.5", "1e2", "true", "false", "\"1\"", "null")
            raw = Vector{UInt8}(codeunits(
                """{"protocol_major":1,"protocol_minor":0,"request_id":$(tok),"op":"ping","tensors":[]}""",
            ))
            err = try
                MtxProtocol.parse_request(raw)
                nothing
            catch e
                e
            end
            @test err isa MtxProtocol.ProtocolException
            @test err.code == MtxProtocol.STATUS_ERR_MALFORMED_MESSAGE
        end

        # Descriptor dims/strides reject > Int64::MAX, negative, float, bool, string, null
        for tok in ("9223372036854775808", "18446744073709551615", "-1", "1.0", "1.5", "1e2", "true", "false", "\"1\"", "null")
            raw_desc = """{"abi_major":1,"abi_minor":0,"region_id":"r","generation":1,"offset_bytes":0,"capacity_bytes":64,"rank":1,"dims":[$(tok)],"strides":[1],"dtype":"f32","access":"read_write","alignment":64}"""
            err = try
                MtxProtocol.assert_strict_json_integers(raw_desc)
                MtxTensorView.validate_descriptor(JSON3.read(raw_desc))
                nothing
            catch e
                e
            end
            @test err isa MtxProtocol.ProtocolException
            @test err.code == MtxProtocol.STATUS_ERR_INVALID_DESCRIPTOR
        end
    end

    @testset "Descriptor validation" begin
        mk(d::Dict) = JSON3.read(JSON3.write(d))
        base = Dict{String, Any}(
            "abi_major" => 1,
            "abi_minor" => 0,
            "region_id" => "reg_a-1",
            "generation" => 1,
            "offset_bytes" => 64,
            "capacity_bytes" => 256,
            "rank" => 2,
            "dims" => [2, 3],
            "strides" => [10, 2],
            "dtype" => "f32",
            "access" => "read_write",
            "alignment" => 64,
        )
        desc = MtxTensorView.validate_descriptor(mk(base))
        @test desc.numel == UInt64(6)
        @test desc.required_end_bytes == UInt64(124)

        bad_region = copy(base)
        bad_region["region_id"] = "../secret"
        err = try
            MtxTensorView.validate_descriptor(mk(bad_region))
            nothing
        catch e
            e
        end
        @test err isa MtxProtocol.ProtocolException
        @test err.code == MtxProtocol.STATUS_ERR_INVALID_REGION_ID

        bad_overflow = copy(base)
        bad_overflow["capacity_bytes"] = typemax(Int64)
        bad_overflow["dims"] = [4]
        bad_overflow["strides"] = [div(typemax(Int64), 2)]
        bad_overflow["rank"] = 1
        err = try
            MtxTensorView.validate_descriptor(mk(bad_overflow))
            nothing
        catch e
            e
        end
        @test err isa MtxProtocol.ProtocolException
        @test err.code == MtxProtocol.STATUS_ERR_OVERFLOW

        bad_oob = copy(base)
        bad_oob["capacity_bytes"] = 100
        err = try
            MtxTensorView.validate_descriptor(mk(bad_oob))
            nothing
        catch e
            e
        end
        @test err isa MtxProtocol.ProtocolException
        @test err.code == MtxProtocol.STATUS_ERR_OUT_OF_BOUNDS
    end

    @testset "Shared-memory map, exact pattern, and unmap" begin
        dir = mktempdir("/dev/shm"; prefix="mtx-jl-test-")
        chmod(dir, 0o700)
        reg_path = joinpath(dir, "buf0")
        try
            open(reg_path, "w+") do io
                write(io, zeros(UInt8, 256))
            end
            chmod(reg_path, 0o600)

            d = JSON3.read(JSON3.write(Dict(
                "abi_major" => 1,
                "abi_minor" => 0,
                "region_id" => "buf0",
                "generation" => 1,
                "offset_bytes" => 64,
                "capacity_bytes" => 256,
                "rank" => 2,
                "dims" => [2, 3],
                "strides" => [4, 1],
                "dtype" => "f32",
                "access" => "read_write",
                "alignment" => 64,
            )))
            desc = MtxTensorView.validate_descriptor(d)
            written = MtxTensorView.execute_test_pattern_write(dir, desc, UInt64(42))
            @test written == UInt64(6)

            verified = MtxTensorView.execute_test_pattern_verify(dir, desc, UInt64(42))
            @test verified == UInt64(6)

            # Confirm region is no longer mapped after returning
            maps_txt = read("/proc/self/maps", String)
            @test !occursin(reg_path, maps_txt)
        finally
            isfile(reg_path) && rm(reg_path)
            isdir(dir) && rm(dir)
        end
    end
end
