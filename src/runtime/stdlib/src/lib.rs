mod array;
mod console;
pub mod function_dispatcher;
pub mod ginkgo;

#[cfg(test)]
mod tests {
    use crate::ginkgo::{function_by_id, functions};
    use std::collections::HashSet;

    #[test]
    fn ginkgo_stdlib_maps_signature_hashes_to_functions() {
        let functions = functions().collect::<Vec<_>>();
        assert_eq!(functions.len(), 12);

        let ids = functions
            .iter()
            .map(|function| function.id)
            .collect::<HashSet<_>>();
        assert_eq!(ids.len(), functions.len(), "stdlib function ID collision");

        let print_string_id = 0xc95a_1445;
        let print_string = function_by_id(print_string_id).unwrap();
        assert_eq!(
            print_string.signature,
            "NArc+NStd+NConsole+FPrintString@Sstring*Snone"
        );
        assert_eq!(print_string.id, print_string_id);
    }
}
