use arc_executor::acorn::launch;
use arc_shared::acorn::options::launch_options::LaunchOptions;
use std::rc::Rc;

pub fn execute(opt: LaunchOptions) -> i32 {
    let opt = Rc::new(opt);

    for _ in 0..opt.repeat {
        let result = launch(Rc::clone(&opt));
        if let Err(e) = result {
            log::error!("Error: {}", e);
            return 0xffff;
        }
    }

    0
}
