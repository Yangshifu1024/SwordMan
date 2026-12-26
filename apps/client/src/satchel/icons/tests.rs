use super::*;

#[test]
fn impressions_have_distinct_silhouettes_and_interior_cuts() {
    use crate::inventory::Product;
    let fish = seal(Product::FishSeal).data.unwrap();
    let pine = seal(Product::PineSeal).data.unwrap();
    let at = |pixels: &[u8], x: usize, y: usize| {
        let offset = 4 * (2 * y * SIDE + 2 * x);
        <[u8; 4]>::try_from(&pixels[offset..offset + 4]).unwrap()
    };
    // Round corners versus squared paper and matching dark eyes across the centre.
    assert_eq!(at(&fish, 5, 5)[3], 0);
    assert_eq!(at(&pine, 5, 5)[3], 255);
    assert_eq!(at(&fish, 14, 18), [0x92, 0x2c, 0x27, 255]);
    assert_eq!(at(&fish, 34, 30), [0x92, 0x2c, 0x27, 255]);
    assert_eq!(at(&pine, 35, 12), [0xf9, 0x6b, 0x3c, 255]);
    assert_ne!(at(&fish, 24, 24), at(&pine, 24, 24));
}
