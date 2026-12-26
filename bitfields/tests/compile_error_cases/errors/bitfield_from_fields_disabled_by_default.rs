use bitfields::bitfield;

#[bitfield(u16)]
pub struct Bitfield {
    pub a: u8,
    pub b: u8,
}

fn main() {
    let _ = Bitfield::from_fields(1, 2);
}
