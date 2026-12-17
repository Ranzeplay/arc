use super::*;
use arc_shared::ginkgo::{PackageDescriptor, PackageType};

fn declaration(kind: BuiltinType) -> Declaration {
    Declaration {
        dimension: 0,
        mutable: false,
        type_id: kind as u32,
        allow_none: false,
    }
}

fn package() -> Package {
    Package {
        descriptor: PackageDescriptor {
            package_type: PackageType::Executable,
            name: "runtime context tests".into(),
            version: 1,
            entrypoint_function_id: 1,
            data_alignment_length: 0,
            root_function_table_entry_position: 0,
            root_constant_table_entry_position: 0,
            root_group_table_entry_position: 0,
            region_table_entry_position: 0,
        },
        symbols: Default::default(),
        constant_pools: vec![],
        instructions: vec![],
    }
}

#[test]
fn scalar_conversion_validates_types_ranges_and_borrows() {
    assert!(decode_register(2, &declaration(BuiltinType::Boolean)).is_err());
    assert!(decode_register(256, &declaration(BuiltinType::Byte)).is_err());
    assert!(decode_register(0xd800, &declaration(BuiltinType::Char)).is_err());
    assert!(decode_register(1 << 32, &declaration(BuiltinType::Char)).is_err());
    assert!(decode_register(0, &declaration(BuiltinType::String)).is_err());
    let mut array = declaration(BuiltinType::Integer);
    array.dimension = 1;
    assert!(check_register_type(&array).is_err());
    let mut nullable = declaration(BuiltinType::Integer);
    nullable.allow_none = true;
    assert!(check_register_type(&nullable).is_err());
    let value = decode_register(i64::MIN as u64, &declaration(BuiltinType::Integer)).unwrap();
    assert_eq!(
        encode_register(&value, &declaration(BuiltinType::Integer)).unwrap(),
        i64::MIN as u64
    );
    assert!(encode_register(&value, &declaration(BuiltinType::Boolean)).is_err());
    let _borrow = value.borrow_mut();
    assert!(encode_register(&value, &declaration(BuiltinType::Integer)).is_err());
}

#[test]
fn argument_wrapper_retains_reference_identity() {
    let value = decode_register(42, &declaration(BuiltinType::Integer)).unwrap();
    let weak = Rc::downgrade(&value);
    let arguments = FunctionArguments::new(vec![Rc::clone(&value)]);
    assert!(Rc::ptr_eq(&value, &arguments.values[0]));
    drop(value);
    assert!(weak.upgrade().is_some());
    drop(arguments);
    assert!(weak.upgrade().is_none());
}

#[test]
fn runtime_keeps_existing_stdlib_resolution_without_package_declarations() {
    let package = package();
    let runtime = RuntimePackage::new(package);
    let create = arc_stdlib::ginkgo::functions()
        .find(|function| function.signature == "NArc+NStd+NArray+FCreateArray@*AT")
        .unwrap();
    let size = arc_stdlib::ginkgo::functions()
        .find(|function| function.signature == "NArc+NStd+NArray+FGetArraySize@AT*Sint")
        .unwrap();
    let array = runtime
        .invoke(create.id, &FunctionArguments::default())
        .unwrap()
        .unwrap();
    let result = runtime
        .invoke(size.id, &FunctionArguments::new(vec![array]))
        .unwrap()
        .unwrap();
    assert!(matches!(result.borrow().value, DataValueType::Integer(0)));
    assert!(
        runtime
            .invoke(0xfeed_beef, &FunctionArguments::default())
            .is_err()
    );
}

#[test]
fn metadata_rejects_unknown_functions_and_non_function_symbols() {
    let mut package = package();
    assert!(FunctionMetadata::new(&package, 1).is_err());
    package.symbols.insert(1, Symbol::Namespace);
    assert!(FunctionMetadata::new(&package, 1).is_err());
    let runtime = RuntimePackage::new(package);
    assert!(runtime.invoke(1, &FunctionArguments::default()).is_err());
}

#[test]
fn runtime_owns_the_package_without_cloning_its_allocations() {
    let (runtime, original_name) = {
        let package = package();
        let original_name = package.descriptor.name.as_ptr();
        (RuntimePackage::new(package), original_name)
    };
    assert_eq!(runtime.package.descriptor.name, "runtime context tests");
    assert_eq!(runtime.package.descriptor.name.as_ptr(), original_name);
}
