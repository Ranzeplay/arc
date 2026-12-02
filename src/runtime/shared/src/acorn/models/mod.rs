pub mod descriptors;
pub mod display;
pub mod instruction;
pub mod package;
pub mod source_info;

// Register instructions before generating the enum. Separate groups prevent rustfmt reordering.
pub mod instructions;
// The enum macro consumes registrations from the module above.
pub mod instruction_type;
