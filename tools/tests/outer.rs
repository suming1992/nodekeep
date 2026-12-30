mod common;
use common::{archive, item};
use nodekeep_tools::outer;

// Reproduce review 146's original dynamic trees and payloads by case number.
// The CRC and expanded size are valid for the permissive decoder.
fn stream(case: usize, distance_width: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut pos = 0;
    let mut put = |value: u64, width: usize| {
        for i in 0..width {
            if pos % 8 == 0 { bytes.push(0); }
            *bytes.last_mut().unwrap() |= (((value >> i) & 1) as u8) << (pos % 8);
            pos += 1;
        }
    };
    let kind = case / 54;
    let count = match kind { 8 => 258, 9 => 286, _ => 257 };
    put(5, 3);
    put((count - 257) as u64, 5);
    put(0, 5);
    put(15, 4);
    for n in [16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15] {
        put(if n < 16 { 4 } else { 0 }, 3);
    }
    for i in 0..=count {
        let width = match i {
            _ if i == count => distance_width,
            97 if kind != 1 => 1,
            256 | 257 if kind == 8 => 2,
            256 => 1,
            _ => 0,
        };
        put((width as u64).reverse_bits() >> 60, 4);
    }
    put([0, !0, 2, 6, 0x9e3779b97f4a7c15, 0xb4][case % 6], 48);
    bytes
}

#[test]
fn reject_incomplete_distances_in_github_outer() {
    let names = ["nodekeep-dist.zip", "nodekeep-dist.zip.sha256", "dist-build-info.txt"];
    for id in [13,14,15,16,17,66,68,69,71,446,448,449,499,500,501,502,503] {
        let bad = stream(id, 2);
        let data = miniz_oxide::inflate::decompress_to_vec_with_limit(&bad, 1024).unwrap();
        let mut files = [item(names[0], b"zip"), item(names[1], b"hash"), item(names[2], &data)];
        files[2].bytes = stream(id, 1);
        assert!(outer(&archive(&files), &names).is_ok(), "control {id}");
        for prefix in [&[][..], &[0,0,0,255,255]] {
            files[2].bytes = [prefix, &bad].concat();
            assert_eq!(outer(&archive(&files), &names).unwrap_err(),
                "invalid deflate data: dist-build-info.txt", "case {id}");
        }
    }
}
