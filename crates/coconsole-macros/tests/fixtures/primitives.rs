//! Every primitive value shape the macro recognizes compiles.

use ::renamed_facade::command;

#[command]
fn primitives(
    #[positional] text: String,
    #[positional] switch: bool,
    #[positional] tiny: u8,
    #[positional] small: u16,
    #[positional] medium: u32,
    #[positional] large: u64,
    #[positional] huge: u128,
    #[positional] pointer: usize,
    #[positional] signed_tiny: i8,
    #[positional] signed_small: i16,
    #[positional] signed_medium: i32,
    #[positional] signed_large: i64,
    #[positional] signed_huge: i128,
    #[positional] signed_pointer: isize,
    #[positional] single: f32,
    #[positional] double: f64,
    #[option] optional: Option<u16>,
    #[option] list: Vec<u16>,
) -> String {
    format!(
        "{text}{switch}{tiny}{small}{medium}{large}{huge}{pointer}{signed_tiny}{signed_small}\
         {signed_medium}{signed_large}{signed_huge}{signed_pointer}{single}{double}\
         {optional:?}{list:?}"
    )
}

fn main() {
    let _ = primitives::COMMAND;
}
