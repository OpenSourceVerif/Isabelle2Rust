use crate::Bytes::List;
use crate::HOL::Equal;

impl Equal for u8 {
    fn equal (native_arg: u8, native_arh: u8) -> bool {
        native_arg.clone() == native_arh.clone()
    }
}
