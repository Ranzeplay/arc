use arc_shared::ginkgo::{Function, Package};

use crate::context::FuncRegisterUsage::Free;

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

pub struct FuncRegisterAllocCtx {
    pub usages: [FuncRegisterUsage; 31],
}

pub enum FuncRegisterUsage {
    Reserved,
    Free,
    Argument(u16),
    Data(u16),
    Temp,
}

impl FuncRegisterAllocCtx {
    pub fn init(func: &Function) -> Self {
        use FuncRegisterUsage::*;

        let mut res = Self {
            usages: [const { Free }; 31],
        };

        res.usages[9] = Temp;
        res.usages[16] = Reserved;
        res.usages[17] = Reserved;
        res.usages[18] = Reserved;
        res.usages[29] = Reserved;
        res.usages[30] = Reserved;

        let mut arg_i = 0u16;
        for i in 0..31 {
            if arg_i >= func.parameters.len() as u16 {
                break;
            }

            match res.usages[i] {
                Free => {
                    res.usages[i] = Argument(arg_i);
                    arg_i += 1;
                }
                _ => {}
            }
        }

        res
    }

    pub fn ensure(&mut self, implicit_register_id: u16) -> Result<u8, String> {
        let pos = self.usages.iter().position(|u| match u {
            FuncRegisterUsage::Data(x) => *x == implicit_register_id,
            _ => false,
        });
        if let Some(i) = pos {
            return Ok(i as u8);
        }

        let pos = self.usages.iter().position(|u| matches!(u, Free));
        if let Some(i) = pos {
            self.usages[i] = FuncRegisterUsage::Data(implicit_register_id);
            return Ok(i as u8);
        } else {
            return Err("Allocation out of bound".into());
        }
    }

    pub fn temp(&self) -> Result<u8, String> {
        self.usages
            .iter()
            .position(|u| matches!(u, FuncRegisterUsage::Temp))
            .ok_or("No temp register available".into())
            .map(|p| p as u8)
    }
}
