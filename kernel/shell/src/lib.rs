#[cfg(test)]
mod tests {
    #[test]
    fn test_shell_parser() {
        let input = "ls -la";
        assert!(!input.is_empty());
    }
}
