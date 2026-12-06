use arc_shared::ginkgo::Package;

pub struct CompiledFunctionCtx {
    pub func_id: u32,
    pub entry_point: usize,
    pub length: usize,
    pub warmed_up: bool,
}

impl CompiledFunctionCtx {
    pub fn init(pkg: &Package, func_id: &u32) -> Result<Self, String> {
        pkg.symbols.get(func_id).ok_or("Invalid function id")?;
        Ok(Self {
            func_id: *func_id,
            entry_point: 0,
            length: 0,
            warmed_up: false,
        })
    }
}
