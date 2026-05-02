use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn hello_kron() -> String {
    "Hello from Rust Kernel!".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_bindgen_test::*;

    #[wasm_bindgen_test]
    fn test_hello_kron() {
        assert_eq!(hello_kron(), "Hello from Rust Kernel!");
    }
}
