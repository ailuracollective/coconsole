//! `int` rule: integer bounds, written
//! `#[validate(int(min = 1, max = 65535))]`.

bounds_rule!(IntRule, "int");
