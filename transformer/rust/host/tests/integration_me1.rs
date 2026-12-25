use std::path::PathBuf;

use mtx_host::{WorkerConfig, WorkerHandle};
use mtx_protocol::{Request, MAX_FRAME_BYTES, PROTOCOL_MAJOR, PROTOCOL_MINOR};
use mtx_shm::{RegionState, ShmSession};
use mtx_tensor::{
    test_pattern_value, AccessMode, ContiguousLayout, DType, StatusCode, TensorDescriptor,
    ABI_MAJOR, ABI_MINOR, MIN_ALIGNMENT,
};

fn transformer_root() -> PathBuf {
    // CARGO_MANIFEST_DIR is transformer/rust/host
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn spawn_pair() -> (ShmSession, WorkerHandle) {
    let shm = ShmSession::new().expect("create shm session");
    let cfg = WorkerConfig::for_transformer_root(&transformer_root());
    let worker = WorkerHandle::spawn(&cfg, &shm).expect("spawn julia worker");
    (shm, worker)
}

#[test]
fn me1_rust_julia_roundtrip_layouts_and_guards() {
    let (mut shm, mut worker) = spawn_pair();
    let shm_dir = shm.dir().to_path_buf();

    // 1. Ping liveness
    let pong = worker.ping().expect("ping failed");
    assert!(pong.is_ok());
    assert!(pong.released);
    assert_eq!(pong.message, "pong");

    // 2. Rank 1–4 contiguous row-major and column-major round-trips with non-zero aligned offset
    let cases: &[(&str, Vec<u64>, ContiguousLayout, u64, u64)] = &[
        ("r1_rm", vec![7], ContiguousLayout::RowMajor, 64, 11),
        ("r2_rm", vec![3, 5], ContiguousLayout::RowMajor, 64, 23),
        ("r2_cm", vec![3, 5], ContiguousLayout::ColMajor, 128, 37),
        ("r3_rm", vec![2, 3, 4], ContiguousLayout::RowMajor, 64, 53),
        (
            "r4_cm",
            vec![2, 2, 3, 2],
            ContiguousLayout::ColMajor,
            64,
            71,
        ),
    ];

    for (name, dims, layout, offset, seed) in cases {
        let numel: u64 = dims.iter().product();
        let bytes = offset + numel * 4 + 64; // trailing guard band
        let handle = shm.allocate(name, bytes).expect("allocate region");
        let sentinel: f32 = -999.0;
        shm.fill_f32(name, handle.generation, sentinel)
            .expect("fill sentinel");

        let write_desc = TensorDescriptor::new_contiguous_f32(
            *name,
            handle.generation,
            *offset,
            handle.capacity_bytes,
            dims.clone(),
            *layout,
            AccessMode::ReadWrite,
        )
        .expect("build descriptor");

        let resp = worker
            .test_pattern_write(&mut shm, &write_desc, *seed)
            .expect("worker write");
        assert!(resp.is_ok());
        assert!(resp.released);
        assert_eq!(resp.elements_processed, numel);
        assert_eq!(shm.state(name).unwrap(), RegionState::Acknowledged);

        // Verify every logical element and confirm leading/trailing guard bands untouched
        let mut written_offsets = std::collections::HashSet::new();
        write_desc
            .for_each_byte_offset(|flat, byte_off| {
                written_offsets.insert(byte_off);
                let actual = shm.read_f32(name, handle.generation, byte_off).unwrap();
                let expected = test_pattern_value(*seed, flat);
                assert_eq!(
                    actual.to_bits(),
                    expected.to_bits(),
                    "mismatch in {name} at flat={flat} off={byte_off}"
                );
                Ok(())
            })
            .unwrap();

        for off in (0..handle.capacity_bytes).step_by(4) {
            if !written_offsets.contains(&off) {
                let guard = shm.read_f32(name, handle.generation, off).unwrap();
                assert_eq!(
                    guard.to_bits(),
                    sentinel.to_bits(),
                    "guard band corrupted in {name} at byte_off={off}"
                );
            }
        }

        // Verify read-only descriptor succeeds on verify and fails on write
        let ro_desc = TensorDescriptor {
            access: AccessMode::ReadOnly,
            ..write_desc.clone()
        };
        let vresp = worker
            .test_pattern_verify(&mut shm, &ro_desc, *seed)
            .expect("worker verify");
        assert!(vresp.is_ok());
        assert_eq!(vresp.elements_processed, numel);

        let w_err = worker
            .test_pattern_write(&mut shm, &ro_desc, *seed)
            .expect_err("read-only write must fail");
        assert_eq!(w_err.status_code(), StatusCode::ErrAccessViolation);

        // Tamper with one element and confirm worker reports ERR_VALUE_MISMATCH
        let first_off = *offset;
        let orig = shm.read_f32(name, handle.generation, first_off).unwrap();
        shm.write_f32(name, handle.generation, first_off, orig + 1.0)
            .unwrap();
        let mismatch = worker
            .test_pattern_verify(&mut shm, &ro_desc, *seed)
            .expect_err("tampered tensor must fail verify");
        assert_eq!(mismatch.status_code(), StatusCode::ErrValueMismatch);

        shm.remove_region(name, handle.generation).unwrap();
    }

    // 3. Non-contiguous positive strides preserve gaps untouched
    let strided_handle = shm.allocate("strided_r2", 512).unwrap();
    let sentinel: f32 = -777.0;
    shm.fill_f32("strided_r2", strided_handle.generation, sentinel)
        .unwrap();
    let strided_desc = TensorDescriptor {
        abi_major: ABI_MAJOR,
        abi_minor: ABI_MINOR,
        region_id: "strided_r2".to_owned(),
        generation: strided_handle.generation,
        offset_bytes: 64,
        capacity_bytes: strided_handle.capacity_bytes,
        rank: 2,
        dims: vec![3, 4],
        strides: vec![16, 3], // max elem = 2*16 + 3*3 = 41 -> end = 64 + 42*4 = 232
        dtype: DType::F32,
        access: AccessMode::ReadWrite,
        alignment: MIN_ALIGNMENT,
    };
    let sresp = worker
        .test_pattern_write(&mut shm, &strided_desc, 101)
        .expect("strided write");
    assert_eq!(sresp.elements_processed, 12);

    let mut touched = std::collections::HashSet::new();
    strided_desc
        .for_each_byte_offset(|flat, off| {
            touched.insert(off);
            let actual = shm
                .read_f32("strided_r2", strided_handle.generation, off)
                .unwrap();
            assert_eq!(actual.to_bits(), test_pattern_value(101, flat).to_bits());
            Ok(())
        })
        .unwrap();
    for off in (0..strided_handle.capacity_bytes).step_by(4) {
        if !touched.contains(&off) {
            let gap = shm
                .read_f32("strided_r2", strided_handle.generation, off)
                .unwrap();
            assert_eq!(gap.to_bits(), sentinel.to_bits(), "gap touched at {off}");
        }
    }
    let sverify = worker
        .test_pattern_verify(&mut shm, &strided_desc, 101)
        .expect("strided verify");
    assert_eq!(sverify.elements_processed, 12);

    // 4. Negative host-side stale generation & invalid descriptor rejection
    let stale_desc = TensorDescriptor {
        generation: strided_handle.generation + 999,
        ..strided_desc.clone()
    };
    let stale_err = worker
        .test_pattern_verify(&mut shm, &stale_desc, 101)
        .expect_err("stale generation must fail");
    assert_eq!(stale_err.status_code(), StatusCode::ErrStaleGeneration);

    // 5. Worker-side negative checks: unknown op, bad protocol version, bad JSON, bad descriptor
    let unknown_op_json =
        br#"{"protocol_major":1,"protocol_minor":0,"request_id":900,"op":"bogus","tensors":[]}"#;
    let resp = worker.send_raw_frame_and_recv(unknown_op_json).unwrap();
    assert_eq!(resp.status_code(), Some(StatusCode::ErrUnknownOp));
    assert!(resp.released);

    let bad_ver_json =
        br#"{"protocol_major":2,"protocol_minor":0,"request_id":901,"op":"ping","tensors":[]}"#;
    let resp = worker.send_raw_frame_and_recv(bad_ver_json).unwrap();
    assert_eq!(resp.status_code(), Some(StatusCode::ErrProtocolVersion));
    assert!(resp.released);

    let bad_json = b"{not valid json";
    let resp = worker.send_raw_frame_and_recv(bad_json).unwrap();
    assert_eq!(resp.status_code(), Some(StatusCode::ErrMalformedMessage));
    assert!(resp.released);

    let ro_bypass_req = Request {
        protocol_major: PROTOCOL_MAJOR,
        protocol_minor: PROTOCOL_MINOR,
        request_id: 902,
        op: mtx_protocol::Operation::TestPatternWrite,
        shm_dir: None,
        tensors: vec![TensorDescriptor {
            access: AccessMode::ReadOnly,
            ..strided_desc.clone()
        }],
        seed: Some(1),
    };
    let resp = worker.send_raw_request(&ro_bypass_req).unwrap();
    assert_eq!(resp.status_code(), Some(StatusCode::ErrAccessViolation));
    assert!(resp.released);

    let oob_bypass_req = Request {
        protocol_major: PROTOCOL_MAJOR,
        protocol_minor: PROTOCOL_MINOR,
        request_id: 903,
        op: mtx_protocol::Operation::TestPatternVerify,
        shm_dir: None,
        tensors: vec![TensorDescriptor {
            capacity_bytes: 128, // smaller than required 232
            ..strided_desc.clone()
        }],
        seed: Some(1),
    };
    let resp = worker.send_raw_request(&oob_bypass_req).unwrap();
    assert_eq!(resp.status_code(), Some(StatusCode::ErrOutOfBounds));
    assert!(resp.released);

    let bad_align_req = Request {
        protocol_major: PROTOCOL_MAJOR,
        protocol_minor: PROTOCOL_MINOR,
        request_id: 904,
        op: mtx_protocol::Operation::TestPatternVerify,
        shm_dir: None,
        tensors: vec![TensorDescriptor {
            offset_bytes: 32,
            ..strided_desc.clone()
        }],
        seed: Some(1),
    };
    let resp = worker.send_raw_request(&bad_align_req).unwrap();
    assert_eq!(resp.status_code(), Some(StatusCode::ErrInvalidDescriptor));
    assert!(resp.released);

    // 5b. Signed 64-bit integer boundary checks end-to-end across Rust <-> Julia
    let max_i64_ping = Request::ping(mtx_protocol::MAX_PROTOCOL_INT);
    let resp = worker.send_raw_request(&max_i64_ping).unwrap();
    assert!(resp.is_ok());
    assert_eq!(resp.request_id, mtx_protocol::MAX_PROTOCOL_INT);

    let max_seed_handle = shm.allocate("max_seed_buf", 128).unwrap();
    let max_seed_desc = TensorDescriptor::new_contiguous_f32(
        "max_seed_buf",
        max_seed_handle.generation,
        0,
        max_seed_handle.capacity_bytes,
        vec![4],
        ContiguousLayout::RowMajor,
        AccessMode::ReadWrite,
    )
    .unwrap();
    let w_max_seed = worker
        .test_pattern_write(&mut shm, &max_seed_desc, mtx_protocol::MAX_PROTOCOL_INT)
        .expect("write with seed=i64::MAX must succeed");
    assert_eq!(w_max_seed.elements_processed, 4);
    let v_max_seed = worker
        .test_pattern_verify(&mut shm, &max_seed_desc, mtx_protocol::MAX_PROTOCOL_INT)
        .expect("verify with seed=i64::MAX must succeed");
    assert_eq!(v_max_seed.elements_processed, 4);
    shm.remove_region("max_seed_buf", max_seed_handle.generation)
        .unwrap();

    for (raw_json, expected_status) in [
        (
            br#"{"protocol_major":1,"protocol_minor":0,"request_id":9223372036854775808,"op":"ping","tensors":[]}"#.as_slice(),
            StatusCode::ErrMalformedMessage,
        ),
        (
            br#"{"protocol_major":1,"protocol_minor":0,"request_id":905,"op":"ping","tensors":[],"seed":9223372036854775808}"#.as_slice(),
            StatusCode::ErrMalformedMessage,
        ),
        (
            br#"{"protocol_major":1,"protocol_minor":0,"request_id":-1,"op":"ping","tensors":[]}"#.as_slice(),
            StatusCode::ErrMalformedMessage,
        ),
        (
            br#"{"protocol_major":1,"protocol_minor":0,"request_id":1.0,"op":"ping","tensors":[]}"#.as_slice(),
            StatusCode::ErrMalformedMessage,
        ),
        (
            br#"{"protocol_major":1,"protocol_minor":0,"request_id":906,"op":"test_pattern_verify","tensors":[{"abi_major":1,"abi_minor":0,"region_id":"strided_r2","generation":1,"offset_bytes":0,"capacity_bytes":64,"rank":1,"dims":[9223372036854775808],"strides":[1],"dtype":"f32","access":"read_only","alignment":64}],"seed":1}"#.as_slice(),
            StatusCode::ErrInvalidDescriptor,
        ),
    ] {
        let resp = worker.send_raw_frame_and_recv(raw_json).unwrap();
        assert_eq!(
            resp.status_code(),
            Some(expected_status),
            "payload={}",
            String::from_utf8_lossy(raw_json)
        );
        assert!(resp.released);
    }

    // 6. Clean shutdown removes socket & cleanup removes /dev/shm dir
    worker.shutdown().expect("clean shutdown");
    shm.cleanup().expect("clean shm");
    assert!(!shm_dir.exists(), "shm directory was not removed");
}

#[test]
fn me1_oversized_frame_and_worker_crash_cleanup() {
    // A. Oversized frame fails closed
    {
        let (shm, mut worker) = spawn_pair();
        let shm_dir = shm.dir().to_path_buf();
        let resp = worker
            .send_raw_length_header((MAX_FRAME_BYTES as u32) + 1)
            .expect("worker should respond with malformed frame error");
        assert_eq!(resp.status_code(), Some(StatusCode::ErrMalformedMessage));
        worker.force_terminate();
        shm.cleanup().unwrap();
        assert!(!shm_dir.exists());
    }

    // B. Simulated worker crash (SIGKILL) marks failure and cleans up safely
    {
        let (mut shm, mut worker) = spawn_pair();
        let shm_dir = shm.dir().to_path_buf();
        let handle = shm.allocate("crash_buf", 128).unwrap();
        let desc = TensorDescriptor::new_contiguous_f32(
            "crash_buf",
            handle.generation,
            0,
            handle.capacity_bytes,
            vec![4],
            ContiguousLayout::RowMajor,
            AccessMode::ReadWrite,
        )
        .unwrap();

        let pid = worker.pid() as libc::pid_t;
        // SAFETY: `pid` is the live child process owned by `worker`.
        assert_eq!(unsafe { libc::kill(pid, libc::SIGKILL) }, 0);

        let err = worker
            .test_pattern_write(&mut shm, &desc, 7)
            .expect_err("request to killed worker must fail");
        assert_eq!(err.status_code(), StatusCode::ErrWorkerIo);
        assert_eq!(shm.state("crash_buf").unwrap(), RegionState::Failed);

        // Normal remove_region refuses Failed state until explicit post-exit cleanup
        assert_eq!(
            shm.remove_region("crash_buf", handle.generation)
                .unwrap_err()
                .status_code(),
            StatusCode::ErrStateViolation
        );
        shm.force_remove_after_worker_exit("crash_buf", handle.generation)
            .unwrap();
        shm.cleanup().unwrap();
        assert!(!shm_dir.exists());
    }
}
