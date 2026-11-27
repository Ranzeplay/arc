use proc_macro::TokenStream;
use quote::quote;
use std::collections::HashMap;
use syn::{ImplItem, ItemImpl, LitStr, parse_macro_input, parse_quote};

/// Builds a signature-derived ID and static function table for an impl block.
///
/// Each method must have an `arc_function_signature` helper attribute containing
/// the exact compiler-generated Ginkgo symbol signature.
#[proc_macro_attribute]
pub fn arc_ginkgo_functions(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut implementation = parse_macro_input!(item as ItemImpl);
    let mut functions = Vec::new();
    let mut function_lookups = Vec::new();
    let mut ids = HashMap::new();

    for item in &mut implementation.items {
        let ImplItem::Fn(method) = item else {
            continue;
        };

        let Some(attribute_index) = method
            .attrs
            .iter()
            .position(|attribute| attribute.path().is_ident("arc_function_signature"))
        else {
            continue;
        };
        let attribute = method.attrs.remove(attribute_index);
        let signature = match attribute.parse_args::<LitStr>() {
            Ok(signature) => signature,
            Err(error) => return error.into_compile_error().into(),
        };
        let signature_value = signature.value();
        if !signature_value.is_ascii() {
            return syn::Error::new_spanned(
                signature,
                "Ginkgo function signatures must be ASCII to match the compiler's DJB2 hashing",
            )
            .into_compile_error()
            .into();
        }

        let function_id = djb2(&signature_value);
        if let Some(previous_signature) = ids.insert(function_id, signature_value.clone()) {
            return syn::Error::new_spanned(
                &method.sig.ident,
                format!(
                    "Ginkgo function ID collision 0x{function_id:08x} between `{previous_signature}` and `{signature_value}`"
                ),
            )
            .into_compile_error()
            .into();
        }

        if method.sig.receiver().is_some() {
            return syn::Error::new_spanned(
                &method.sig,
                "Ginkgo stdlib functions must be associated functions without a receiver",
            )
            .into_compile_error()
            .into();
        }

        let function_name = &method.sig.ident;
        let signature_id = LitStr::new(&signature_value, signature.span());
        let function_index = functions.len();
        functions.push(quote! {
            super::Function {
                id: #function_id,
                signature: #signature_id,
                invoke: Self::#function_name,
            }
        });
        function_lookups.push(quote! {
            #function_id => Self::FUNCTIONS.get(#function_index),
        });
    }

    if functions.is_empty() {
        return syn::Error::new_spanned(
            &implementation.self_ty,
            "arc_ginkgo_functions requires at least one method with an arc_function_signature attribute",
        )
        .into_compile_error()
        .into();
    }

    implementation.items.push(parse_quote! {
        pub const FUNCTIONS: &'static [super::Function] = &[#(#functions),*];
    });
    implementation.items.push(parse_quote! {
        pub fn function_by_id(id: u32) -> Option<&'static super::Function> {
            match id {
                #(#function_lookups)*
                _ => None,
            }
        }
    });

    quote!(#implementation).into()
}

fn djb2(signature: &str) -> u32 {
    signature.bytes().fold(5381_u32, |hash, byte| {
        hash.wrapping_mul(33).wrapping_add(u32::from(byte))
    })
}

#[cfg(test)]
mod tests {
    use super::djb2;

    #[test]
    fn hashes_ginkgo_signatures_with_wrapping_u32_djb2() {
        let signature = "NArc+NStd+NConsole+FPrintString@Sstring*Snone";
        assert_eq!(djb2(signature), 0xc95a_1445);
    }
}
