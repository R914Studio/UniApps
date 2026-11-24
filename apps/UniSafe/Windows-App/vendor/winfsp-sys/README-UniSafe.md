# Why this folder

A copy of the `winfsp-sys` crate (0.12.1, GPL-3.0) whose build script uses the bindings bundled in `src/bindings.rs` instead of regenerating them with bindgen, so building UniSafe does not need LLVM/libclang. Only `build.rs` and `Cargo.toml` (bindgen removed) differ from the published crate.
