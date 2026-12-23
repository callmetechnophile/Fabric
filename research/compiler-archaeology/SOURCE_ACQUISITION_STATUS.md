# Source Acquisition Status

| Repository | Source | Checkout status | Revision |
|---|---|---|---|
| Rust | https://github.com/rust-lang/rust.git | Pending | Not recorded |
| Julia | https://github.com/JuliaLang/julia.git | Pending | Not recorded |
| GCC / gfortran | https://gcc.gnu.org/git/gcc.git | Pending | Not recorded |

The source acquisition script records commit IDs after successful checkout. A successful clone is not equivalent to a successful compiler build. Build status must be tracked separately.

## WSL-specific notes

- Run Git and build tools inside Debian 13 WSL.
- Keep repositories under the Linux filesystem, such as `~/src/FABRIC`.
- Avoid placing compiler source trees under `/mnt/c`.
- Do not run large builds concurrently until memory and disk limits are known.
- Record WSL memory/swap configuration before full Rust, Julia or GCC builds.

## Status vocabulary

- `NOT STARTED`: no checkout attempted.
- `CHECKED OUT`: source exists and commit SHA is recorded.
- `CONFIGURED`: build system configuration completed.
- `BUILT`: compiler executable produced successfully.
- `TESTED`: selected test suite or controlled experiment passed.
- `BLOCKED`: failure and exact diagnostic recorded.

## Current status

All three checkouts are pending on the user's Debian 13 WSL machine. No build or runtime result is claimed by this repository change.
