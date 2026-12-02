use arc_shared::acorn::Package;
use arc_shared::common::options::cmdec_options::CmdecOptions;
use log::{debug, error};

pub mod acorn;
pub mod ginkgo;

pub struct Cmdec {}

impl Cmdec {
    pub fn decode_ginkgo(
        stream: &[u8],
        opt: &CmdecOptions,
        source_info: Option<&arc_shared::ginkgo::SourceInfo>,
    ) -> Option<arc_shared::ginkgo::Package> {
        match ginkgo::decode(stream) {
            Ok(package) => {
                ginkgo::print(&package, opt, source_info);
                if opt.print_raw_bytes {
                    debug!("Raw:\n{:02X?}", stream);
                }
                Some(package)
            }
            Err(message) => {
                error!("Failed to decode Ginkgo package: {}", message);
                None
            }
        }
    }

    pub fn decode(stream: &[u8], opt: CmdecOptions) -> Option<Package> {
        acorn::decode(stream, opt)
    }
}
